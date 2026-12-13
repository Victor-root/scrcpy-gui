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

    pub fn copy_all_from(&mut self, src: &Canvas) {
        self.pixels_mut().copy_from_slice(src.pixels());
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

    /// The coverage of a shadow around a `w` by `h` shape, on a canvas `blur` larger on every side.
    /// Computed on a coarse grid and scaled up: a shadow is smooth, so nobody can tell.
    pub fn shadow_mask(w: i32, h: i32, radius: f32, blur: f32) -> Mask {
        let b = blur.ceil() as i32;
        let (mw, mh) = (w + 2 * b, h + 2 * b);
        let g = 4;
        let (gw, gh) = (mw / g + 2, mh / g + 2);
        let rad = radius.min(w as f32 / 2.0).min(h as f32 / 2.0);
        let (cx, cy, hx, hy) = (mw as f32 / 2.0, mh as f32 / 2.0, w as f32 / 2.0, h as f32 / 2.0);
        let mut grid = vec![0f32; (gw * gh) as usize];
        for y in 0..gh {
            for x in 0..gw {
                let d = rrect_sd((x * g) as f32, (y * g) as f32, cx, cy, hx, hy, rad);
                let t = ((d + blur * 0.15) / blur).clamp(0.0, 1.0);
                let f = 1.0 - t * t * (3.0 - 2.0 * t);
                grid[(y * gw + x) as usize] = f * f * 255.0;
            }
        }
        let mut data = vec![0u8; (mw * mh) as usize];
        for y in 0..mh {
            let fy = (y as f32 + 0.5) / g as f32 - 0.5;
            let y0 = fy.floor().max(0.0) as i32;
            let wy = (fy - y0 as f32).clamp(0.0, 1.0);
            for x in 0..mw {
                let fx = (x as f32 + 0.5) / g as f32 - 0.5;
                let x0 = fx.floor().max(0.0) as i32;
                let wx = (fx - x0 as f32).clamp(0.0, 1.0);
                let at = |xx: i32, yy: i32| grid[(yy.min(gh - 1) * gw + xx.min(gw - 1)) as usize];
                let top = at(x0, y0) * (1.0 - wx) + at(x0 + 1, y0) * wx;
                let bot = at(x0, y0 + 1) * (1.0 - wx) + at(x0 + 1, y0 + 1) * wx;
                data[(y * mw + x) as usize] = (top * (1.0 - wy) + bot * wy) as u8;
            }
        }
        Mask { w: mw, h: mh, data }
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

    /// A blurred picture of the whole canvas, kept at a quarter of the size.
    pub fn blur_snapshot(&self, radius: i32) -> Blur {
        let f = 4;
        let (w, h) = ((self.w / f).max(2), (self.h / f).max(2));
        let mut small = vec![[0u32; 3]; (w * h) as usize];
        let src = self.pixels();
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 3];
                for dy in 0..f {
                    let sy = (y * f + dy).min(self.h - 1);
                    let row = &src[(sy * self.w) as usize..((sy + 1) * self.w) as usize];
                    for dx in 0..f {
                        let p = row[(x * f + dx).min(self.w - 1) as usize];
                        acc[0] += (p >> 16) & 255;
                        acc[1] += (p >> 8) & 255;
                        acc[2] += p & 255;
                    }
                }
                let n = (f * f) as u32;
                small[(y * w + x) as usize] = [acc[0] / n, acc[1] / n, acc[2] / n];
            }
        }
        for _ in 0..2 {
            box_pass(&mut small, w, h, radius, true);
            box_pass(&mut small, w, h, radius, false);
        }
        let xs = (0..self.w)
            .map(|x| {
                let fx = ((x as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, (w - 1) as f32);
                let x0 = fx as usize;
                (x0, (x0 + 1).min((w - 1) as usize), ((fx - x0 as f32) * 256.0) as u32)
            })
            .collect();
        Blur { w, h, f, small, xs }
    }

    /// Sets the clip region to `a` mixed towards `b` by `t`; both are the same size as this canvas.
    pub fn lerp_from(&mut self, a: &Canvas, b: &Canvas, t: f32) {
        let clip = self.clip;
        let k = (t.clamp(0.0, 1.0) * 256.0) as u32;
        if clip.is_empty() {
            return;
        }
        let ik = 256 - k;
        for y in clip.y0..clip.y1 {
            let o = (y * self.w) as usize;
            let (ra, rb) = (&a.pixels()[o + clip.x0 as usize..o + clip.x1 as usize], &b.pixels()[o + clip.x0 as usize..o + clip.x1 as usize]);
            let row = &mut self.row(y)[clip.x0 as usize..clip.x1 as usize];
            for ((d, &pa), &pb) in row.iter_mut().zip(ra).zip(rb) {
                let rg = (((pa & 0x00FF00FF) * ik + (pb & 0x00FF00FF) * k) >> 8) & 0x00FF00FF;
                let gg = (((pa & 0x0000FF00) * ik + (pb & 0x0000FF00) * k) >> 8) & 0x0000FF00;
                *d = 0xFF00_0000 | rg | gg;
            }
        }
    }

    /// The picture blurred, scaled back to full size and darkened by `dim`.
    pub fn blurred_dimmed_into(&self, out: &mut Canvas, radius: i32, dim: Color) {
        let f = 8;
        let (w, h) = ((self.w / f).max(2), (self.h / f).max(2));
        let mut small = vec![[0u32; 3]; (w * h) as usize];
        let src = self.pixels();
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 3];
                for dy in 0..4 {
                    let sy = (y * f + dy * 2).min(self.h - 1);
                    let row = &src[(sy * self.w) as usize..((sy + 1) * self.w) as usize];
                    for dx in 0..4 {
                        let p = row[(x * f + dx * 2).min(self.w - 1) as usize];
                        acc[0] += (p >> 16) & 255;
                        acc[1] += (p >> 8) & 255;
                        acc[2] += p & 255;
                    }
                }
                small[(y * w + x) as usize] = [acc[0] / 16, acc[1] / 16, acc[2] / 16];
            }
        }
        for _ in 0..2 {
            box_pass(&mut small, w, h, radius, true);
            box_pass(&mut small, w, h, radius, false);
        }
        // Darken the small picture once, so the scale-up has nothing left to do.
        let da = dim.a as u32;
        for p in small.iter_mut() {
            p[0] = (p[0] * (255 - da) + dim.r as u32 * da) / 255;
            p[1] = (p[1] * (255 - da) + dim.g as u32 * da) / 255;
            p[2] = (p[2] * (255 - da) + dim.b as u32 * da) / 255;
        }
        let xs: Vec<(usize, usize, u32)> = (0..self.w)
            .map(|x| {
                let fx = ((x as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, (w - 1) as f32);
                let x0 = fx as usize;
                (x0, (x0 + 1).min((w - 1) as usize), ((fx - x0 as f32) * 256.0) as u32)
            })
            .collect();
        // Each small row, stretched across the full width once.
        let wide: Vec<Vec<u32>> = (0..h as usize)
            .map(|y| {
                let r = &small[y * w as usize..(y + 1) * w as usize];
                xs.iter()
                    .map(|&(x0, x1, wx)| {
                        let c = |k: usize| (r[x0][k] * (256 - wx) + r[x1][k] * wx) >> 8;
                        c(0) << 16 | c(1) << 8 | c(2)
                    })
                    .collect()
            })
            .collect();
        for y in 0..self.h {
            let fy = ((y as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, (h - 1) as f32);
            let y0 = fy as usize;
            let y1 = (y0 + 1).min((h - 1) as usize);
            let wy = ((fy - y0 as f32) * 256.0) as u32;
            let (a, b) = (&wide[y0], &wide[y1]);
            let row = out.row(y);
            for ((d, &pa), &pb) in row.iter_mut().zip(a.iter()).zip(b.iter()) {
                let rb = (((pa & 0x00FF00FF) * (256 - wy) + (pb & 0x00FF00FF) * wy) >> 8) & 0x00FF00FF;
                let g = (((pa & 0x0000FF00) * (256 - wy) + (pb & 0x0000FF00) * wy) >> 8) & 0x0000FF00;
                *d = 0xFF00_0000 | rb | g;
            }
        }
    }

    /// Mixes the blurred picture over the clip region, `t` of it.
    pub fn mix_blur(&mut self, b: &Blur, t: f32) {
        let clip = self.clip;
        let a = (t.clamp(0.0, 1.0) * 256.0) as u32;
        if a == 0 || clip.is_empty() {
            return;
        }
        let ia = 256 - a;
        for y in clip.y0..clip.y1 {
            let fy = ((y as f32 + 0.5) / b.f as f32 - 0.5).clamp(0.0, (b.h - 1) as f32);
            let y0 = fy as usize;
            let y1 = (y0 + 1).min((b.h - 1) as usize);
            let wy = ((fy - y0 as f32) * 256.0) as u32;
            let (r0, r1) = (&b.small[y0 * b.w as usize..(y0 + 1) * b.w as usize], &b.small[y1 * b.w as usize..(y1 + 1) * b.w as usize]);
            let row = self.row(y);
            for x in clip.x0..clip.x1 {
                let (x0, x1, wx) = b.xs[x as usize];
                let d = row[x as usize];
                let mut px = 0xFF00_0000u32;
                for (k, sh) in [16u32, 8, 0].iter().enumerate() {
                    let top = r0[x0][k] * (256 - wx) + r0[x1][k] * wx;
                    let bot = r1[x0][k] * (256 - wx) + r1[x1][k] * wx;
                    let blur = ((top * (256 - wy) + bot * wy) >> 16) & 255;
                    px |= ((((d >> sh) & 255) * ia + blur * a) >> 8) << sh;
                }
                row[x as usize] = px;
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

pub struct Blur {
    w: i32,
    h: i32,
    f: i32,
    small: Vec<[u32; 3]>,
    xs: Vec<(usize, usize, u32)>,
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
