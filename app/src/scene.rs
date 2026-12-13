//! What a frame is made of: an ordered list of draw commands, compared with the
//! previous frame so that only the changed region is repainted.

use crate::gfx::icons::{Icon, IconCache};
use crate::gfx::text::{Font, Text};
use crate::gfx::{Canvas, Color, IRect, RectF};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum Cmd {
    Fill { r: RectF, rad: f32, c: Color },
    Stroke { r: RectF, rad: f32, w: f32, c: Color },
    Shadow { r: RectF, rad: f32, blur: f32, c: Color },
    Text { x: f32, y: f32, s: String, f: Font, c: Color, sp: f32 },
    Icon { icon: Icon, x: f32, y: f32, size: f32, c: Color, rot: u8 },
    Clip(RectF),
    Unclip,
    Backdrop { t: f32, dim: Color },
}

pub struct Item {
    pub cmd: Cmd,
    pub bounds: RectF,
    hash: u64,
}

fn mix(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x100000001b3);
}

fn hf(h: &mut u64, v: f32) {
    mix(h, v.to_bits() as u64);
}

fn hc(h: &mut u64, c: Color) {
    mix(h, (c.r as u64) << 24 | (c.g as u64) << 16 | (c.b as u64) << 8 | c.a as u64);
}

fn hr(h: &mut u64, r: &RectF) {
    hf(h, r.x);
    hf(h, r.y);
    hf(h, r.w);
    hf(h, r.h);
}

impl Cmd {
    fn hash(&self, bounds: &RectF) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        hr(&mut h, bounds);
        match self {
            Cmd::Fill { r, rad, c } => {
                mix(&mut h, 1);
                hr(&mut h, r);
                hf(&mut h, *rad);
                hc(&mut h, *c);
            }
            Cmd::Stroke { r, rad, w, c } => {
                mix(&mut h, 2);
                hr(&mut h, r);
                hf(&mut h, *rad);
                hf(&mut h, *w);
                hc(&mut h, *c);
            }
            Cmd::Shadow { r, rad, blur, c } => {
                mix(&mut h, 3);
                hr(&mut h, r);
                hf(&mut h, *rad);
                hf(&mut h, *blur);
                hc(&mut h, *c);
            }
            Cmd::Text { x, y, s, f, c, sp } => {
                mix(&mut h, 4);
                hf(&mut h, *x);
                hf(&mut h, *y);
                for b in s.bytes() {
                    mix(&mut h, b as u64);
                }
                mix(&mut h, f.weight as u64 | (f.size2 as u64) << 16 | (f.mono as u64) << 32);
                hc(&mut h, *c);
                hf(&mut h, *sp);
            }
            Cmd::Icon { icon, x, y, size, c, rot } => {
                mix(&mut h, 5 + (*rot as u64) * 16);
                mix(&mut h, *icon as u64);
                hf(&mut h, *x);
                hf(&mut h, *y);
                hf(&mut h, *size);
                hc(&mut h, *c);
            }
            Cmd::Clip(r) => {
                mix(&mut h, 6);
                hr(&mut h, r);
            }
            Cmd::Unclip => mix(&mut h, 7),
            Cmd::Backdrop { t, dim } => {
                mix(&mut h, 8);
                hf(&mut h, *t);
                hc(&mut h, *dim);
            }
        }
        h
    }
}

pub struct Scene {
    pub items: Vec<Item>,
    clips: Vec<RectF>,
    pub window: RectF,
    /// Multiplies the opacity of everything drawn from now on, for fading layers.
    pub alpha: f32,
}

impl Scene {
    pub fn new(window: RectF) -> Scene {
        Scene { items: Vec::with_capacity(900), clips: vec![window], window, alpha: 1.0 }
    }

    fn push(&mut self, cmd: Cmd, bounds: RectF) {
        let clip = *self.clips.last().unwrap();
        let b = bounds.intersect(&clip);
        let hash = cmd.hash(&b);
        self.items.push(Item { cmd, bounds: b, hash });
    }

    pub fn fill(&mut self, r: RectF, rad: f32, c: Color) {
        let c = c.alpha(self.alpha);
        if c.a == 0 || r.is_empty() {
            return;
        }
        self.push(Cmd::Fill { r, rad, c }, r.inset(-1.0));
    }

