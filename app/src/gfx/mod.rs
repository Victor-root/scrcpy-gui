//! A small software renderer: anti-aliased rounded shapes, masks, text and blur.

pub mod icons;
pub mod raster;
pub mod text;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(hex: u32) -> Color {
        Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
    }

    pub const fn rgba(hex: u32, a: u8) -> Color {
        Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a }
    }

    pub fn alpha(self, a: f32) -> Color {
        Color { a: (self.a as f32 * a.clamp(0.0, 1.0)).round() as u8, ..self }
    }

    /// Linear mix in sRGB space, `t` of `other`.
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color { r: f(self.r, other.r), g: f(self.g, other.g), b: f(self.b, other.b), a: f(self.a, other.a) }
    }

    pub fn hex(self) -> u32 {
        (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }

    pub fn luminance(self) -> f32 {
        let l = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * l(self.r) + 0.7152 * l(self.g) + 0.0722 * l(self.b)
    }

    pub fn to_hsl(self) -> (f32, f32, f32) {
        let (r, g, b) = (self.r as f32 / 255.0, self.g as f32 / 255.0, self.b as f32 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let l = (mx + mn) / 2.0;
        if mx == mn {
            return (0.0, 0.0, l);
        }
        let d = mx - mn;
        let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
        let h = if mx == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if mx == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h * 60.0, s, l)
    }

    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let f = |n: f32| {
            let k = (n + h / 30.0) % 12.0;
            let a = s * l.min(1.0 - l);
            l - a * (k - 3.0).min(9.0 - k).min(1.0).max(-1.0)
        };
        let c = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        Color { r: c(f(0.0)), g: c(f(8.0)), b: c(f(4.0)), a: 255 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> RectF {
        RectF { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
    pub fn inset(&self, d: f32) -> RectF {
        RectF::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn inset_xy(&self, dx: f32, dy: f32) -> RectF {
        RectF::new(self.x + dx, self.y + dy, (self.w - 2.0 * dx).max(0.0), (self.h - 2.0 * dy).max(0.0))
    }
    pub fn offset(&self, dx: f32, dy: f32) -> RectF {
        RectF::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn intersects(&self, o: &RectF) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn intersect(&self, o: &RectF) -> RectF {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        RectF::new(x, y, (r - x).max(0.0), (b - y).max(0.0))
    }
    pub fn union(&self, o: &RectF) -> RectF {
        if self.w <= 0.0 || self.h <= 0.0 {
            return *o;
        }
        if o.w <= 0.0 || o.h <= 0.0 {
            return *self;
        }
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        RectF::new(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn intersect(&self, o: &IRect) -> IRect {
        IRect { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }
    pub fn from_rect(r: &RectF, scale: f32) -> IRect {
        IRect {
            x0: (r.x * scale).floor() as i32,
            y0: (r.y * scale).floor() as i32,
            x1: (r.right() * scale).ceil() as i32,
            y1: (r.bottom() * scale).ceil() as i32,
        }
    }
}

/// An 8-bit coverage image, drawn in a colour.
#[derive(Clone)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

/// An opaque 32-bit canvas, either memory handed out by Windows or our own.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    px: *mut u32,
    _owned: Option<Vec<u32>>,
    clip: IRect,
}

#[inline(always)]
fn div255(x: u32) -> u32 {
    (x + 127) / 255
}

#[inline(always)]
fn blend(dst: &mut u32, c: Color, cov: u32) {
    let a = if c.a == 255 { cov } else { div255(c.a as u32 * cov) };
    if a == 0 {
        return;
    }
    if a >= 255 {
        *dst = 0xFF00_0000 | (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32;
        return;
    }
    let d = *dst;
    let inv = 255 - a;
    let r = div255(((d >> 16) & 255) * inv + c.r as u32 * a);
    let g = div255(((d >> 8) & 255) * inv + c.g as u32 * a);
    let b = div255((d & 255) * inv + c.b as u32 * a);
    *dst = 0xFF00_0000 | r << 16 | g << 8 | b;
}

#[inline(always)]
fn rrect_sd(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt() + qx.max(qy).min(0.0) - r
}

impl Canvas {
    /// # Safety
    /// `px` must point to `w * h` writable pixels that outlive the canvas.
    pub unsafe fn from_raw(px: *mut u32, w: i32, h: i32) -> Canvas {
        Canvas { w, h, px, _owned: None, clip: IRect { x0: 0, y0: 0, x1: w, y1: h } }
    }

    pub fn new(w: i32, h: i32) -> Canvas {
        let mut v = vec![0xFF00_0000u32; (w * h).max(1) as usize];
        let px = v.as_mut_ptr();
        Canvas { w, h, px, _owned: Some(v), clip: IRect { x0: 0, y0: 0, x1: w, y1: h } }
    }

    pub fn clip(&self) -> IRect {
        self.clip
    }

    pub fn set_clip(&mut self, r: IRect) {
        self.clip = r.intersect(&IRect { x0: 0, y0: 0, x1: self.w, y1: self.h });
    }

    #[inline(always)]
    fn row(&mut self, y: i32) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.px.add((y * self.w) as usize), self.w as usize) }
    }

    pub fn pixels(&self) -> &[u32] {
        unsafe { std::slice::from_raw_parts(self.px, (self.w * self.h) as usize) }
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.px, (self.w * self.h) as usize) }
    }

    pub fn clear(&mut self, c: Color) {
        let v = 0xFF00_0000 | c.hex();
        self.pixels_mut().fill(v);
    }

    fn span(&mut self, y: i32, x0: i32, x1: i32, c: Color) {
        let clip = self.clip;
        if y < clip.y0 || y >= clip.y1 {
            return;
        }
        let (x0, x1) = (x0.max(clip.x0), x1.min(clip.x1));
        if x1 <= x0 {
            return;
        }
        let row = self.row(y);
        let s = &mut row[x0 as usize..x1 as usize];
        if c.a == 255 {
            s.fill(0xFF00_0000 | c.hex());
        } else if c.a > 0 {
            for p in s {
                blend(p, c, 255);
            }
        }
    }

    /// Fills a rounded rectangle given in canvas pixels.
    pub fn fill_rrect(&mut self, r: RectF, radius: f32, c: Color) {
        if c.a == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        let bb = IRect { x0: r.x.floor() as i32, y0: r.y.floor() as i32, x1: r.right().ceil() as i32, y1: r.bottom().ceil() as i32 }
            .intersect(&self.clip);
        if bb.is_empty() {
            return;
        }
        let (cx, cy, hx, hy) = (r.cx(), r.cy(), r.w / 2.0, r.h / 2.0);
        for y in bb.y0..bb.y1 {
            let py = y as f32 + 0.5;
            let full_row = py - r.y >= 0.5 && r.bottom() - py >= 0.5;
            let in_corner = py < r.y + rad || py > r.bottom() - rad;
            let (ia, ib) = if full_row {
                if in_corner {
                    ((r.x + rad).ceil() as i32, (r.right() - rad - 1.0).floor() as i32 + 1)
                } else {
                    (r.x.ceil() as i32, (r.right() - 1.0).floor() as i32 + 1)
                }
            } else {
                (bb.x1, bb.x1)
            };
            let (ia, ib) = (ia.clamp(bb.x0, bb.x1), ib.clamp(bb.x0, bb.x1));
            let (ia, ib) = if ib < ia { (bb.x1, bb.x1) } else { (ia, ib) };
            let row_ptr = self.row(y) as *mut [u32];
            let row = unsafe { &mut *row_ptr };
            for x in bb.x0..ia {
                let d = rrect_sd(x as f32 + 0.5, py, cx, cy, hx, hy, rad);
                let cov = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32;
                blend(&mut row[x as usize], c, cov);
            }
            if ib > ia {
                self.span(y, ia, ib, c);
            }
            for x in ib.max(ia)..bb.x1 {
                let d = rrect_sd(x as f32 + 0.5, py, cx, cy, hx, hy, rad);
                let cov = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32;
                blend(&mut row[x as usize], c, cov);
            }
        }
    }

    /// Strokes the border of a rounded rectangle, the stroke centred on the edge inset by half its width.
    pub fn stroke_rrect(&mut self, r: RectF, radius: f32, width: f32, c: Color) {
        if c.a == 0 || r.w <= 0.0 || r.h <= 0.0 || width <= 0.0 {
            return;
        }
        let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        let bb = IRect { x0: r.x.floor() as i32, y0: r.y.floor() as i32, x1: r.right().ceil() as i32, y1: r.bottom().ceil() as i32 }
            .intersect(&self.clip);
        if bb.is_empty() {
            return;
        }
        let mid = r.inset(width / 2.0);
        let mrad = (rad - width / 2.0).max(0.0);
        let (cx, cy, hx, hy) = (mid.cx(), mid.cy(), mid.w / 2.0, mid.h / 2.0);
        let half = width / 2.0;
        for y in bb.y0..bb.y1 {
            let py = y as f32 + 0.5;
            let near_edge = py < r.y + width + 1.5 || py > r.bottom() - width - 1.5;
            let in_corner = py < r.y + rad + 1.0 || py > r.bottom() - rad - 1.0;
            let band = (if in_corner { rad } else { 0.0 } + width + 2.0).ceil() as i32;
            let row_ptr = self.row(y) as *mut [u32];
            let row = unsafe { &mut *row_ptr };
            let mut scan = |xa: i32, xb: i32, row: &mut [u32]| {
                for x in xa.max(bb.x0)..xb.min(bb.x1) {
                    let d = rrect_sd(x as f32 + 0.5, py, cx, cy, hx, hy, mrad);
                    let cov = ((half + 0.5 - d.abs()).clamp(0.0, 1.0) * 255.0) as u32;
                    if cov > 0 {
                        blend(&mut row[x as usize], c, cov);
                    }
                }
            };
            if near_edge {
                scan(bb.x0, bb.x1, row);
            } else {
                scan(bb.x0, bb.x0 + band, row);
                scan((bb.x1 - band).max(bb.x0 + band), bb.x1, row);
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, rad: f32, c: Color) {
        self.fill_rrect(RectF::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, c);
    }

    /// A soft shadow under a rounded rectangle, not painted beneath the shape itself.
    pub fn shadow(&mut self, r: RectF, radius: f32, blur: f32, c: Color) {
        let bb = IRect {
            x0: (r.x - blur).floor() as i32,
            y0: (r.y - blur).floor() as i32,
            x1: (r.right() + blur).ceil() as i32,
            y1: (r.bottom() + blur).ceil() as i32,
        }
        .intersect(&self.clip);
        if bb.is_empty() {
            return;
        }
        let rad = radius.min(r.w / 2.0).min(r.h / 2.0);
        let (cx, cy, hx, hy) = (r.cx(), r.cy(), r.w / 2.0, r.h / 2.0);
        for y in bb.y0..bb.y1 {
            let row_ptr = self.row(y) as *mut [u32];
            let row = unsafe { &mut *row_ptr };
            for x in bb.x0..bb.x1 {
                let d = rrect_sd(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hx, hy, rad);
                if d < -1.0 {
                    continue;
                }
                let t = ((d + blur * 0.15) / blur).clamp(0.0, 1.0);
                let f = 1.0 - t * t * (3.0 - 2.0 * t);
                let cov = (f * f * 255.0) as u32;
                if cov > 0 {
                    blend(&mut row[x as usize], c, cov);
                }
            }
        }
    }

    pub fn draw_mask(&mut self, m: &Mask, x: i32, y: i32, c: Color) {
        let clip = self.clip;
        let (x0, y0) = (x.max(clip.x0), y.max(clip.y0));
        let (x1, y1) = ((x + m.w).min(clip.x1), (y + m.h).min(clip.y1));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for yy in y0..y1 {
            let src = &m.data[((yy - y) * m.w) as usize..];
            let row = self.row(yy);
            for xx in x0..x1 {
                let cov = src[(xx - x) as usize] as u32;
                if cov != 0 {
                    blend(&mut row[xx as usize], c, cov);
                }
            }
        }
    }

    /// Copies `src` over the clip region at the origin, at the same size.
    pub fn copy_from(&mut self, src: &Canvas) {
        let clip = self.clip.intersect(&IRect { x0: 0, y0: 0, x1: src.w, y1: src.h });
        if clip.is_empty() {
            return;
        }
        for y in clip.y0..clip.y1 {
            let s = &src.pixels()[(y * src.w + clip.x0) as usize..(y * src.w + clip.x1) as usize];
            self.row(y)[clip.x0 as usize..clip.x1 as usize].copy_from_slice(s);
        }
    }

    /// Mixes `src` (the same size) into the clip region by `t`.
    pub fn mix_from(&mut self, src: &Canvas, t: f32) {
        let clip = self.clip.intersect(&IRect { x0: 0, y0: 0, x1: src.w, y1: src.h });
        if clip.is_empty() {
            return;
        }
        let a = (t.clamp(0.0, 1.0) * 255.0) as u32;
        for y in clip.y0..clip.y1 {
            let s = &src.pixels()[(y * src.w) as usize..((y + 1) * src.w) as usize];
            let row = self.row(y);
            for x in clip.x0..clip.x1 {
                let (d, s) = (row[x as usize], s[x as usize]);
                let ch = |sh: u32| div255(((d >> sh) & 255) * (255 - a) + ((s >> sh) & 255) * a);
                row[x as usize] = 0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0);
            }
        }
    }

    /// A blurred, half-size copy of the whole canvas, for the backdrop behind a window.
    pub fn blurred_half(&self, radius: i32) -> Canvas {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let mut small = vec![[0u32; 3]; (w * h) as usize];
        let src = self.pixels();
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 3];
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let (sx, sy) = ((x * 2 + dx).min(self.w - 1), (y * 2 + dy).min(self.h - 1));
                    let p = src[(sy * self.w + sx) as usize];
                    acc[0] += (p >> 16) & 255;
                    acc[1] += (p >> 8) & 255;
                    acc[2] += p & 255;
                }
                small[(y * w + x) as usize] = [acc[0] / 4, acc[1] / 4, acc[2] / 4];
            }
        }
        for _ in 0..2 {
            box_pass(&mut small, w, h, radius, true);
            box_pass(&mut small, w, h, radius, false);
        }
        let mut out = Canvas::new(w, h);
        for (o, p) in out.pixels_mut().iter_mut().zip(small.iter()) {
            *o = 0xFF00_0000 | p[0] << 16 | p[1] << 8 | p[2];
        }
        out
    }

    /// Draws `small` (a half-size image) scaled up to cover the clip region, bilinearly.
    pub fn draw_half_scaled(&mut self, small: &Canvas, t: f32) {
        let clip = self.clip;
        let a = (t.clamp(0.0, 1.0) * 256.0) as u32;
        if a == 0 || clip.is_empty() {
            return;
        }
        let sp = small.pixels();
        for y in clip.y0..clip.y1 {
            let fy = ((y as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (small.h - 1) as f32);
            let y0 = fy as i32;
            let y1 = (y0 + 1).min(small.h - 1);
            let wy = ((fy - y0 as f32) * 256.0) as u32;
            let row = self.row(y);
            for x in clip.x0..clip.x1 {
                let fx = ((x as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (small.w - 1) as f32);
                let x0 = fx as i32;
                let x1 = (x0 + 1).min(small.w - 1);
                let wx = ((fx - x0 as f32) * 256.0) as u32;
                let p = |xx: i32, yy: i32| sp[(yy * small.w + xx) as usize];
                let (p00, p10, p01, p11) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
                let ch = |sh: u32| {
                    let g = |q: u32| (q >> sh) & 255;
                    let top = g(p00) * (256 - wx) + g(p10) * wx;
                    let bot = g(p01) * (256 - wx) + g(p11) * wx;
                    (top * (256 - wy) + bot * wy) >> 16
                };
                let (sr, sg, sb) = (ch(16), ch(8), ch(0));
                let d = row[x as usize];
                let mixc = |s: u32, sh: u32| (((d >> sh) & 255) * (256 - a) + s * a) >> 8;
                row[x as usize] = 0xFF00_0000 | mixc(sr, 16) << 16 | mixc(sg, 8) << 8 | mixc(sb, 0);
            }
        }
    }

    pub fn fill_rect_clip(&mut self, c: Color) {
        let clip = self.clip;
        for y in clip.y0..clip.y1 {
            self.span(y, clip.x0, clip.x1, c);
        }
    }
}

fn box_pass(buf: &mut [[u32; 3]], w: i32, h: i32, radius: i32, horizontal: bool) {
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let idx = |line: i32, i: i32| -> usize {
        if horizontal {
            (line * w + i) as usize
        } else {
            (i * w + line) as usize
        }
    };
    let mut tmp = vec![[0u32; 3]; len as usize];
    for line in 0..lines {
        let mut sum = [0u32; 3];
        for i in -radius..=radius {
            let p = buf[idx(line, i.clamp(0, len - 1))];
            for k in 0..3 {
                sum[k] += p[k];
            }
        }
        let n = (radius * 2 + 1) as u32;
        for i in 0..len {
            tmp[i as usize] = [sum[0] / n, sum[1] / n, sum[2] / n];
            let add = buf[idx(line, (i + radius + 1).clamp(0, len - 1))];
            let sub = buf[idx(line, (i - radius).clamp(0, len - 1))];
            for k in 0..3 {
                sum[k] = sum[k] + add[k] - sub[k];
            }
        }
        for i in 0..len {
            buf[idx(line, i)] = tmp[i as usize];
        }
    }
}
