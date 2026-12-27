//! The immediate-mode toolkit: input state, animation and every control the application uses.

use crate::gfx::icons::Icon;
use crate::gfx::text::{Font, Text};
use crate::gfx::{Color, RectF};
use crate::i18n::Lang;
use crate::platform;
use crate::scene::Scene;
use crate::theme::Palette;
use crate::win32::*;
use std::collections::{HashMap, HashSet};

pub type Id = u64;

pub const T13: Font = Font::ui(26, 400);
pub const T13S: Font = Font::ui(26, 600);
pub const T125: Font = Font::ui(25, 400);
pub const T125S: Font = Font::ui(25, 600);
pub const T12: Font = Font::ui(24, 400);
pub const T12S: Font = Font::ui(24, 600);
pub const T115: Font = Font::ui(23, 400);
pub const T11: Font = Font::ui(22, 400);
pub const T11S: Font = Font::ui(22, 600);
pub const T10S: Font = Font::ui(21, 600);
pub const T15S: Font = Font::ui(30, 600);
pub const T18S: Font = Font::ui(36, 600);
pub const M12: Font = Font::mono(24);
pub const M115: Font = Font::mono(23);
pub const M11: Font = Font::mono(22);

pub const ALL_FONTS: [Font; 17] = [T13, T13S, T125, T125S, T12, T12S, T115, T11, T11S, T10S, T15S, T18S, M12, M115, M11, Font::mono(25), Font::ui(27, 600)];

pub fn hid(a: &str, n: u64) -> Id {
    let mut h = 0xcbf29ce484222325u64;
    for b in a.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^= n.wrapping_add(0x9e3779b97f4a7c15);
    h.wrapping_mul(0x100000001b3)
}

#[derive(Clone, Default)]
pub struct FieldState {
    pub text: String,
    pub caret: usize,
    pub anchor: usize,
    pub scroll: f32,
}