    pub fn stroke(&mut self, r: RectF, rad: f32, w: f32, c: Color) {
        let c = c.alpha(self.alpha);
        if c.a == 0 || r.is_empty() {
            return;
        }
        self.push(Cmd::Stroke { r, rad, w, c }, r.inset(-1.0));
    }

    pub fn shadow(&mut self, r: RectF, rad: f32, blur: f32, c: Color) {
        let c = c.alpha(self.alpha);
        self.push(Cmd::Shadow { r, rad, blur, c }, r.inset(-blur - 1.0));
    }

    pub fn circle(&mut self, cx: f32, cy: f32, rad: f32, c: Color) {
        self.fill(RectF::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, c);
    }

    pub fn icon(&mut self, icon: Icon, cx: f32, cy: f32, size: f32, c: Color) {
        self.icon_rot(icon, cx, cy, size, c, 0);
    }

    pub fn icon_rot(&mut self, icon: Icon, cx: f32, cy: f32, size: f32, c: Color, rot: u8) {
        let (r, c) = (RectF::new(cx - size / 2.0, cy - size / 2.0, size, size), c.alpha(self.alpha));
        self.push(Cmd::Icon { icon, x: r.x, y: r.y, size, c, rot }, r.inset(-1.0));
    }

    /// Draws `s` with its left edge at `x` and its text line centred on `cy`.
    pub fn text(&mut self, t: &mut Text, f: Font, s: &str, pos: (f32, f32), c: Color, sp: f32) -> f32 {
        let (x, cy) = pos;
        let c = c.alpha(self.alpha);
        let w = t.width(f, s, sp);
        let asc = t.ascent(f);
        let lh = t.line_height(f);
        let y = cy - lh / 2.0 + asc;
        self.push(Cmd::Text { x, y, s: s.to_string(), f, c, sp }, RectF::new(x - 1.0, cy - lh / 2.0 - 1.0, w + 2.0, lh + 2.0));
        w
    }

    pub fn text_right(&mut self, t: &mut Text, f: Font, s: &str, pos: (f32, f32), c: Color, sp: f32) -> f32 {
        let w = t.width(f, s, sp);
        self.text(t, f, s, (pos.0 - w, pos.1), c, sp);
        w
    }

    pub fn text_center(&mut self, t: &mut Text, f: Font, s: &str, pos: (f32, f32), c: Color, sp: f32) -> f32 {
        let w = t.width(f, s, sp);
        self.text(t, f, s, (pos.0 - w / 2.0, pos.1), c, sp);
        w
    }

    pub fn clip(&mut self, r: RectF) {
        let cur = *self.clips.last().unwrap();
        let n = cur.intersect(&r);
        self.clips.push(n);
        self.items.push(Item { cmd: Cmd::Clip(n), bounds: RectF::default(), hash: Cmd::Clip(n).hash(&RectF::default()) });
    }

    pub fn unclip(&mut self) {
        if self.clips.len() > 1 {
            self.clips.pop();
        }
        self.items.push(Item { cmd: Cmd::Unclip, bounds: RectF::default(), hash: Cmd::Unclip.hash(&RectF::default()) });
    }

    pub fn backdrop(&mut self, t: f32, dim: Color) {
        let w = self.window;
        self.push(Cmd::Backdrop { t, dim }, w);
    }

    pub fn current_clip(&self) -> RectF {
        *self.clips.last().unwrap()
    }

    pub fn has_backdrop(&self) -> bool {
        self.items.iter().any(|i| matches!(i.cmd, Cmd::Backdrop { .. }))
    }
}

/// Union of every region where the two frames differ, or None when identical.
pub fn changed(old: &[Item], new: &[Item]) -> Option<RectF> {
    if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a.hash == b.hash) {
        return None;
    }
    let mut pool: HashMap<u64, Vec<usize>> = HashMap::with_capacity(old.len());
    for (i, it) in old.iter().enumerate() {
        pool.entry(it.hash).or_default().push(i);
    }
    let mut dirty = RectF::default();
    for it in new {
        match pool.get_mut(&it.hash) {
            Some(v) if !v.is_empty() => {
                v.pop();
            }
            _ => dirty = dirty.union(&it.bounds),
        }
    }
    for v in pool.values() {
        for &i in v {
            dirty = dirty.union(&old[i].bounds);
        }
    }
    Some(dirty)
}

