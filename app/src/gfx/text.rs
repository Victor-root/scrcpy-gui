//! Text drawn from glyph bitmaps that Windows rasterises once and we cache.

use super::raster::Accum;
use super::{Canvas, Color, Mask};
use crate::win32::*;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Font {
    pub mono: bool,
    pub weight: u16,
    /// Size in half logical pixels.
    pub size2: u16,
}

impl Font {
    pub const fn ui(size2: u16, weight: u16) -> Font {
        Font { mono: false, weight, size2 }
    }
    pub const fn mono(size2: u16) -> Font {
        Font { mono: true, weight: 400, size2 }
    }
}

/// Glyph outlines are read at this size, so that they are unhinted and exact.
const REF: i32 = 1024;
/// Horizontal sub-pixel positions a glyph bitmap is cached for.
const SUBS: i32 = 4;

type Pt = (f32, f32);

/// A glyph in em units, y pointing up.
struct Outline {
    adv: f32,
    contours: Vec<Vec<Pt>>,
}

struct Glyph {
    left: i32,
    top: i32,
    mask: Mask,
}

struct Face {
    hfont: HFONT,
    ascent: f32,
    descent: f32,
    outlines: HashMap<char, Rc<Outline>>,
}

pub struct Text {
    dc: HDC,
    faces: HashMap<(bool, u16), Face>,
    bitmaps: HashMap<(bool, u16, i32, char, i32), Rc<Glyph>>,
    pub scale: f32,
    ui_family: Vec<u16>,
    mono_family: Vec<u16>,
}

fn fixed(b: &[u8], o: usize) -> f32 {
    i16::from_le_bytes([b[o + 2], b[o + 3]]) as f32 + u16::from_le_bytes([b[o], b[o + 1]]) as f32 / 65536.0
}

fn point(b: &[u8], o: usize) -> Pt {
    (fixed(b, o) / REF as f32, fixed(b, o + 4) / REF as f32)
}

/// Reads the TrueType polygons Windows returns for a glyph.
fn parse_outline(b: &[u8]) -> Vec<Vec<Pt>> {
    let mut contours = Vec::new();
    let mut i = 0;
    while i + 16 <= b.len() {
        let end = i + u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        let mut cur = point(b, i + 8);
        let mut pts = vec![cur];
        let mut j = i + 16;
        while j + 4 <= end {
            let kind = u16::from_le_bytes([b[j], b[j + 1]]);
            let n = u16::from_le_bytes([b[j + 2], b[j + 3]]) as usize;
            let seg: Vec<Pt> = (0..n).map(|k| point(b, j + 4 + 8 * k)).collect();
            if kind == 1 {
                for &p in &seg {
                    pts.push(p);
                    cur = p;
                }
            } else {
                for k in 0..n.saturating_sub(1) {
                    let c = seg[k];
                    let e = if k + 2 == n { seg[k + 1] } else { ((c.0 + seg[k + 1].0) / 2.0, (c.1 + seg[k + 1].1) / 2.0) };
                    for s in 1..=6 {
                        let t = s as f32 / 6.0;
                        let (u, w) = ((1.0 - t) * (1.0 - t), t * t);
                        let m = 2.0 * t * (1.0 - t);
                        pts.push((u * cur.0 + m * c.0 + w * e.0, u * cur.1 + m * c.1 + w * e.1));
                    }
                    cur = e;
                }
            }
            j += 4 + 8 * n;
        }
        contours.push(pts);
        i = end.max(i + 16);
    }
    contours
}

impl Text {
    pub fn new(ui_family: &str) -> Text {
        let dc = unsafe { CreateCompatibleDC(0) };
        Text { dc, faces: HashMap::new(), bitmaps: HashMap::new(), scale: 1.0, ui_family: wide(ui_family), mono_family: wide("Consolas") }
    }

    fn px(&self, f: Font) -> f32 {
        (f.size2 as f32 / 2.0) * self.scale
    }

    fn face(&mut self, f: Font) -> &mut Face {
        let (dc, ui, mono) = (self.dc, self.ui_family.as_ptr(), self.mono_family.as_ptr());
        self.faces.entry((f.mono, f.weight)).or_insert_with(|| unsafe {
            let hfont = CreateFontW(
                -REF,
                0,
                0,
                0,
                f.weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                if f.mono { mono } else { ui },
            );
            SelectObject(dc, hfont);
            let mut tm: TEXTMETRICW = std::mem::zeroed();
            GetTextMetricsW(dc, &mut tm);
            Face { hfont, ascent: tm.tmAscent as f32 / REF as f32, descent: tm.tmDescent as f32 / REF as f32, outlines: HashMap::new() }
        })
    }

    pub fn ascent(&mut self, f: Font) -> f32 {
        let px = self.px(f);
        (self.face(f).ascent * px).round() / self.scale
    }

    pub fn line_height(&mut self, f: Font) -> f32 {
        let px = self.px(f);
        let fc = self.face(f);
        ((fc.ascent + fc.descent) * px).round() / self.scale
    }