impl FieldState {
    pub fn with(text: &str) -> FieldState {
        let n = text.chars().count();
        FieldState { text: text.to_string(), caret: n, anchor: n, scroll: 0.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    None,
    Dot,
    Icon(Icon),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldMode {
    Normal,
    Disabled,
    Bare,
}

impl FieldMode {
    pub fn enabled(on: bool) -> FieldMode {
        if on {
            FieldMode::Normal
        } else {
            FieldMode::Disabled
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Default,
    Danger,
}

pub struct Resp {
    pub hover: bool,
    pub down: bool,
    pub clicked: bool,
}

pub struct Ui {
    pub sc: Scene,
    pub text: Text,
    pub pal: Palette,
    pub lang: Lang,
    pub win: RectF,
    pub now: f64,
    pub dt: f32,
    pub mouse: (f32, f32),
    pub mouse_in: bool,
    pub down: bool,
    pub edge_down: bool,
    pub edge_up: bool,
    pub wheel: f32,
    pub keys: Vec<(u32, bool, bool)>,
    pub block: bool,
    pub animating: bool,
    pub focus: Option<Id>,
    pub active: Option<Id>,
    pub fields: HashMap<Id, FieldState>,
    pub changed: HashSet<Id>,
    pub submitted: HashSet<Id>,
    anims: HashMap<Id, (f32, f32)>,
    pub cursor: u8,
    tip: Option<(Id, String, RectF)>,
    tip_since: f64,
    tip_cur: Option<Id>,
    pub next_wake: Option<f64>,
    focus_since: f64,
    drag_field: bool,
    pub window_focused: bool,
}

impl Ui {
    pub fn new(text: Text, pal: Palette) -> Ui {
        Ui {
            sc: Scene::new(RectF::default()),
            text,
            pal,
            lang: Lang::En,
            win: RectF::default(),
            now: 0.0,
            dt: 0.016,
            mouse: (-1.0, -1.0),
            mouse_in: false,
            down: false,
            edge_down: false,
            edge_up: false,
            wheel: 0.0,
            keys: Vec::new(),
            block: false,
            animating: false,
            focus: None,
            active: None,
            fields: HashMap::new(),
            changed: HashSet::new(),
            submitted: HashSet::new(),
            anims: HashMap::new(),
            cursor: 0,
            tip: None,
            tip_since: 0.0,
            tip_cur: None,
            next_wake: None,
            focus_since: 0.0,
            drag_field: false,
            window_focused: true,
        }
    }

    pub fn begin(&mut self, win: RectF, now: f64, dt: f32) {
        self.sc = Scene::new(win);
        self.win = win;
        self.now = now;
        self.dt = dt;
        self.animating = false;
        self.block = false;
        self.cursor = 0;
        self.next_wake = None;
        self.tip = None;
    }

    pub fn end(&mut self) {
        self.edge_down = false;
        self.edge_up = false;
        self.wheel = 0.0;
        self.keys.clear();
        self.changed.clear();
        self.submitted.clear();
        if self.edge_up_clear() {
            self.active = None;
        }
    }

    fn edge_up_clear(&self) -> bool {
        !self.down
    }

    pub fn wake_at(&mut self, t: f64) {
        self.next_wake = Some(self.next_wake.map_or(t, |c| c.min(t)));
    }

    pub fn anim(&mut self, id: Id, target: f32, k: f32) -> f32 {
        let dt = self.dt;
        let e = self.anims.entry(id).or_insert((target, target));
        if (e.0 - target).abs() > 0.0005 {
            e.0 += (target - e.0) * (1.0 - (-dt * k).exp());
            if (e.0 - target).abs() < 0.002 {
                e.0 = target;
            } else {
                self.animating = true;
            }
        } else {
            e.0 = target;
        }
        e.0
    }

    /// Sets an animated value without easing, for things that must not slide in on first use.
    pub fn snap(&mut self, id: Id, v: f32) {
        self.anims.insert(id, (v, v));
    }

    pub fn tr(&self, s: crate::i18n::S) -> &'static str {
        s.text(self.lang)
    }

    pub fn hover_rect(&self, r: RectF) -> bool {
        !self.block && self.mouse_in && r.contains(self.mouse.0, self.mouse.1) && self.sc.current_clip().contains(self.mouse.0, self.mouse.1)
    }

    pub fn interact(&mut self, id: Id, r: RectF) -> Resp {
        let hover = self.hover_rect(r);
        let mut clicked = false;
        if hover && self.edge_down {
            self.active = Some(id);
        }
        if self.edge_up && self.active == Some(id) {
            clicked = hover;
            self.active = None;
        }
        let down = self.active == Some(id) && self.down;
        Resp { hover, down, clicked }
    }

    pub fn tip(&mut self, id: Id, r: RectF, text: &str) {
        if self.hover_rect(r) && !self.down {
            if self.tip_cur != Some(id) {
                self.tip_cur = Some(id);
                self.tip_since = self.now;
            }
            self.tip = Some((id, text.to_string(), r));
            let due = self.tip_since + 420.0;
            if self.now < due {
                self.wake_at(due);
            }
        } else if self.tip_cur == Some(id) && !self.hover_rect(r) {
            self.tip_cur = None;
        }
    }

    // Text helpers.

    pub fn label(&mut self, f: Font, s: &str, x: f32, cy: f32, c: Color) -> f32 {
        self.sc.text(&mut self.text, f, s, (x, cy), c, 0.0)
    }

    pub fn label_sp(&mut self, f: Font, s: &str, x: f32, cy: f32, c: Color, sp: f32) -> f32 {
        self.sc.text(&mut self.text, f, s, (x, cy), c, sp)
    }

    pub fn label_right(&mut self, f: Font, s: &str, right: f32, cy: f32, c: Color) -> f32 {
        self.sc.text_right(&mut self.text, f, s, (right, cy), c, 0.0)
    }

    pub fn label_center(&mut self, f: Font, s: &str, cx: f32, cy: f32, c: Color) -> f32 {
        self.sc.text_center(&mut self.text, f, s, (cx, cy), c, 0.0)
    }

    pub fn label_fit(&mut self, f: Font, s: &str, x: f32, cy: f32, max: f32, c: Color) {
        let t = self.text.fit(f, s, max, 0.0);
        self.label(f, &t, x, cy, c);
    }

    pub fn width(&mut self, f: Font, s: &str) -> f32 {
        self.text.width(f, s, 0.0)
    }

    // Surfaces.

    pub fn card(&mut self, r: RectF) {
        let p = self.pal;
        self.sc.fill(r, 15.0, p.surface);
        self.sc.stroke(r, 15.0, 1.0, p.card_bd);
    }

    pub fn card_header(&mut self, r: RectF, icon: Icon, title: &str) {
        let p = self.pal;
        self.sc.icon(icon, r.x + 15.0 + 8.0, r.y + 21.0, 16.0, p.accent_ink);
        self.label(T13S, title, r.x + 15.0 + 25.0, r.y + 21.0, p.text);
    }

    pub fn caption(&mut self, s: &str, x: f32, cy: f32) -> f32 {
        let c = self.pal.text3;
        self.label_sp(T11S, &s.to_uppercase(), x, cy, c, 0.77)
    }

    pub fn kbd(&mut self, s: &str, x: f32, cy: f32) -> f32 {
        let p = self.pal;
        let w = (self.width(M11, s) + 12.0).max(22.0);
        let r = RectF::new(x, cy - 10.0, w, 20.0);
        self.sc.fill(r, 6.0, p.kbd);
        self.sc.stroke(r, 6.0, 1.0, p.line_strong);
        self.label_center(M11, s, x + w / 2.0, cy, p.text2);
        w
    }

    pub fn pill(&mut self, s: &str, lead: Lead, pos: (f32, f32), fg: Color, bg: Color) -> f32 {
        let (x, cy) = pos;
        let tw = self.width(T11S, s);
        let iw = match lead {
            Lead::None => 0.0,
            Lead::Dot => 11.0,
            Lead::Icon(_) => 17.0,
        };
        let w = tw + iw + 16.0;
        self.sc.fill(RectF::new(x, cy - 10.0, w, 20.0), 10.0, bg);
        let tx = x + 8.0;
        match lead {
            Lead::Dot => self.sc.circle(tx + 3.0, cy, 3.0, fg),
            Lead::Icon(i) => self.sc.icon(i, tx + 6.0, cy, 12.0, fg),
            Lead::None => {}
        }
        self.label(T11S, s, tx + iw, cy, fg);
        w
    }

    // Buttons.

    pub fn button(&mut self, id: Id, r: RectF, label: &str, icon: Option<Icon>, kind: Kind, enabled: bool) -> bool {
        let p = self.pal;
        let font = if r.h >= 36.0 {
            Font::ui(27, 600)
        } else if r.h >= 32.0 {
            T125S
        } else {
            T12S
        };
        let resp = if enabled { self.interact(id, r) } else { Resp { hover: false, down: false, clicked: false } };
        let h = self.anim(id ^ 1, (resp.hover && enabled) as u8 as f32, 20.0);
        let press = self.anim(id ^ 2, resp.down as u8 as f32, 30.0);
        let rad = if r.h >= 40.0 { 11.0 } else if r.h >= 34.0 { 10.0 } else if r.h <= 26.0 { 8.0 } else { 9.0 };
        let (bg, fg, border) = if !enabled {
            (p.surface3, p.dis_fg, Some(p.line))
        } else {
            match kind {
                Kind::Primary => (p.accent.mix(p.accent_hover, h).mix(Color::rgb(0), press * 0.12), p.on_accent, None),
                Kind::Danger => (p.bad.mix(Color::rgb(0), h * 0.12 + press * 0.1), Color::rgb(0xffffff), None),
                Kind::Default => (p.surface.mix(p.surface2, h), p.text, Some(p.line_strong.mix(p.text2, h * 0.3))),
            }
        };
        if enabled && kind == Kind::Default {
            self.sc.shadow(r.offset(0.0, 1.0), rad, 2.0, p.shadow.alpha(0.12));
        }
        self.sc.fill(r, rad, bg);
        if let Some(b) = border {
            self.sc.stroke(r, rad, 1.0, b);
        }
        let iw = if icon.is_some() { 16.0 + 7.0 } else { 0.0 };
        let tw = self.width(font, label);
        let x0 = r.cx() - (iw + tw) / 2.0;
        if let Some(i) = icon {
            self.sc.icon(i, x0 + 8.0, r.cy(), 16.0, fg);
        }
        self.label(font, label, x0 + iw, r.cy(), fg);
        resp.clicked && enabled
    }

    pub fn icon_button(&mut self, id: Id, r: RectF, icon: Icon, enabled: bool, active: bool, tip: &str) -> bool {
        let p = self.pal;
        let size = if r.w >= 34.0 { 20.0 } else { 18.0 };
        let resp = self.interact(id, r);
        let h = self.anim(id ^ 1, (resp.hover && enabled) as u8 as f32, 20.0);
        let fg = if !enabled {
            p.dis_fg
        } else if active {
            p.accent_ink
        } else {
            p.text2.mix(p.text, h)
        };
        let bg = if active && enabled { p.accent_soft } else { p.surface3 };
        let a = if active && enabled { 1.0 } else { h };
        if a > 0.0 {
            self.sc.fill(r, 10.0, bg.alpha(a));
        }
        self.sc.icon(icon, r.cx(), r.cy(), size, fg);
        if !tip.is_empty() {
            self.tip(id, r, tip);
        }
        resp.clicked && enabled
    }

    pub fn switch(&mut self, id: Id, r: RectF, on: bool, enabled: bool) {
        let p = self.pal;
        let t = self.anim(id ^ 3, on as u8 as f32, 22.0);
        let off_bg = p.surface3;
        let on_bg = if enabled { p.accent } else { p.accent_dis };
        let tr = RectF::new(r.x, r.cy() - 10.0, 34.0, 20.0);
        self.sc.fill(tr, 10.0, off_bg.mix(on_bg, t));
        if t < 0.98 {
            self.sc.stroke(tr, 10.0, 1.0, (if enabled { p.line_strong } else { p.line }).alpha(1.0 - t));
        }
        let kx = tr.x + 10.0 + 14.0 * t;
        self.sc.circle(kx, tr.cy(), 8.0, if enabled { Color::rgb(0xffffff) } else { p.surface2 });
    }

    /// A row that toggles on click anywhere along it, with its label and a switch at the right.
    pub fn switch_row(&mut self, id: Id, r: RectF, label: &str, on: bool, enabled: bool, font: Font) -> bool {
        let p = self.pal;
        let resp = if enabled { self.interact(id, r) } else { Resp { hover: false, down: false, clicked: false } };
        let h = self.anim(id ^ 5, resp.hover as u8 as f32, 20.0);
        if h > 0.0 {
            self.sc.fill(r.inset_xy(-8.0, 0.0), 8.0, p.surface2.alpha(h));
        }
        let fg = if enabled { p.text } else { p.dis_fg };
        self.label_fit(font, label, r.x, r.cy(), r.w - 44.0, fg);
        self.switch(id, RectF::new(r.right() - 34.0, r.y, 34.0, r.h), on, enabled);
        resp.clicked && enabled
    }

    /// Melyxar's volume rail: thin, filled to the value, the handle always in sight.
    pub fn slider(&mut self, id: Id, r: RectF, v: f32) -> Option<f32> {
        let p = self.pal;
        let hover = self.hover_rect(r);
        if hover && self.edge_down {
            self.active = Some(id);
        }
        let dragging = self.active == Some(id) && self.down;
        let mut out = None;
        if dragging {
            let nv = ((self.mouse.0 - r.x - 3.0) / (r.w - 6.0)).clamp(0.0, 1.0);
            if (nv - v).abs() > 1e-5 {
                out = Some(nv);
            }
        }
        if self.edge_up && self.active == Some(id) {
            self.active = None;
        }
        let v = out.unwrap_or(v);
        let h = self.anim(id ^ 7, (hover || dragging) as u8 as f32, 22.0);
        let rail = 6.0 + 2.0 * h;
        let cy = r.cy();
        let rr = RectF::new(r.x, cy - rail / 2.0, r.w, rail);
        self.sc.fill(rr, rail / 2.0, p.surface3);
        let fw = (v * r.w).max(0.0);
        if fw > 0.5 {
            self.sc.fill(RectF::new(r.x, cy - rail / 2.0, fw.max(rail), rail), rail / 2.0, p.accent);
        }
        let hx = r.x + 3.0 + v * (r.w - 6.0);
        let hh = 16.0 + 3.0 * h;
        let hr = RectF::new(hx - 3.0, cy - hh / 2.0, 6.0, hh);
        self.sc.fill(hr.inset(-1.0), 3.0, Color::rgba(0x000000, 56));
        self.sc.fill(hr, 2.0, Color::rgb(0xffffff));
        out
    }

    /// A sliding-thumb segmented control; returns the index clicked.
    pub fn seg(&mut self, id: Id, r: RectF, items: &[(Option<Icon>, &str)], sel: usize, enabled: bool, small: bool) -> Option<usize> {
        let p = self.pal;
        let rad = if small { 9.0 } else { 10.0 };
        self.sc.fill(r, rad, p.seg_bg);
        self.sc.stroke(r, rad, 1.0, p.line);
        let n = items.len() as f32;
        let iw = (r.w - 4.0) / n;
        let pos = self.anim(id ^ 9, sel as f32, 20.0);
        let thumb = RectF::new(r.x + 2.0 + pos * iw, r.y + 2.0, iw, r.h - 4.0);
        self.sc.shadow(thumb.offset(0.0, 1.0), rad - 2.0, 3.0, p.shadow.alpha(0.18));
        self.sc.fill(thumb, rad - 2.0, p.seg_thumb);
        self.sc.stroke(thumb, rad - 2.0, 1.0, p.line_strong.mix(p.seg_thumb, 0.5));
        let mut clicked = None;
        for (i, (icon, label)) in items.iter().enumerate() {
            let ir = RectF::new(r.x + 2.0 + i as f32 * iw, r.y + 2.0, iw, r.h - 4.0);
            let resp = if enabled { self.interact(id ^ (0x100 + i as u64), ir) } else { Resp { hover: false, down: false, clicked: false } };
            let h = self.anim(id ^ (0x200 + i as u64), resp.hover as u8 as f32, 20.0);
            let selected = i == sel;
            let fg = if !enabled {
                p.dis_fg
            } else if selected {
                p.text
            } else {
                p.text2.mix(p.text, h)
            };
            let font = if small { T12S } else { T125S };
            let tw = self.width(font, label);
            let iconw = if icon.is_some() { if small { 0.0 } else { 20.0 } } else { 0.0 };
            let x0 = ir.cx() - (tw + iconw) / 2.0;
            if let (Some(ic), false) = (icon, small && !label.is_empty()) {
                if label.is_empty() {
                    self.sc.icon(*ic, ir.cx(), ir.cy(), 16.0, fg);
                } else {
                    self.sc.icon(*ic, x0 + 7.0, ir.cy(), 14.0, fg);
                    self.label(font, label, x0 + iconw, ir.cy(), fg);
                }
            } else {
                self.label(font, label, x0, ir.cy(), fg);
            }
            if resp.clicked && enabled {
                clicked = Some(i);
            }
        }
        clicked
    }

    /// The field that opens a menu. Returns true when clicked.
    pub fn select_btn(&mut self, id: Id, r: RectF, prefix: &str, value: &str, open: bool, enabled: bool) -> bool {
        let p = self.pal;
        let resp = if enabled { self.interact(id, r) } else { Resp { hover: false, down: false, clicked: false } };
        let h = self.anim(id ^ 1, resp.hover as u8 as f32, 20.0);
        let o = self.anim(id ^ 2, open as u8 as f32, 22.0);
        let (bg, fg, bd) = if enabled {
            (p.surface, p.text, p.line_strong.mix(p.text2, h * 0.3).mix(p.accent_line, o))
        } else {
            (p.surface2, p.dis_fg, p.line)
        };
        if o > 0.0 {
            self.sc.stroke(r.inset(-1.5), 10.5, 3.0, p.accent_soft.alpha(o));
        }
        self.sc.fill(r, 9.0, bg);
        self.sc.stroke(r, 9.0, 1.0, bd);
        let mut x = r.x + 11.0;
        if !prefix.is_empty() {
            let c = if enabled { p.text3 } else { p.dis_fg };
            x += self.label(T12, prefix, x, r.cy(), c) + 8.0;
        }
        self.label_fit(T125S, value, x, r.cy(), r.right() - x - 28.0, fg);
        let chev = if open { Icon::ChevUp } else { Icon::Chev };
        self.sc.icon(chev, r.right() - 16.0, r.cy(), 14.0, if enabled { p.text3 } else { p.dis_fg });
        resp.clicked && enabled
    }

    // Text fields.

    pub fn field_text(&self, id: Id) -> &str {
        self.fields.get(&id).map(|f| f.text.as_str()).unwrap_or("")
    }

    pub fn set_field(&mut self, id: Id, text: &str) {
        let f = self.fields.entry(id).or_default();
        if f.text != text {
            *f = FieldState::with(text);
        }
    }

    fn caret_at(&mut self, font: Font, text: &str, x: f32) -> usize {
        let mut w = 0.0;
        for (i, ch) in text.chars().enumerate() {
            let cw = self.text.width(font, &ch.to_string(), 0.0);
            if x < w + cw / 2.0 {
                return i;
            }
            w += cw;
        }
        text.chars().count()
    }

    /// A single-line field. Returns true when the text changed this frame.
    pub fn text_field(&mut self, id: Id, r: RectF, placeholder: &str, icon: Option<Icon>, font: Font, mode: FieldMode) -> bool {
        let p = self.pal;
        let (enabled, bare) = (mode != FieldMode::Disabled, mode == FieldMode::Bare);
        let hover = enabled && self.hover_rect(r);
        if hover {
            self.cursor = 2;
        }
        let focused = self.focus == Some(id) && enabled;
        let state = self.fields.entry(id).or_default().clone();
        let pad = if bare { 0.0 } else { 10.0 };
        let inner = RectF::new(r.x + pad + if icon.is_some() { 22.0 } else { 0.0 }, r.y, r.w - pad * 2.0 - if icon.is_some() { 22.0 } else { 0.0 }, r.h);
        if hover && self.edge_down {
            self.focus = Some(id);
            self.focus_since = self.now;
            self.active = Some(id);
            self.drag_field = true;
            let ix = self.mouse.0 - inner.x + state.scroll;
            let pos = self.caret_at(font, &state.text, ix);
            let f = self.fields.get_mut(&id).unwrap();
            f.caret = pos;
            f.anchor = pos;
        } else if self.edge_down && self.focus == Some(id) && !hover {
            self.focus = None;
        }
        if self.active == Some(id) && self.down && self.drag_field {
            let ix = self.mouse.0 - inner.x + state.scroll;
            let pos = self.caret_at(font, &state.text, ix);
            self.fields.get_mut(&id).unwrap().caret = pos;
        }
        if self.edge_up && self.active == Some(id) {
            self.active = None;
            self.drag_field = false;
        }
        let f = self.fields.get(&id).unwrap().clone();
        let h = self.anim(id ^ 1, focused as u8 as f32, 22.0);
        if !bare {
            if h > 0.0 {
                self.sc.stroke(r.inset(-1.5), 10.5, 3.0, p.accent_soft.alpha(h));
            }
            let bg = if enabled { p.surface2.mix(p.surface, h) } else { p.surface2 };
            self.sc.fill(r, 9.0, bg);
            self.sc.stroke(r, 9.0, 1.0, if enabled { p.line_strong.mix(p.accent_line, h) } else { p.line });
        }
        if let Some(i) = icon {
            self.sc.icon(i, r.x + 18.0, r.cy(), 14.0, p.text3);
        }
        // Scroll so the caret stays visible.
        let before: String = f.text.chars().take(f.caret).collect();
        let cw = self.text.width(font, &before, 0.0);
        let mut scroll = f.scroll;
        if cw - scroll > inner.w - 2.0 {
            scroll = cw - inner.w + 2.0;
        }
        if cw - scroll < 0.0 {
            scroll = cw;
        }
        let total = self.text.width(font, &f.text, 0.0);
        if total <= inner.w {
            scroll = 0.0;
        }
        self.fields.get_mut(&id).unwrap().scroll = scroll;
        self.sc.clip(inner.inset_xy(0.0, 1.0));
        if f.text.is_empty() {
            let c = p.text3;
            self.label(font, placeholder, inner.x, r.cy(), c);
        } else {
            if focused && f.caret != f.anchor {
                let (a, b) = (f.caret.min(f.anchor), f.caret.max(f.anchor));
                let pa: String = f.text.chars().take(a).collect();
                let pb: String = f.text.chars().take(b).collect();
                let (xa, xb) = (self.text.width(font, &pa, 0.0), self.text.width(font, &pb, 0.0));
                self.sc.fill(RectF::new(inner.x + xa - scroll, r.cy() - 9.0, xb - xa, 18.0), 3.0, p.accent_soft2);
            }
            let c = if enabled { p.text } else { p.dis_fg };
            self.label(font, &f.text, inner.x - scroll, r.cy(), c);
        }
        if focused && self.window_focused {
            let phase = ((self.now - self.focus_since) / 530.0) as i64;
            if phase % 2 == 0 {
                self.sc.fill(RectF::new(inner.x + cw - scroll, r.cy() - 8.0, 1.0, 16.0), 0.0, p.text);
            }
            self.wake_at(self.focus_since + (phase + 1) as f64 * 530.0);
        }
        self.sc.unclip();
        self.changed.remove(&id)
    }

    /// Keyboard input for the focused field.
    pub fn on_key(&mut self, vk: u32, ctrl: bool, shift: bool, digits_only: &HashSet<Id>) {
        let Some(id) = self.focus else { return };
        let Some(f) = self.fields.get_mut(&id) else { return };
        let len = f.text.chars().count();
        let mut changed = false;
        let byte_at = |s: &str, i: usize| s.char_indices().nth(i).map(|(b, _)| b).unwrap_or(s.len());
        let sel = |f: &FieldState| (f.caret.min(f.anchor), f.caret.max(f.anchor));
        match vk {
            VK_BACK => {
                let (a, b) = sel(f);
                if a != b {
                    f.text.replace_range(byte_at(&f.text, a)..byte_at(&f.text, b), "");
                    f.caret = a;
                    f.anchor = a;
                    changed = true;
                } else if f.caret > 0 {
                    let (s, e) = (byte_at(&f.text, f.caret - 1), byte_at(&f.text, f.caret));
                    f.text.replace_range(s..e, "");
                    f.caret -= 1;
                    f.anchor = f.caret;
                    changed = true;
                }
            }
            VK_DELETE => {
                let (a, b) = sel(f);
                if a != b {
                    f.text.replace_range(byte_at(&f.text, a)..byte_at(&f.text, b), "");
                    f.caret = a;
                    f.anchor = a;
                    changed = true;
                } else if f.caret < len {
                    let (s, e) = (byte_at(&f.text, f.caret), byte_at(&f.text, f.caret + 1));
                    f.text.replace_range(s..e, "");
                    changed = true;
                }
            }
            VK_LEFT => {
                let (a, b) = sel(f);
                f.caret = if !shift && a != b { a } else { f.caret.saturating_sub(1) };
                if !shift {
                    f.anchor = f.caret;
                }
            }
            VK_RIGHT => {
                let (a, b) = sel(f);
                f.caret = if !shift && a != b { b } else { (f.caret + 1).min(len) };
                if !shift {
                    f.anchor = f.caret;
                }
            }
            VK_HOME => {
                f.caret = 0;
                if !shift {
                    f.anchor = 0;
                }
            }
            VK_END => {
                f.caret = len;
                if !shift {
                    f.anchor = len;
                }
            }
            VK_RETURN => {
                self.submitted.insert(id);
            }
            VK_ESCAPE => {
                self.focus = None;
            }
            0x41 if ctrl => {
                f.anchor = 0;
                f.caret = len;
            }
            0x43 | 0x58 if ctrl => {
                let (a, b) = sel(f);
                if a != b {
                    let s: String = f.text.chars().skip(a).take(b - a).collect();
                    platform::clipboard_set(&s);
                    if vk == 0x58 {
                        f.text.replace_range(byte_at(&f.text, a)..byte_at(&f.text, b), "");
                        f.caret = a;
                        f.anchor = a;
                        changed = true;
                    }
                }
            }
            0x56 if ctrl => {
                if let Some(s) = platform::clipboard_get() {
                    let s: String = s.chars().filter(|c| !c.is_control()).collect();
                    let s = if digits_only.contains(&id) { s.chars().filter(|c| c.is_ascii_digit()).collect() } else { s };
                    let (a, b) = sel(f);
                    f.text.replace_range(byte_at(&f.text, a)..byte_at(&f.text, b), &s);
                    f.caret = a + s.chars().count();
                    f.anchor = f.caret;
                    changed = true;
                }
            }
            _ => {}
        }
        self.focus_since = self.now;
        if changed {
            self.changed.insert(id);
        }
    }

    pub fn on_char(&mut self, c: char, digits_only: &HashSet<Id>) {
        let Some(id) = self.focus else { return };
        if digits_only.contains(&id) && !c.is_ascii_digit() {
            return;
        }
        let Some(f) = self.fields.get_mut(&id) else { return };
        let byte_at = |s: &str, i: usize| s.char_indices().nth(i).map(|(b, _)| b).unwrap_or(s.len());
        let (a, b) = (f.caret.min(f.anchor), f.caret.max(f.anchor));
        let (sa, sb) = (byte_at(&f.text, a), byte_at(&f.text, b));
        f.text.replace_range(sa..sb, &c.to_string());
        f.caret = a + 1;
        f.anchor = f.caret;
        self.focus_since = self.now;
        self.changed.insert(id);
    }

    // Overlays that every screen shares.

    /// The same rectangle with its edges on whole screen pixels: between two of them, a floating
    /// box gets a grey fringe that reads as blur.
    pub fn on_pixels(&self, r: RectF) -> RectF {
        let s = self.text.scale;
        let at = |v: f32| (v * s).round() / s;
        let (x, y) = (at(r.x), at(r.y));
        RectF::new(x, y, at(r.right()) - x, at(r.bottom()) - y)
    }

    pub fn draw_tooltip(&mut self) {
        let Some((id, text, r)) = self.tip.clone() else { return };
        if self.now < self.tip_since + 420.0 || self.tip_cur != Some(id) {
            return;
        }
        let p = self.pal;
        // Light text on a dark bubble looks thinner than it is, hence the heavier weight.
        let w = self.width(T12S, &text) + 20.0;
        let h = 26.0;
        let mut x = r.cx() - w / 2.0;
        x = x.clamp(8.0, self.win.w - w - 8.0);
        let mut y = r.bottom() + 8.0;
        if y + h > self.win.h - 6.0 {
            y = r.y - h - 8.0;
        }
        let tr = self.on_pixels(RectF::new(x, y, w, h));
        self.sc.shadow(tr.offset(0.0, 2.0), 8.0, 8.0, p.shadow.alpha(0.35));
        self.sc.fill(tr, 8.0, p.tooltip_bg);
        self.label_center(T12S, &text, tr.cx(), tr.cy(), p.tooltip_fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Palette;

    fn ui() -> Ui {
        Ui::new(Text::new("Segoe UI"), Palette::new(false, Color::rgb(0x2196F3)))
    }

    #[test]
    fn typing_inserts_at_the_caret_and_backspace_removes() {
        let mut u = ui();
        let id = hid("f", 1);
        u.set_field(id, "ab");
        u.focus = Some(id);
        let none = HashSet::new();
        u.on_char('c', &none);
        assert_eq!(u.field_text(id), "abc");
        u.on_key(VK_BACK, false, false, &none);
        u.on_key(VK_BACK, false, false, &none);
        assert_eq!(u.field_text(id), "a");
    }

    #[test]
    fn shift_arrows_select_and_typing_replaces_the_selection() {
        let mut u = ui();
        let id = hid("f", 2);
        u.set_field(id, "hello");
        u.focus = Some(id);
        let none = HashSet::new();
        u.on_key(VK_LEFT, false, true, &none);
        u.on_key(VK_LEFT, false, true, &none);
        u.on_char('X', &none);
        assert_eq!(u.field_text(id), "helX");
    }

    #[test]
    fn digit_fields_refuse_letters() {
        let mut u = ui();
        let id = hid("f", 3);
        u.set_field(id, "");
        u.focus = Some(id);
        let mut digits = HashSet::new();
        digits.insert(id);
        u.on_char('a', &digits);
        u.on_char('7', &digits);
        assert_eq!(u.field_text(id), "7");
    }

    #[test]
    fn multibyte_text_is_edited_by_character() {
        let mut u = ui();
        let id = hid("f", 4);
        u.set_field(id, "é");
        u.focus = Some(id);
        let none = HashSet::new();
        u.on_char('à', &none);
        u.on_key(VK_LEFT, false, false, &none);
        u.on_key(VK_DELETE, false, false, &none);
        assert_eq!(u.field_text(id), "é");
    }
}