pub struct Renderer {
    pub canvas: Canvas,
    pub icons: IconCache,
    pub scale: f32,
    prev: Vec<Item>,
    snap: Option<(Canvas, Canvas)>,
    snap_valid: bool,
    shadows: HashMap<(i32, i32, i32, i32), crate::gfx::Mask>,
    had_backdrop: bool,
}

impl Renderer {
    pub fn new(canvas: Canvas, scale: f32) -> Renderer {
        Renderer {
            snap: None, canvas, icons: IconCache::new(), scale, prev: Vec::new(), snap_valid: false, shadows: HashMap::new(), had_backdrop: false }
    }

    /// Allocates the dialog backdrop buffers when nothing else is going on, so that opening a
    /// dialog does not pay for them and resizing the window never does.
    pub fn warm_idle(&mut self) {
        let (w, h) = (self.canvas.w, self.canvas.h);
        if !self.snap.as_ref().is_some_and(|(a, _)| a.w == w && a.h == h) {
            self.snap = Some((Canvas::new(w, h), Canvas::new(w, h)));
            self.snap_valid = false;
        }
    }

    /// Builds the shadow picture of a shape of this size ahead of time.
    pub fn warm_shadow(&mut self, w: f32, h: f32, rad: f32, blur: f32) {
        let s = self.scale;
        let sb = (blur * s).ceil();
        let (pw, ph) = ((w * s).round() as i32, (h * s).round() as i32);
        let key = (pw, ph, (rad * s).round() as i32, sb as i32);
        self.shadows.entry(key).or_insert_with(|| Canvas::shadow_mask(pw, ph, rad * s, sb));
    }

    pub fn warm_icons(&mut self, sizes: &[f32]) {
        for &icon in crate::gfx::icons::ALL {
            for &sz in sizes {
                self.icons.get(icon, (sz * self.scale).round() as i32, 0);
            }
        }
    }

    pub fn force_full(&mut self) {
        self.prev.clear();
    }

    pub fn reset(&mut self, canvas: Canvas, scale: f32) {
        self.scale = scale;
        self.prev.clear();
        self.snap = None;
        self.snap_valid = false;
        self.had_backdrop = false;
        self.canvas = canvas;
    }

    /// Repaints what changed since the last frame; returns the pixel region to present.
    pub fn render(&mut self, scene: Scene, text: &mut Text, bg: Color) -> Option<IRect> {
        let full = self.prev.is_empty();
        let has_bd = scene.has_backdrop();
        let mut dirty = if full { Some(scene.window) } else { changed(&self.prev, &scene.items) };
        if has_bd && !self.had_backdrop {
            self.snap_valid = false;
            dirty = Some(scene.window);
        }
        if !has_bd {
            self.snap_valid = false;
        }
        self.had_backdrop = has_bd;
        let dirty = dirty?;
        let area = IRect::from_rect(&dirty.inset(-1.0), self.scale).intersect(&IRect { x0: 0, y0: 0, x1: self.canvas.w, y1: self.canvas.h });
        if area.is_empty() {
            self.prev = scene.items;
            return None;
        }
        self.paint(&scene, text, area, bg);
        self.prev = scene.items;
        Some(area)
    }