    fn outline(&mut self, f: Font, ch: char) -> Rc<Outline> {
        let dc = self.dc;
        let face = self.face(f);
        if let Some(o) = face.outlines.get(&ch) {
            return o.clone();
        }
        let o = unsafe {
            SelectObject(dc, face.hfont);
            let one = FIXED { fract: 0, value: 1 };
            let mat = MAT2 { eM11: one, eM12: FIXED::default(), eM21: FIXED::default(), eM22: one };
            let mut m = GLYPHMETRICS::default();
            let size = GetGlyphOutlineW(dc, ch as u32, GGO_NATIVE, &mut m, 0, std::ptr::null_mut(), &mat);
            let adv = m.gmCellIncX as f32 / REF as f32;
            let mut contours = Vec::new();
            if size != GDI_ERROR && size > 0 {
                let mut buf = vec![0u8; size as usize];
                GetGlyphOutlineW(dc, ch as u32, GGO_NATIVE, &mut m, size, buf.as_mut_ptr() as *mut _, &mat);
                contours = parse_outline(&buf);
            }
            Outline { adv, contours }
        };
        let o = Rc::new(o);
        self.face(f).outlines.insert(ch, o.clone());
        o
    }

    /// The glyph rasterised at a quarter pixel offset to the right.
    fn glyph(&mut self, f: Font, ch: char, sub: i32) -> Rc<Glyph> {
        let px = self.px(f);
        let key = (f.mono, f.weight, (px * 8.0).round() as i32, ch, sub);
        if let Some(g) = self.bitmaps.get(&key) {
            return g.clone();
        }
        let o = self.outline(f, ch);
        let dx = sub as f32 / SUBS as f32;
        let place = |p: &Pt| (p.0 * px + dx, -p.1 * px);
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in o.contours.iter().flatten() {
            let (x, y) = place(p);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let g = if x0 > x1 {
            Glyph { left: 0, top: 0, mask: Mask { w: 0, h: 0, data: Vec::new() } }
        } else {
            let (bx, by) = (x0.floor() as i32 - 1, y0.floor() as i32 - 1);
            let (w, h) = (x1.ceil() as i32 + 1 - bx, y1.ceil() as i32 + 1 - by);
            let mut acc = Accum::new(w, h);
            for c in &o.contours {
                let pts: Vec<Pt> = c.iter().map(|p| {
                    let (x, y) = place(p);
                    (x - bx as f32, y - by as f32)
                }).collect();
                acc.contour(&pts);
            }
            Glyph { left: bx, top: by, mask: acc.finish() }
        };
        let g = Rc::new(g);
        self.bitmaps.insert(key, g.clone());
        g
    }

    /// Rasterises the usual characters up front, so that no frame pays for it later.
    pub fn warm(&mut self, fonts: &[Font]) {
        let chars: Vec<char> = (0x20u8..0x7f).map(|b| b as char).chain("éèêëàâäçôöûùüïîÉÈÊÀÂÇÔÙÛÎ…·°×’«»".chars()).collect();
        for &f in fonts {
            for &c in &chars {
                for sub in 0..SUBS {
                    self.glyph(f, c, sub);
                }
            }
        }
    }

    /// Advance in canvas pixels.
    fn advance(&mut self, f: Font, ch: char) -> f32 {
        let px = self.px(f);
        self.outline(f, ch).adv * px
    }

    /// Width in logical pixels.
    pub fn width(&mut self, f: Font, s: &str, spacing: f32) -> f32 {
        let mut w = 0.0;
        for ch in s.chars() {
            w += self.advance(f, ch) + spacing * self.scale;
        }
        w / self.scale
    }

    /// Draws with the baseline at `y` and the left edge at `x`, in canvas pixels.
    pub fn draw(&mut self, cv: &mut Canvas, f: Font, s: &str, pos: (f32, f32), c: Color, spacing: f32) {
        let (x, y) = pos;
        let mut pen = x;
        let by = y.round() as i32;
        for ch in s.chars() {
            let q = (pen * SUBS as f32).round() as i32;
            let g = self.glyph(f, ch, q.rem_euclid(SUBS));
            if g.mask.w > 0 {
                cv.draw_mask(&g.mask, q.div_euclid(SUBS) + g.left, by + g.top, c);
            }
            pen += self.advance(f, ch) + spacing * self.scale;
        }
    }

    /// Cuts `s` to fit `max` logical pixels, ending with an ellipsis.
    pub fn fit(&mut self, f: Font, s: &str, max: f32, spacing: f32) -> String {
        if self.width(f, s, spacing) <= max {
            return s.to_string();
        }
        let dots = self.width(f, "…", spacing);
        let mut out = String::new();
        let mut w = 0.0;
        for ch in s.chars() {
            let cw = (self.advance(f, ch) + spacing * self.scale) / self.scale;
            if w + cw + dots > max {
                break;
            }
            w += cw;
            out.push(ch);
        }
        out.push('…');
        out
    }

    /// Splits at spaces so every line fits `max` logical pixels.
    pub fn wrap(&mut self, f: Font, s: &str, max: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for word in s.split(' ') {
            let trial = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
            if self.width(f, &trial, 0.0) <= max || cur.is_empty() {
                cur = trial;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }
}
