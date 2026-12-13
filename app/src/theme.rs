//! Colours: two fixed palettes and an accent that every other colour is derived from.

use crate::gfx::Color;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Light,
    Dark,
    Auto,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub win: Color,
    pub surface: Color,
    pub surface2: Color,
    pub surface3: Color,
    pub line: Color,
    pub line_strong: Color,
    pub card_bd: Color,
    pub text: Color,
    pub text2: Color,
    pub text3: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    pub seg_bg: Color,
    pub seg_thumb: Color,
    pub log_bg: Color,
    pub kbd: Color,
    pub dis_fg: Color,
    pub sidebar: Color,
    pub bar: Color,
    pub scrim: Color,
    pub shadow: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub on_accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub accent_soft2: Color,
    pub accent_line: Color,
    pub accent_dis: Color,
    pub tooltip_bg: Color,
    pub tooltip_fg: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Color) -> Palette {
        let (win, surface, surface2, surface3, line, line_strong, card_bd, text, text2, text3) = if dark {
            (0x0d0f13, 0x14171d, 0x191d24, 0x222731, 0x232832, 0x353c4a, 0x2e3541, 0xe9ecf2, 0xa3abba, 0x6f7889)
        } else {
            (0xf4f6f9, 0xffffff, 0xf6f7fa, 0xe9ecf1, 0xe2e5eb, 0xcbd0da, 0xd2d7e0, 0x11151c, 0x4b5363, 0x7b8394)
        };
        let c = Color::rgb;
        let (win, surface, surface3) = (c(win), c(surface), c(surface3));
        let win_tint = win.mix(accent, 0.025);
        let (good, warn, bad) = if dark { (c(0x3ccf74), c(0xf0b04a), c(0xff6b70)) } else { (c(0x16a34a), c(0xc77d0a), c(0xdc3d43)) };
        let (_, s, l) = accent.to_hsl();
        let h = accent.to_hsl().0;
        let ink = if dark {
            Color::from_hsl(h, s.min(0.9), l.max(0.64))
        } else {
            Color::from_hsl(h, s, l.min(0.37))
        };
        let on_accent = if accent.luminance() > 0.5 { c(0x06100c) } else { c(0xffffff) };
        Palette {
            dark,
            win: win_tint,
            surface,
            surface2: c(surface2),
            surface3,
            line: c(line),
            line_strong: c(line_strong),
            card_bd: c(card_bd),
            text: c(text),
            text2: c(text2),
            text3: c(text3),
            good,
            warn,
            bad,
            seg_bg: if dark { c(0x0d1014) } else { c(0xeceff4) },
            seg_thumb: if dark { c(0x262c37) } else { c(0xffffff) },
            log_bg: if dark { c(0x0a0c10) } else { c(0xf1f3f7) },
            kbd: if dark { c(0x1d222b) } else { c(0xeef0f4) },
            dis_fg: if dark { c(0x4a5160) } else { c(0xaab1be) },
            sidebar: surface.mix(win_tint, 0.62),
            bar: surface.mix(win_tint, 0.45),
            scrim: Color::rgba(0x060810, 107),
            shadow: Color::rgba(0x000000, if dark { 150 } else { 70 }),
            accent,
            accent_ink: ink,
            on_accent,
            accent_hover: accent.mix(c(0xffffff), 0.14),
            accent_soft: surface.mix(accent, 0.13),
            accent_soft2: surface.mix(accent, 0.22),
            accent_line: surface.mix(accent, 0.45),
            accent_dis: surface.mix(accent, 0.38),
            tooltip_bg: c(text),
            tooltip_fg: win_tint,
        }
    }
}

/// The twenty colours offered as accents, in the order the launcher icons use.
pub const ACCENTS: [(u32, &str); 20] = [
    (0x7B2DDC, "Violet"),
    (0xD32F2F, "Red"),
    (0xE91E63, "Pink"),
    (0x9C27B0, "Purple"),
    (0x673AB7, "Deep purple"),
    (0x3F51B5, "Indigo"),
    (0x2196F3, "Blue"),
    (0x03A9F4, "Light blue"),
    (0x00BCD4, "Cyan"),
    (0x009688, "Teal"),
    (0x4CAF50, "Green"),
    (0x8BC34A, "Light green"),
    (0xCDDC39, "Lime"),
    (0xE6C400, "Yellow"),
    (0xFFC107, "Amber"),
    (0xFF9800, "Orange"),
    (0xFF5722, "Deep orange"),
    (0x795548, "Brown"),
    (0x9E9E9E, "Gray"),
    (0x607D8B, "Blue gray"),
];

pub const DEFAULT_ACCENT: u32 = 0x2196F3;