    fn paint(&mut self, scene: &Scene, text: &mut Text, area: IRect, bg: Color) {
        let s = self.scale;
        let mut stack: Vec<IRect> = vec![area];
        self.canvas.set_clip(area);
        let start = if self.snap_valid { scene.items.iter().position(|i| matches!(i.cmd, Cmd::Backdrop { .. })).unwrap_or(0) } else { 0 };
        if start == 0 {
            self.canvas.fill_rect_clip(bg);
        }
        let area_f = RectF::new(area.x0 as f32 / s, area.y0 as f32 / s, (area.x1 - area.x0) as f32 / s, (area.y1 - area.y0) as f32 / s);
        for it in &scene.items[start..] {
            match &it.cmd {
                Cmd::Clip(r) => {
                    let ir = IRect::from_rect(r, s);
                    let n = ir.intersect(stack.last().unwrap());
                    stack.push(n);
                    self.canvas.set_clip(n);
                    continue;
                }
                Cmd::Unclip => {
                    if stack.len() > 1 {
                        stack.pop();
                    }
                    self.canvas.set_clip(*stack.last().unwrap());
                    continue;
                }
                _ => {}
            }
            if !it.bounds.intersects(&area_f) || self.canvas.clip().is_empty() {
                continue;
            }
            match &it.cmd {
                Cmd::Fill { r, rad, c } => self.canvas.fill_rrect(scaled(r, s), rad * s, *c),
                Cmd::Stroke { r, rad, w, c } => self.canvas.stroke_rrect(scaled(r, s), rad * s, w * s, *c),
                Cmd::Shadow { r, rad, blur, c } => {
                    let (sr, sb) = (scaled(r, s), (blur * s).ceil());
                    let (w, h) = (sr.w.round() as i32, sr.h.round() as i32);
                    let key = (w, h, (rad * s).round() as i32, sb as i32);
                    let mask = self.shadows.entry(key).or_insert_with(|| Canvas::shadow_mask(w, h, rad * s, sb));
                    self.canvas.draw_mask(mask, sr.x.round() as i32 - sb as i32, sr.y.round() as i32 - sb as i32, *c);
                }
                Cmd::Text { x, y, s: txt, f, c, sp } => text.draw(&mut self.canvas, *f, txt, (x * s, y * s), *c, *sp),
                Cmd::Icon { icon, x, y, size, c, rot } => {
                    let px = (size * s).round() as i32;
                    let m = self.icons.get(*icon, px, *rot);
                    self.canvas.draw_mask(m, (x * s).round() as i32, (y * s).round() as i32, *c);
                }
                Cmd::Backdrop { t, dim } => {
                    if !self.snap_valid {
                        let saved = self.canvas.clip();
                        self.canvas.set_clip(IRect { x0: 0, y0: 0, x1: self.canvas.w, y1: self.canvas.h });
                        let (w, h) = (self.canvas.w, self.canvas.h);
                        if !self.snap.as_ref().is_some_and(|(a, _)| a.w == w && a.h == h) {
                            self.snap = Some((Canvas::new(w, h), Canvas::new(w, h)));
                        }
                        if let Some((sharp, dark)) = &mut self.snap {
                            sharp.copy_all_from(&self.canvas);
                            self.canvas.blurred_dimmed_into(dark, 1, *dim);
                        }
                        self.snap_valid = true;
                        self.canvas.set_clip(saved);
                    }
                    if let Some((sharp, dark)) = &self.snap {
                        self.canvas.lerp_from(sharp, dark, *t);
                    }
                }
                Cmd::Clip(_) | Cmd::Unclip => {}
            }
        }
    }
}

fn scaled(r: &RectF, s: f32) -> RectF {
    RectF::new(r.x * s, r.y * s, r.w * s, r.h * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(second: u32) -> Scene {
        let mut s = Scene::new(RectF::new(0.0, 0.0, 100.0, 100.0));
        s.fill(RectF::new(10.0, 10.0, 20.0, 20.0), 4.0, Color::rgb(0x112233));
        s.fill(RectF::new(60.0, 60.0, 20.0, 20.0), 4.0, Color::rgb(second));
        s
    }

    #[test]
    fn identical_frames_repaint_nothing() {
        assert!(changed(&scene(1).items, &scene(1).items).is_none());
    }

    #[test]
    fn only_the_changed_item_is_repainted() {
        let d = changed(&scene(1).items, &scene(2).items).expect("a change");
        assert!(d.x >= 58.0 && d.right() <= 82.0 && d.y >= 58.0 && d.bottom() <= 82.0, "{:?}", d);
    }

    #[test]
    fn an_added_item_dirties_its_own_area() {
        let a = scene(1);
        let mut b = scene(1);
        b.fill(RectF::new(0.0, 0.0, 5.0, 5.0), 0.0, Color::rgb(0xffffff));
        let d = changed(&a.items, &b.items).unwrap();
        assert!(d.right() <= 7.0 && d.bottom() <= 7.0);
    }
}
