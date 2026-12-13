//! Text drawn from glyph bitmaps that Windows rasterises once and we cache.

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

struct Glyph {
    adv: f32,
    left: i32,
    top: i32,
    mask: Mask,
}

struct Face {
    hfont: HFONT,
    ascent: i32,
    descent: i32,
    glyphs: HashMap<char, Rc<Glyph>>,
}

pub struct Text {
    dc: HDC,
    faces: HashMap<(bool, u16, i32), Face>,
    pub scale: f32,
    ui_family: Vec<u16>,
    mono_family: Vec<u16>,
}

impl Text {
    pub fn new(ui_family: &str) -> Text {
        let dc = unsafe { CreateCompatibleDC(0) };
        Text { dc, faces: HashMap::new(), scale: 1.0, ui_family: wide(ui_family), mono_family: wide("Consolas") }
    }

    fn px(&self, f: Font) -> i32 {
        ((f.size2 as f32 / 2.0) * self.scale).round().max(1.0) as i32
    }

    fn face(&mut self, f: Font) -> &mut Face {
        let px = self.px(f);
        let key = (f.mono, f.weight, px);
        let (dc, ui, mono) = (self.dc, self.ui_family.as_ptr(), self.mono_family.as_ptr());
        self.faces.entry(key).or_insert_with(|| unsafe {
            let hfont = CreateFontW(
                -px,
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
            Face { hfont, ascent: tm.tmAscent, descent: tm.tmDescent, glyphs: HashMap::new() }
        })
    }

    pub fn ascent(&mut self, f: Font) -> f32 {
        self.face(f).ascent as f32 / self.scale
    }

    pub fn line_height(&mut self, f: Font) -> f32 {
        let fc = self.face(f);
        (fc.ascent + fc.descent) as f32 / self.scale
    }

    fn glyph(&mut self, f: Font, ch: char) -> Rc<Glyph> {
        let dc = self.dc;
        let face = self.face(f);
        if let Some(g) = face.glyphs.get(&ch) {
            return g.clone();
        }
        let g = unsafe {
            SelectObject(dc, face.hfont);
            let mat = MAT2 {
                eM11: FIXED { fract: 0, value: 1 },
                eM12: FIXED::default(),
                eM21: FIXED::default(),
                eM22: FIXED { fract: 0, value: 1 },
            };
            let mut m = GLYPHMETRICS::default();
            let size = GetGlyphOutlineW(dc, ch as u32, GGO_GRAY8_BITMAP, &mut m, 0, std::ptr::null_mut(), &mat);
            let adv = m.gmCellIncX as f32;
            if size == GDI_ERROR || size == 0 || m.gmBlackBoxX == 0 || m.gmBlackBoxY == 0 {
                Glyph { adv, left: 0, top: 0, mask: Mask { w: 0, h: 0, data: Vec::new() } }
            } else {
                let mut buf = vec![0u8; size as usize];
                GetGlyphOutlineW(dc, ch as u32, GGO_GRAY8_BITMAP, &mut m, size, buf.as_mut_ptr() as *mut _, &mat);
                let (w, h) = (m.gmBlackBoxX as i32, m.gmBlackBoxY as i32);
                let stride = ((w + 3) / 4 * 4) as usize;
                let mut data = Vec::with_capacity((w * h) as usize);
                for y in 0..h as usize {
                    for x in 0..w as usize {
                        let v = buf[y * stride + x] as u32;
                        data.push(((v * 255 + 32) / 64).min(255) as u8);
                    }
                }
                Glyph { adv: m.gmCellIncX as f32, left: m.gmptGlyphOrigin.x, top: m.gmptGlyphOrigin.y, mask: Mask { w, h, data } }
            }
        };
        let g = Rc::new(g);
        self.face(f).glyphs.insert(ch, g.clone());
        g
    }

    /// Rasterises the usual characters up front, so that no frame pays for it later.
    pub fn warm(&mut self, fonts: &[Font]) {
        let chars: Vec<char> = (0x20u8..0x7f).map(|b| b as char).chain("éèêëàâäçôöûùüïîÉÈÊÀÂÇÔÙÛÎ…·°×’«»".chars()).collect();
        for &f in fonts {
            for &c in &chars {
                self.glyph(f, c);
            }
        }
    }

    /// Width in logical pixels.
    pub fn width(&mut self, f: Font, s: &str, spacing: f32) -> f32 {
        let mut w = 0.0;
        for ch in s.chars() {
            w += self.glyph(f, ch).adv + spacing * self.scale;
        }
        w / self.scale
    }

    /// Draws with the baseline at `y` and the left edge at `x`, in canvas pixels.
    pub fn draw(&mut self, cv: &mut Canvas, f: Font, s: &str, pos: (f32, f32), c: Color, spacing: f32) {
        let (x, y) = pos;
        let mut pen = x.round();
        let by = y.round() as i32;
        for ch in s.chars() {
            let g = self.glyph(f, ch);
            if g.mask.w > 0 {
                cv.draw_mask(&g.mask, pen as i32 + g.left, by - g.top, c);
            }
            pen += g.adv + spacing * self.scale;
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
            let cw = (self.glyph(f, ch).adv + spacing * self.scale) / self.scale;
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
