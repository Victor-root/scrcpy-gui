//! The main window: title strip, device list, header, option cards and shortcuts.

use crate::app::{App, MenuTarget, Menu, Modal};
use crate::bridge::{DownloadKind, Pick};
use crate::gfx::icons::Icon;
use crate::gfx::text::Font;
use crate::gfx::{Color, RectF};
use crate::i18n::{Lang, S};
use crate::platform;
use crate::theme::ThemeMode;
use crate::ui::*;
use scrcpy_engine::Device;

pub const SIDE_W: f32 = 272.0;
pub const BAR_H: f32 = 52.0;
pub const F14S: Font = Font::ui(28, 600);
pub const F135S: Font = Font::ui(27, 600);
pub const FPS_STEPS: [u32; 9] = [0, 15, 24, 30, 45, 60, 90, 120, 144];
pub const RES_STEPS: [u32; 7] = [3840, 2560, 1920, 1600, 1280, 1024, 800];

pub struct Col {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub gap: f32,
}

impl Col {
    pub fn new(x: f32, y: f32, w: f32, gap: f32) -> Col {
        Col { x, y, w, gap }
    }
    pub fn take(&mut self, h: f32) -> RectF {
        let r = RectF::new(self.x, self.y, self.w, h);
        self.y += h + self.gap;
        r
    }
}

pub fn res_name(r: u32, lang: Lang) -> String {
    let _ = lang;
    match r {
        3840 => "2160p (4K)".into(),
        2560 => "1440p (2K)".into(),
        1920 => "1080p (Full HD)".into(),
        1600 => "900p".into(),
        1280 => "720p (HD)".into(),
        1024 => "576p".into(),
        800 => "480p".into(),
        _ => format!("{} px", r),
    }
}

pub fn cam_size(r: &str) -> &'static str {
    match r {
        "3840" => "3840x2160",
        "2560" => "2560x1440",
        "1600" => "1600x900",
        "1280" => "1280x720",
        "1024" => "1024x576",
        "800" => "800x480",
        _ => "1920x1080",
    }
}

macro_rules! swrow {
    ($s:ident, $r:expr, $label:expr, $field:ident, $def:expr, $en:expr) => {{
        let on = $s.st.cfg.$field.unwrap_or($def);
        if $s.ui.switch_row(hid(stringify!($field), 0), $r, $label, on, $en, T125) {
            $s.st.cfg.$field = Some(!on);
            $s.cfg_changed();
        }
    }};
}

impl App {
    pub fn build(&mut self, now: f64, dt: f32) {
        let sc = self.r.scale;
        let (w, h) = (self.r.canvas.w as f32 / sc, self.r.canvas.h as f32 / sc);
        let win = RectF::new(0.0, 0.0, w, h);
        self.ui.begin(win, now, dt);
        self.housekeeping(now);
        let overlay = self.st.modal.is_some() || self.st.menu.is_some() || self.st.pop;
        self.ui.block = overlay;

        self.draw_bar(win);
        self.draw_sidebar(win);
        self.draw_main(win);

        self.ui.block = self.st.menu.is_some();
        self.draw_accent_pop(win);
        self.draw_modal(win);
        self.ui.block = false;
        self.draw_menu(win);
        self.draw_toasts(win);
        self.ui.draw_tooltip();
        self.ui.end();
        platform::CURSOR_KIND.store(self.ui.cursor, std::sync::atomic::Ordering::Relaxed);
    }

    // ---------------------------------------------------------------- title strip

    fn draw_bar(&mut self, win: RectF) {
        let p = self.ui.pal;
        let w = win.w;
        self.ui.sc.fill(RectF::new(0.0, 0.0, w, BAR_H), 0.0, p.bar);
        self.ui.sc.fill(RectF::new(0.0, BAR_H - 1.0, w, 1.0), 0.0, p.line);
        crate::logo::scene_logo(&mut self.ui.sc, 16.0, 11.0, 30.0);
        self.ui.label(F14S, "ScrcpyGUI", 56.0, 26.0, p.text);

        // The one action that matters, in the middle.
        let bw = 196.0;
        let br = RectF::new((w - bw) / 2.0, 8.0, bw, 36.0);
        self.draw_primary_action(br);

        // Right group, laid out from the edge.
        let mut right = w - 14.0;
        let gear = RectF::new(right - 34.0, 9.0, 34.0, 34.0);
        if self.ui.icon_button(hid("gear", 0), gear, Icon::Gear, true, false, self.ui.tr(S::Settings)) {
            self.open_modal(Modal::Settings);
        }
        right -= 38.0;
        let ab = RectF::new(right - 34.0, 9.0, 34.0, 34.0);
        let id = hid("accentbtn", 0);
        let resp = self.ui.interact(id, ab);
        let hv = self.ui.anim(id ^ 1, resp.hover as u8 as f32, 20.0);
        if hv > 0.0 {
            self.ui.sc.fill(ab, 10.0, p.surface3.alpha(hv));
        }
        self.ui.sc.circle(ab.cx(), ab.cy(), 11.5, p.line_strong);
        self.ui.sc.circle(ab.cx(), ab.cy(), 10.5, p.surface);
        self.ui.sc.circle(ab.cx(), ab.cy(), 9.0, p.accent);
        self.ui.tip(id, ab, self.ui.tr(S::Accent));
        if resp.clicked {
            self.st.pop = !self.st.pop;
            self.st.menu = None;
        }
        right -= 38.0;
        let seg = RectF::new(right - 118.0, 12.0, 118.0, 28.0);
        let sel = match self.st.mode {
            ThemeMode::Light => 0,
            ThemeMode::Dark => 1,
            ThemeMode::Auto => 2,
        };
        let items = [(Some(Icon::Sun), ""), (Some(Icon::Moon), ""), (Some(Icon::Auto), "")];
        if let Some(i) = self.ui.seg(hid("themeseg", 0), seg, &items, sel, true, true) {
            self.st.mode = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::Auto][i];
            self.save_prefs();
            self.rebuild_palette();
        }
        for (i, tip) in [S::ThemeLight, S::ThemeDark, S::ThemeAuto].iter().enumerate() {
            let ir = RectF::new(seg.x + 2.0 + i as f32 * (seg.w - 4.0) / 3.0, seg.y, (seg.w - 4.0) / 3.0, seg.h);
            self.ui.tip(hid("themetip", i as u64), ir, self.ui.tr(*tip));
        }
        right -= 126.0;
        right -= 4.0;
        self.ui.sc.fill(RectF::new(right + 2.0, 16.0, 1.0, 20.0), 0.0, p.line_strong);
        right -= 12.0;
        self.draw_update_chip(right);
    }

    fn draw_update_chip(&mut self, right: f32) {
        let p = self.ui.pal;
        let cy = 26.0;
        let sc = &self.st.scrcpy;
        let (text, warn, icon, click): (String, bool, Option<Icon>, bool) = if sc.downloading {
            (format!("{} {}%", self.ui.tr(S::Downloading), sc.pct), true, None, false)
        } else if sc.checked && !sc.found {
            (self.ui.tr(S::Missing).to_string(), true, None, true)
        } else if let Some(v) = &sc.latest {
            (self.ui.tr(S::UpdateTo).replace("{v}", v), true, Some(Icon::Zap), true)
        } else {
            (format!("scrcpy {}", sc.version), false, None, false)
        };
        let tw = self.ui.width(T12S, &text);
        let w = tw + 24.0 + if icon.is_some() || !warn { 15.0 } else { 0.0 };
        let r = RectF::new(right - w, cy - 13.0, w, 26.0);
        let id = hid("chip", 0);
        let resp = if click { self.ui.interact(id, r) } else { Resp { hover: false, down: false, clicked: false } };
        let hv = self.ui.anim(id ^ 1, resp.hover as u8 as f32, 20.0);
        let (bg, bd, fg) = if warn {
            (p.surface.mix(p.warn, 0.11), p.surface.mix(p.warn, 0.32), p.warn)
        } else {
            (p.surface, p.line.mix(p.line_strong, hv), p.text2)
        };
        self.ui.sc.fill(r, 13.0, bg);
        self.ui.sc.stroke(r, 13.0, 1.0, bd);
        let mut x = r.x + 12.0;
        if let Some(i) = icon {
            self.ui.sc.icon(i, x + 7.0, cy, 14.0, fg);
            x += 15.0;
        } else if !warn {
            self.ui.sc.circle(x + 3.5, cy, 3.5, p.good);
            x += 15.0;
        }
        self.ui.label(T12S, &text, x, cy, fg);
        if resp.clicked {
            self.download(DownloadKind::Scrcpy);
        }
    }

    fn draw_primary_action(&mut self, r: RectF) {
        let p = self.ui.pal;
        let sc = &self.st.scrcpy;
        if sc.downloading {
            self.ui.sc.fill(RectF::new(r.x, r.cy() + 4.0, r.w, 6.0), 3.0, p.surface3);
            let fw = r.w * (sc.pct as f32 / 100.0).clamp(0.0, 1.0);
            if fw > 1.0 {
                self.ui.sc.fill(RectF::new(r.x, r.cy() + 4.0, fw.max(6.0), 6.0), 3.0, p.accent);
            }
            let t = format!("{} scrcpy", self.ui.tr(S::Downloading));
            self.ui.label(T115, &t, r.x, r.cy() - 8.0, p.text2);
            let pc = format!("{}%", sc.pct);
            self.ui.label_right(T12S, &pc, r.right(), r.cy() - 8.0, p.text);
            return;
        }
        if sc.checked && !sc.found {
            let l = format!("{} scrcpy", self.ui.tr(S::Download));
            if self.ui.button(hid("dl_scrcpy_big", 0), r, &l, Some(Icon::Download), Kind::Primary, true) {
                self.download(DownloadKind::Scrcpy);
            }
            return;
        }
        let dev = self.st.devices.active.clone();
        let running = dev.as_ref().and_then(|d| self.st.running.get(d)).cloned();
        if let Some(mode) = running {
            let label = match mode.as_str() {
                "camera" => S::StopCamera,
                "desktop" => S::StopDesktop,
                _ => S::StopMirror,
            };
            if self.ui.button(hid("stop", 0), r, self.ui.tr(label), Some(Icon::Stop), Kind::Danger, true) {
                self.stop_session();
            }
        } else {
            let label = match self.st.cfg.session_mode.as_str() {
                "camera" => S::StartCamera,
                "desktop" => S::StartDesktop,
                _ => S::StartMirror,
            };
            let enabled = dev.is_some() && self.st.scrcpy.found;
            if self.ui.button(hid("start", 0), r, self.ui.tr(label), Some(Icon::Play), Kind::Primary, enabled) {
                self.start_session();
            }
        }
    }

    // ---------------------------------------------------------------- sidebar

    fn draw_sidebar(&mut self, win: RectF) {
        let p = self.ui.pal;
        let h = win.h;
        self.ui.sc.fill(RectF::new(0.0, BAR_H, SIDE_W, h - BAR_H), 0.0, p.sidebar);
        self.ui.sc.fill(RectF::new(SIDE_W - 1.0, BAR_H, 1.0, h - BAR_H), 0.0, p.line);
        let x = 12.0;
        let w = SIDE_W - 24.0;
        let mut y = BAR_H + 14.0;

        let n = self.st.devices.devices.len();
        let title = if n > 0 { format!("{} \u{b7} {}", self.ui.tr(S::Devices), n) } else { self.ui.tr(S::Devices).to_string() };
        self.ui.caption(&title, x + 6.0, y + 16.0);
        let rb = RectF::new(x + w - 32.0, y, 32.0, 32.0);
        let id = hid("refresh", 0);
        let resp = self.ui.interact(id, rb);
        let hv = self.ui.anim(id ^ 1, resp.hover as u8 as f32, 20.0);
        if hv > 0.0 {
            self.ui.sc.fill(rb, 9.0, p.surface3.alpha(hv));
        }
        let rot = if self.st.syncing { (((self.ui.now / 40.0) as u32) % 24) as u8 } else { 0 };
        if self.st.syncing {
            self.ui.animating = true;
        }
        self.ui.sc.icon_rot(Icon::Refresh, rb.cx(), rb.cy(), 18.0, p.text2.mix(p.text, hv), rot);
        self.ui.tip(id, rb, self.ui.tr(S::Refresh));
        if resp.clicked {
            let e = self.engine.clone();
            self.rt.spawn(async move {
                let _ = e.refresh_devices().await;
            });
        }
        y += 40.0;

        let devices = self.st.devices.devices.clone();
        if devices.is_empty() {
            let lines = self.ui.text.wrap(T12, self.ui.tr(S::NoDevicesHint), w - 40.0);
            let bh = 22.0 + 44.0 + 14.0 + 20.0 + lines.len() as f32 * 16.0 + 18.0;
            let r = RectF::new(x, y, w, bh);
            self.ui.sc.stroke(r, 14.0, 1.0, p.line_strong);
            let t = RectF::new(r.cx() - 22.0, r.y + 22.0, 44.0, 44.0);
            self.ui.sc.fill(t, 13.0, p.surface3);
            self.ui.sc.icon(Icon::Phone, t.cx(), t.cy(), 20.0, p.text2);
            self.ui.label_center(T13S, self.ui.tr(S::NoDevices), r.cx(), r.y + 82.0, p.text);
            for (i, l) in lines.iter().enumerate() {
                self.ui.label_center(T12, l, r.cx(), r.y + 102.0 + i as f32 * 16.0, p.text3);
            }
            y += bh + 4.0;
        } else {
            for d in &devices {
                let r = RectF::new(x, y, w, 54.0);
                self.draw_device_item(r, d);
                y += 58.0;
            }
        }

        let disc = self.st.devices.discovered.clone();
        if !disc.is_empty() {
            y += 10.0;
            let t = self.ui.tr(S::OnNetwork);
            self.ui.caption(t, x + 6.0, y + 8.0);
            y += 24.0;
            for (i, s) in disc.iter().enumerate() {
                let pairing = s.service.contains("pairing");
                let r = RectF::new(x, y, w, 50.0);
                self.ui.sc.stroke(r, 11.0, 1.0, p.line_strong);
                self.ui.sc.icon(if pairing { Icon::Link } else { Icon::Wifi }, r.x + 22.0, r.cy(), 20.0, p.text3);
                let bw = 82.0;
                let tx = r.x + 40.0;
                let mw = r.w - 40.0 - bw - 16.0;
                self.ui.label_fit(Font::mono(24), &s.address, tx, r.cy() - 8.0, mw, p.text);
                let sub = self.ui.tr(if pairing { S::WaitPair } else { S::ReadyConnect });
                self.ui.label_fit(T11, sub, tx, r.cy() + 9.0, mw, p.text3);
                let br = RectF::new(r.right() - bw - 8.0, r.cy() - 13.0, bw, 26.0);
                let kind = if pairing { Kind::Default } else { Kind::Primary };
                let lab = self.ui.tr(if pairing { S::Pair } else { S::Connect });
                if self.ui.button(hid("disc", i as u64), br, lab, None, kind, true) {
                    self.wifi_from_discovered(&s.address, pairing);
                }
                y += 56.0;
            }
        }
        y += 10.0 - if disc.is_empty() { 0.0 } else { 6.0 };

        let wr = RectF::new(x, y, w, 40.0);
        if self.ui.button(hid("addwifi", 0), wr, self.ui.tr(S::AddWifi), Some(Icon::Wifi), Kind::Primary, true) {
            self.wifi_from_discovered("", false);
        }
        y += 50.0;

        // Tools status.
        let tr = RectF::new(x, y, w, 82.0);
        self.ui.sc.fill(tr, 13.0, p.surface);
        self.ui.sc.stroke(tr, 13.0, 1.0, p.line);
        self.draw_tool_row(RectF::new(tr.x + 10.0, tr.y + 10.0, tr.w - 20.0, 30.0), true);
        self.draw_tool_row(RectF::new(tr.x + 10.0, tr.y + 42.0, tr.w - 20.0, 30.0), false);
        y += 82.0 + 12.0;

        let dh = (h - 12.0 - y).max(150.0);
        self.draw_console(RectF::new(x, y, w, dh), false);
    }

    fn draw_tool_row(&mut self, r: RectF, scrcpy: bool) {
        let p = self.ui.pal;
        self.ui.sc.icon(if scrcpy { Icon::Cast } else { Icon::Globe }, r.x + 8.0, r.cy(), 16.0, p.text3);
        self.ui.label(T125S, if scrcpy { "scrcpy" } else { "Gnirehtet" }, r.x + 26.0, r.cy(), p.text);
        let (found, checked, down, pct, version) = if scrcpy {
            let t = &self.st.scrcpy;
            (t.found, t.checked, t.downloading, t.pct, t.version.clone())
        } else {
            let t = &self.st.gn;
            (t.found, t.checked, t.downloading, t.pct, String::new())
        };
        if down {
            let s = format!("{} {}%", self.ui.tr(S::Downloading), pct);
            self.ui.label_right(T115, &s, r.right(), r.cy(), p.warn);
        } else if checked && !found {
            let bw = self.ui.width(T12S, self.ui.tr(S::Download)) + 44.0;
            let br = RectF::new(r.right() - bw, r.cy() - 13.0, bw, 26.0);
            let kind = if scrcpy { Kind::Primary } else { Kind::Default };
            if self.ui.button(hid("dl_tool", scrcpy as u64), br, self.ui.tr(S::Download), Some(Icon::Download), kind, true) {
                self.download(if scrcpy { DownloadKind::Scrcpy } else { DownloadKind::Gnirehtet });
            }
        } else if checked {
            let s = if scrcpy { version } else { self.ui.tr(S::Installed).to_string() };
            let w = self.ui.label_right(T115, &s, r.right(), r.cy(), p.text3);
            self.ui.sc.circle(r.right() - w - 10.0, r.cy(), 3.0, p.good);
        }
    }

    fn wifi_from_discovered(&mut self, addr: &str, pairing: bool) {
        self.st.wifi_tab = if pairing { 1 } else { 0 };
        self.open_modal(Modal::Wifi);
        if !addr.is_empty() {
            let id = if pairing { hid("pairaddr", 0) } else { hid("wifiaddr", 0) };
            self.ui.set_field(id, addr);
        }
    }

    fn draw_device_item(&mut self, r: RectF, d: &Device) {
        let p = self.ui.pal;
        let sel = self.st.devices.active.as_deref() == Some(d.serial.as_str());
        let running = self.st.running.contains_key(&d.serial);
        let shared = self.st.sharing.contains(&d.serial);
        let id = hid("dev", crate::ui::hid(&d.serial, 0));
        let resp = self.ui.interact(id, r);
        let hv = self.ui.anim(id ^ 1, resp.hover as u8 as f32, 20.0);
        let st = self.ui.anim(id ^ 2, sel as u8 as f32, 20.0);
        if st > 0.01 {
            self.ui.sc.stroke(r.inset(-1.5), 13.5, 3.0, p.accent_soft.alpha(st));
            self.ui.sc.fill(r, 12.0, p.surface);
            self.ui.sc.stroke(r, 12.0, 1.0, p.accent_line.alpha(st));
        } else if hv > 0.0 {
            self.ui.sc.fill(r, 12.0, p.surface3.alpha(hv));
        }
        let tile = RectF::new(r.x + 10.0, r.y + 9.0, 36.0, 36.0);
        self.ui.sc.fill(tile, 10.0, p.surface3.mix(p.accent_soft2, st));
        let label = d.friendly_name.clone().or_else(|| d.model.clone()).unwrap_or_else(|| d.serial.clone());
        let is_tv = label.to_lowercase().contains("tv") || label.to_lowercase().contains("shield");
        self.ui.sc.icon(if is_tv { Icon::Tv } else { Icon::Phone }, tile.cx(), tile.cy(), 18.0, p.text2.mix(p.accent_ink, st));
        if running {
            self.ui.sc.circle(tile.right() - 3.0, tile.y + 3.0, 6.0, p.sidebar.mix(p.surface, st));
            self.ui.sc.circle(tile.right() - 3.0, tile.y + 3.0, 4.5, p.good);
        }
        // Status badges at the right.
        let mut right = r.right() - 10.0;
        if running {
            let t = self.ui.tr(S::Live).to_uppercase();
            let w = self.ui.width(T10S, &t) + 16.0;
            let br = RectF::new(right - w, r.cy() - 10.0, w, 20.0);
            self.ui.sc.fill(br, 10.0, p.surface.mix(p.good, 0.14));
            self.ui.label_center(T10S, &t, br.cx(), br.cy(), p.good);
            right -= w + 6.0;
        }
        if shared {
            let br = RectF::new(right - 22.0, r.cy() - 11.0, 22.0, 22.0);
            self.ui.sc.fill(br, 7.0, p.surface.mix(p.accent, 0.13));
            self.ui.sc.icon(Icon::Globe, br.cx(), br.cy(), 13.0, p.accent_ink);
            right -= 28.0;
        }
        let tx = tile.right() + 11.0;
        let max = right - tx - 4.0;
        self.ui.label_fit(T13S, &label, tx, r.y + 19.0, max, p.text);
        let wifi = d.serial.contains(':') || d.serial.contains('.');
        self.ui.sc.icon(if wifi { Icon::Wifi } else { Icon::Usb }, tx + 6.0, r.y + 36.0, 12.0, p.text3);
        self.ui.label_fit(M11, &d.serial, tx + 17.0, r.y + 36.0, max - 17.0, p.text3);
        if resp.clicked && !sel {
            self.select_device(d.serial.clone());
        }
    }

    // ---------------------------------------------------------------- main area

    fn draw_main(&mut self, win: RectF) {
        let gx = SIDE_W + 16.0;
        let gw = win.w - SIDE_W - 32.0;
        let top = BAR_H + 14.0;
        self.draw_head(RectF::new(gx, top, gw, 46.0));

        let col = (gw - 11.0 * 12.0) / 12.0;
        let span = |start: usize, n: usize, y: f32, h: f32| RectF::new(gx + start as f32 * (col + 12.0), y, n as f32 * col + (n as f32 - 1.0) * 12.0, h);
        // Taller windows give the cards more room.
        let extra = (win.h - 800.0).max(0.0);
        let (ha, hb) = (266.0 + extra * 0.36, 210.0 + extra * 0.30);
        let ya = top + 46.0 + 12.0;
        self.draw_video(span(0, 4, ya, ha));
        self.draw_audio(span(4, 5, ya, ha));
        self.draw_window(span(9, 3, ya, ha));
        let yb = ya + ha + 12.0;
        self.draw_control(span(0, 4, yb, hb));
        self.draw_mode(span(4, 5, yb, hb));
        self.draw_net(span(9, 3, yb, hb));
        let yk = yb + hb + 12.0;
        let kh = (win.h - 16.0 - yk).max(150.0);
        self.draw_keys(RectF::new(gx, yk, gw, kh));
    }

    fn draw_head(&mut self, r: RectF) {
        let p = self.ui.pal;
        let dev = self.st.devices.active.clone().and_then(|a| self.st.devices.devices.iter().find(|d| d.serial == a).cloned());
        let running = dev.as_ref().and_then(|d| self.st.running.get(&d.serial)).cloned();
        let tile = RectF::new(r.x, r.y, 46.0, 46.0);
        if dev.is_some() {
            self.ui.sc.fill(tile, 14.0, p.surface.mix(p.accent, 0.22));
            self.ui.sc.stroke(tile, 14.0, 1.0, p.accent_line);
        } else {
            self.ui.sc.fill(tile, 14.0, p.surface3);
            self.ui.sc.stroke(tile, 14.0, 1.0, p.line);
        }
        let icon = match running.as_deref() {
            Some("camera") => Icon::Camera,
            Some("desktop") => Icon::Desktop,
            Some(_) => Icon::Cast,
            None => Icon::Phone,
        };
        self.ui.sc.icon(icon, tile.cx(), tile.cy(), 23.0, if dev.is_some() { p.accent_ink } else { p.text3 });

        // Controls on the right first, so the identity knows how much room it has.
        let seg_w = 270.0;
        let seg = RectF::new(r.right() - seg_w, r.y + 7.0, seg_w, 32.0);
        let modes = ["mirror", "camera", "desktop"];
        let cur = modes.iter().position(|m| *m == self.st.cfg.session_mode).unwrap_or(0);
        let items = [(Some(Icon::Cast), self.ui.tr(S::Mirror)), (Some(Icon::Camera), self.ui.tr(S::Camera)), (Some(Icon::Desktop), self.ui.tr(S::Desktop))];
        if let Some(i) = self.ui.seg(hid("modeseg", 0), seg, &items, cur, running.is_none(), false) {
            self.st.cfg.session_mode = modes[i].to_string();
            self.cfg_changed();
            if i == 1 && self.st.cameras.is_empty() {
                self.load_cameras();
            }
        }
        let qa_w = 5.0 * 34.0 + 4.0 * 2.0 + 7.0 + 6.0 + 2.0;
        let qa = RectF::new(seg.x - 14.0 - qa_w, r.y + 3.0, qa_w, 40.0);
        self.ui.sc.fill(qa, 12.0, p.surface);
        self.ui.sc.stroke(qa, 12.0, 1.0, p.card_bd);
        let mut x = qa.x + 4.0;
        let bw = 34.0;
        let mirror_running = running.as_deref() == Some("mirror");
        let borderless = self.st.cfg.borderless.unwrap_or(false);
        let acts: [(Icon, S, bool, u8); 5] = [
            (Icon::Shot, S::QaShot, mirror_running, 0),
            (Icon::Target, S::QaCenter, running.is_some(), 1),
            (Icon::Move, S::QaDrag, running.is_some() && borderless, 2),
            (Icon::Upload, S::QaPush, dev.is_some(), 3),
            (Icon::Package, S::QaInstall, dev.is_some(), 4),
        ];
        for (i, (ic, tip, en, act)) in acts.iter().enumerate() {
            if i == 3 {
                self.ui.sc.fill(RectF::new(x + 3.0, qa.y + 10.0, 1.0, 20.0), 0.0, p.line_strong);
                x += 7.0;
            }
            let br = RectF::new(x, qa.y + 3.0, bw, 34.0);
            if self.ui.icon_button(hid("qa", *act as u64), br, *ic, *en, false, self.ui.tr(*tip)) {
                self.quick_action(*act);
            }
            x += bw + 2.0;
        }

        // Identity.
        let tx = r.x + 59.0;
        let max = qa.x - tx - 16.0;
        match &dev {
            Some(d) => {
                let label = d.friendly_name.clone().or_else(|| d.model.clone()).unwrap_or_else(|| d.serial.clone());
                self.ui.label_fit(T18S, &label, tx, r.y + 12.0, max, p.text);
                let cy = r.y + 35.0;
                let mut mx = tx;
                let sw = self.ui.width(M115, &d.serial);
                if sw < max {
                    self.ui.label(M115, &d.serial, mx, cy, p.text3);
                }
                mx += sw + 8.0;
                let wifi = d.serial.contains(':') || d.serial.contains('.');
                let lbl = self.ui.tr(if wifi { S::Wifi } else { S::Usb });
                mx += self.ui.pill(lbl, Lead::Icon(if wifi { Icon::Wifi } else { Icon::Usb }), (mx, cy), p.text2, p.surface3) + 8.0;
                match &running {
                    Some(m) => {
                        let s = self.ui.tr(match m.as_str() {
                            "camera" => S::CameraLive,
                            "desktop" => S::DesktopLive,
                            _ => S::Mirroring,
                        });
                        mx += self.ui.pill(s, Lead::Dot, (mx, cy), p.good, p.surface.mix(p.good, 0.14)) + 8.0;
                    }
                    None => mx += self.ui.pill(self.ui.tr(S::Ready), Lead::None, (mx, cy), p.text2, p.surface3) + 8.0,
                }
                if self.st.sharing.contains(&d.serial) {
                    let id = hid("sharepill", 0);
                    let w = self.ui.pill("", Lead::Icon(Icon::Globe), (mx, cy), p.text2, p.surface3);
                    self.ui.tip(id, RectF::new(mx, cy - 10.0, w, 20.0), self.ui.tr(S::Shared));
                    mx += w + 8.0;
                }
                if running.is_some() && self.st.dirty_restart {
                    let id = hid("restartpill", 0);
                    let w = self.ui.pill(self.ui.tr(S::Restart), Lead::Icon(Icon::Alert), (mx, cy), p.warn, p.surface.mix(p.warn, 0.14));
                    self.ui.tip(id, RectF::new(mx, cy - 10.0, w, 20.0), self.ui.tr(S::ChangesPending));
                }
            }
            None => {
                self.ui.label(T18S, self.ui.tr(S::NoSelected), tx, r.y + 12.0, p.text);
                self.ui.label(T12, self.ui.tr(S::NoSelectedHint), tx, r.y + 35.0, p.text3);
            }
        }
    }

    fn quick_action(&mut self, act: u8) {
        match act {
            0 => {
                self.engine.screenshot_active();
                self.toast(Icon::Shot, self.ui.tr(S::TShot));
            }
            1 => self.engine.recenter_active(),
            2 => self.toast(Icon::Move, self.ui.tr(S::TDrag)),
            #[cfg(windows)]
            3 | 4 => {}
            _ => {}
        }
        if act == 2 {
            #[cfg(windows)]
            scrcpy_engine::grab::toggle();
        }
        if act == 3 {
            self.pick_file(Pick::PushFile);
        }
        if act == 4 {
            self.pick_file(Pick::InstallApk);
        }
    }

    // ---------------------------------------------------------------- cards

    fn draw_video(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        self.ui.card_header(r, Icon::Video, self.ui.tr(S::Video));
        let mut c = Col::new(r.x + 15.0, r.y + 42.0, r.w - 30.0, 10.0);

        let row = c.take(32.0);
        self.ui.label(T13, self.ui.tr(S::Codec), row.x, row.cy(), p.text);
        let codecs = ["h264", "h265", "av1"];
        let cur = codecs.iter().position(|x| Some(*x) == self.st.cfg.codec.as_deref()).unwrap_or(0);
        let sr = RectF::new(row.right() - 192.0, row.y, 192.0, 32.0);
        if let Some(i) = self.ui.seg(hid("codecseg", 0), sr, &[(None, "H.264"), (None, "H.265"), (None, "AV1")], cur, true, false) {
            self.st.cfg.codec = Some(codecs[i].to_string());
            self.cfg_changed();
        }

        // Bitrate.
        let f = c.take(44.0);
        let br = self.st.cfg.bitrate.unwrap_or(8);
        self.ui.label(T12, self.ui.tr(S::Bitrate), f.x, f.y + 8.0, p.text2);
        self.ui.label_right(T125S, &format!("{} Mbps", br), f.right(), f.y + 8.0, p.text);
        if let Some(v) = self.ui.slider(hid("bitrate", 0), RectF::new(f.x, f.y + 22.0, f.w, 22.0), (br as f32 - 1.0) / 79.0) {
            let nb = (1.0 + v * 79.0).round() as u32;
            if nb != br {
                self.st.cfg.bitrate = Some(nb);
                self.cfg_changed();
            }
        }

        // Frame rate.
        let f = c.take(44.0);
        let fps = self.st.cfg.fps.unwrap_or(0);
        let idx = FPS_STEPS.iter().position(|x| *x == fps).unwrap_or(0);
        self.ui.label(T12, self.ui.tr(S::Fps), f.x, f.y + 8.0, p.text2);
        let val = if fps == 0 { self.ui.tr(S::Auto).to_string() } else { format!("{} fps", fps) };
        self.ui.label_right(T125S, &val, f.right(), f.y + 8.0, p.text);
        if let Some(v) = self.ui.slider(hid("fps", 0), RectF::new(f.x, f.y + 22.0, f.w, 22.0), idx as f32 / 8.0) {
            let ni = (v * 8.0).round() as usize;
            if ni != idx {
                self.st.cfg.fps = if FPS_STEPS[ni] == 0 { None } else { Some(FPS_STEPS[ni]) };
                self.cfg_changed();
            }
        }

        let row = c.take(32.0);
        self.ui.label(T13, self.ui.tr(S::Renderer), row.x, row.cy(), p.text);
        let val = self.menu_label(MenuTarget::Renderer);
        self.select("renderer", RectF::new(row.right() - 150.0, row.y, 150.0, 32.0), "", &val, MenuTarget::Renderer, true);

        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::Vsync), vsync, true, true);
    }

    fn draw_audio(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        self.ui.card_header(r, Icon::Volume, self.ui.tr(S::Audio));
        let mut c = Col::new(r.x + 15.0, r.y + 42.0, r.w - 30.0, 10.0);
        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::FwdAudio), audio_enabled, true, true);
        let audio_on = self.st.cfg.audio_enabled.unwrap_or(true);
        let row = c.take(32.0);
        let fg = if audio_on { p.text } else { p.dis_fg };
        self.ui.label(T13, self.ui.tr(S::AudioCodec), row.x, row.cy(), fg);
        let val = self.menu_label(MenuTarget::AudioCodec);
        self.select("audiocodec", RectF::new(row.right() - 132.0, row.y, 132.0, 32.0), "", &val, MenuTarget::AudioCodec, audio_on);
        let hr = c.take(1.0);
        self.ui.sc.fill(RectF::new(r.x, hr.y, r.w, 1.0), 0.0, p.line);
        let row = c.take(14.0);
        self.ui.sc.icon(Icon::Record, row.x + 6.0, row.cy(), 12.0, p.text3);
        let t = self.ui.tr(S::Recording).to_uppercase();
        self.ui.label_sp(T11S, &t, row.x + 20.0, row.cy(), p.text3, 0.77);
        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::Record), record, false, true);
        let rec = self.st.cfg.record.unwrap_or(false);
        let row = c.take(32.0);
        let id = hid("recpath", 0);
        self.field_default(id, self.st.cfg.record_path.clone().unwrap_or_default().as_str());
        let bw = 80.0;
        let fr = RectF::new(row.x, row.y, row.w, 32.0);
        if self.ui.text_field(id, fr, "Videos", Some(Icon::Folder), M12, FieldMode::enabled(rec)) {
            let t = self.ui.field_text(id).to_string();
            self.st.cfg.record_path = if t.is_empty() { None } else { Some(t) };
            self.cfg_changed();
        }
        let br = RectF::new(fr.right() - bw - 4.0, fr.y + 3.0, bw, 26.0);
        if self.ui.button(hid("browse_rec", 0), br, self.ui.tr(S::Browse), None, Kind::Default, rec) {
            self.pick_folder(Pick::RecordFolder);
        }
        let _ = row;
    }

    fn draw_window(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        self.ui.card_header(r, Icon::Window, self.ui.tr(S::Window));
        let mut c = Col::new(r.x + 15.0, r.y + 42.0, r.w - 30.0, 10.0);
        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::OnTop), always_on_top, false, true);
        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::Fullscreen), fullscreen, false, true);
        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::Borderless), borderless, false, true);
        let row = c.take(30.0);
        swrow!(self, row, self.ui.tr(S::RememberPos), remember_window_position, true, true);
        let row = c.take(32.0);
        self.ui.label(T13, self.ui.tr(S::Background), row.x, row.cy(), p.text);
        let hexcur = self.st.cfg.background_color.clone().unwrap_or_else(|| "#000000".into());
        let col = parse_hex(&hexcur).unwrap_or(Color::rgb(0));
        let sw = RectF::new(row.right() - 80.0 - 8.0 - 26.0, row.cy() - 13.0, 26.0, 26.0);
        self.ui.sc.fill(sw, 8.0, col);
        self.ui.sc.stroke(sw, 8.0, 1.0, p.line_strong);
        let id = hid("bgcolor", 0);
        self.field_default(id, &hexcur);
        let fr = RectF::new(row.right() - 80.0, row.cy() - 14.0, 80.0, 28.0);
        if self.ui.text_field(id, fr, "#000000", None, M115, FieldMode::Normal) {
            let t = self.ui.field_text(id).to_string();
            if parse_hex(&t).is_some() && t.len() == 7 {
                self.st.cfg.background_color = Some(t);
                self.cfg_changed();
            }
        }
    }

    fn draw_control(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        self.ui.card_header(r, Icon::Sliders, self.ui.tr(S::Control));
        let cam = self.st.cfg.session_mode == "camera";
        if cam {
            self.ui.label_right(T115, self.ui.tr(S::NotForCamera), r.right() - 15.0, r.y + 21.0, p.text3);
        }
        let colw = (r.w - 30.0 - 18.0) / 2.0;
        let (x1, x2) = (r.x + 15.0, r.x + 15.0 + colw + 18.0);
        let ys: Vec<f32> = (0..4).map(|i| r.y + 42.0 + i as f32 * 38.0).collect();
        let hid_any = self.st.cfg.hid_keyboard.unwrap_or(false) || self.st.cfg.hid_mouse.unwrap_or(false);
        let mirror = self.st.cfg.session_mode == "mirror";
        let hid_mouse = self.st.cfg.hid_mouse.unwrap_or(false);
        let row = |x: f32, i: usize| RectF::new(x, ys[i], colw, 30.0);
        swrow!(self, row(x1, 0), self.ui.tr(S::StayAwake), stay_awake, false, !cam);
        swrow!(self, row(x1, 1), self.ui.tr(S::TurnOff), turn_off, false, !cam);
        swrow!(self, row(x1, 2), self.ui.tr(S::KeepActive), keep_active, false, !cam);
        swrow!(self, row(x1, 3), self.ui.tr(S::Clip), clipboard_autosync, true, !cam);
        swrow!(self, row(x2, 0), self.ui.tr(S::HidKb), hid_keyboard, false, !cam);
        swrow!(self, row(x2, 1), self.ui.tr(S::HidMouse), hid_mouse, false, !cam);
        swrow!(self, row(x2, 2), self.ui.tr(S::NoHover), disable_mouse_hover, false, !cam && !hid_mouse);
        swrow!(self, row(x2, 3), self.ui.tr(S::Otg), otg_pure, false, !cam && hid_any && mirror);
    }

    fn draw_mode(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        let mode = self.st.cfg.session_mode.clone();
        let inner_x = r.x + 15.0;
        let inner_w = r.w - 30.0;
        match mode.as_str() {
            "camera" => {
                self.ui.card_header(r, Icon::Camera, self.ui.tr(S::Cam));
                let mut c = Col::new(inner_x, r.y + 42.0, inner_w, 8.0);
                let half = (inner_w - 12.0) / 2.0;
                let row = c.take(32.0);
                let facings = ["back", "front", "external"];
                let cur = facings.iter().position(|x| Some(*x) == self.st.cfg.camera_facing.as_deref()).unwrap_or(0);
                let items = [(None, self.ui.tr(S::Back)), (None, self.ui.tr(S::Front)), (None, self.ui.tr(S::External))];
                let auto_cam = self.st.cfg.camera_id.as_deref().unwrap_or("").is_empty();
                if let Some(i) = self.ui.seg(hid("facing", 0), RectF::new(row.x, row.y, half, 32.0), &items, cur, auto_cam, false) {
                    self.st.cfg.camera_facing = Some(facings[i].to_string());
                    self.cfg_changed();
                }
                let val = self.menu_label(MenuTarget::CameraId);
                self.select("cameraid", RectF::new(row.x + half + 12.0, row.y, half, 32.0), self.ui.tr(S::CameraSel), &val, MenuTarget::CameraId, true);
                let row = c.take(32.0);
                let val = self.menu_label(MenuTarget::ResCam);
                self.select("rescam", RectF::new(row.x, row.y, half, 32.0), self.ui.tr(S::Size), &val, MenuTarget::ResCam, true);
                let val = self.menu_label(MenuTarget::CameraAr);
                self.select("cameraar", RectF::new(row.x + half + 12.0, row.y, half, 32.0), self.ui.tr(S::Aspect), &val, MenuTarget::CameraAr, true);
                let row = c.take(30.0);
                let z = self.st.cfg.camera_zoom.unwrap_or(1.0);
                self.ui.label(T13, self.ui.tr(S::Zoom), row.x, row.cy(), p.text);
                self.ui.label_right(T125S, &format!("{:.1}x", z), row.right(), row.cy(), p.text);
                let sr = RectF::new(row.x + 52.0, row.y + 4.0, row.w - 52.0 - 46.0, 22.0);
                if let Some(v) = self.ui.slider(hid("zoom", 0), sr, (z - 1.0) / 7.0) {
                    let nz = ((1.0 + v * 7.0) * 10.0).round() / 10.0;
                    if (nz - z).abs() > 0.01 {
                        self.st.cfg.camera_zoom = Some(nz);
                        self.cfg_changed();
                    }
                }
                let row = c.take(30.0);
                swrow!(self, RectF::new(row.x, row.y, half, 30.0), self.ui.tr(S::HighSpeed), camera_high_speed, false, true);
                swrow!(self, RectF::new(row.x + half + 12.0, row.y, half, 30.0), self.ui.tr(S::Torch), camera_torch, false, true);
            }
            "desktop" => {
                self.ui.card_header(r, Icon::Desktop, self.ui.tr(S::Vdisplay));
                let mut c = Col::new(inner_x, r.y + 42.0, inner_w, 10.0);
                let row = c.take(48.0);
                let bw = (row.w - 16.0) / 3.0;
                let defs: [(S, &str, u32); 3] = [(S::Width, "vdw", self.st.cfg.vd_width.unwrap_or(1920)), (S::Height, "vdh", self.st.cfg.vd_height.unwrap_or(1080)), (S::Density, "vdd", self.st.cfg.vd_dpi.unwrap_or(420))];
                for (i, (lab, key, val)) in defs.iter().enumerate() {
                    let br = RectF::new(row.x + i as f32 * (bw + 8.0), row.y, bw, 48.0);
                    let id = hid(key, 0);
                    self.st.digit_fields.insert(id);
                    if self.ui.focus != Some(id) {
                        self.ui.set_field(id, &val.to_string());
                    }
                    if self.field_box(id, br, self.ui.tr(*lab)) {
                        let v: u32 = self.ui.field_text(id).parse().unwrap_or(0);
                        if v > 0 {
                            match i {
                                0 => self.st.cfg.vd_width = Some(v.min(8192)),
                                1 => self.st.cfg.vd_height = Some(v.min(8192)),
                                _ => self.st.cfg.vd_dpi = Some(v.min(1200)),
                            }
                            self.cfg_changed();
                        }
                    }
                }
                let row = c.take(30.0);
                swrow!(self, row, self.ui.tr(S::Flex), flex_display, false, true);
                let row = c.take(32.0);
                self.ui.label(T13, self.ui.tr(S::MaxSize), row.x, row.cy(), p.text);
                let val = self.menu_label(MenuTarget::Res);
                self.select("resd", RectF::new(row.right() - 150.0, row.y, 150.0, 32.0), "", &val, MenuTarget::Res, true);
            }
            _ => {
                self.ui.card_header(r, Icon::Cast, self.ui.tr(S::Display));
                let mut c = Col::new(inner_x, r.y + 42.0, inner_w, 10.0);
                let half = (inner_w - 12.0) / 2.0;
                let f = c.take(56.0);
                self.ui.label(T12, self.ui.tr(S::MaxSize), f.x, f.y + 8.0, p.text2);
                let val = self.menu_label(MenuTarget::Res);
                self.select("res", RectF::new(f.x, f.y + 24.0, f.w, 32.0), "", &val, MenuTarget::Res, true);
                let f = c.take(56.0);
                self.ui.label(T12, self.ui.tr(S::Rotation), f.x, f.y + 8.0, p.text2);
                let val = self.menu_label(MenuTarget::Rotation);
                self.select("rotation", RectF::new(f.x, f.y + 24.0, f.w, 32.0), "", &val, MenuTarget::Rotation, true);
                let _ = half;
            }
        }
    }

    fn draw_net(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        self.ui.card_header(r, Icon::Globe, self.ui.tr(S::Net));
        let x = r.x + 15.0;
        let w = r.w - 30.0;
        let lines = self.ui.text.wrap(T12, self.ui.tr(S::NetDesc), w);
        let mut y = r.y + 42.0;
        for l in lines.iter().take(3) {
            self.ui.label(T12, l, x, y + 9.0, p.text2);
            y += 17.0;
        }
        y += 9.0;
        let dev = self.st.devices.active.clone();
        let on = dev.as_ref().is_some_and(|d| self.st.sharing.contains(d));
        let enabled = dev.is_some() && self.st.gn.found;
        let row = RectF::new(x, y, w, 30.0);
        if self.ui.switch_row(hid("share", 0), row, self.ui.tr(S::ShareOn), on, enabled, T125) {
            self.toggle_sharing();
        }
        y += 40.0;
        let sb = RectF::new(x, y, w, 62.0);
        self.ui.sc.fill(sb, 11.0, p.surface2);
        self.ui.sc.stroke(sb, 11.0, 1.0, p.line);
        let r1 = sb.y + 17.0;
        self.ui.label(T125, self.ui.tr(S::Relay), sb.x + 12.0, r1, p.text2);
        let (txt, col) = if self.st.relay { (self.ui.tr(S::RelayRunning), p.good) } else { (self.ui.tr(S::RelayStopped), p.text3) };
        let tw = self.ui.label_right(T125S, txt, sb.right() - 12.0, r1, p.text);
        self.ui.sc.circle(sb.right() - 12.0 - tw - 10.0, r1, 3.5, col);
        let r2 = sb.y + 44.0;
        self.ui.label(T125, self.ui.tr(S::Sharing), sb.x + 12.0, r2, p.text2);
        self.ui.label_right(T125S, &self.st.sharing.len().to_string(), sb.right() - 12.0, r2, p.text);
        if self.st.gn.checked && !self.st.gn.found {
            let ir = RectF::new(r.right() - 15.0 - 22.0, r.y + 10.0, 22.0, 22.0);
            self.ui.sc.icon(Icon::Alert, ir.cx(), ir.cy(), 16.0, p.warn);
            self.ui.tip(hid("netneed", 0), ir, self.ui.tr(S::NetNeed));
        }
    }

    fn draw_keys(&mut self, r: RectF) {
        let p = self.ui.pal;
        self.ui.card(r);
        self.ui.card_header(r, Icon::Keyboard, self.ui.tr(S::ShTitle));
        let x = r.x + 15.0;
        let top = r.y + 42.0;
        let left_w = 300.0;
        self.ui.caption(self.ui.tr(S::ShGlobal), x, top + 9.0);
        let rows = [(S::ScShot, "S"), (S::ScCenter, "C"), (S::ScDrag, "W")];
        for (i, (lab, key)) in rows.iter().enumerate() {
            let cy = top + 30.0 + i as f32 * 28.0;
            self.ui.label(T125, self.ui.tr(*lab), x, cy, p.text2);
            let widths: Vec<f32> = ["Ctrl", "Alt", "Shift", key].iter().map(|k| (self.ui.width(M11, k) + 12.0).max(22.0)).collect();
            let total: f32 = widths.iter().sum::<f32>() + 3.0 * 4.0;
            let mut kx = x + left_w - 22.0 - total;
            for (k, w) in ["Ctrl", "Alt", "Shift", key].iter().zip(widths.iter()) {
                self.ui.kbd(k, kx, cy);
                kx += w + 4.0;
            }
        }
        let sx = x + left_w;
        self.ui.sc.fill(RectF::new(sx, top, 1.0, r.bottom() - top - 14.0), 0.0, p.line);
        let rx = sx + 22.0;
        let rw = r.right() - 15.0 - rx;
        let cap = self.ui.tr(S::ShWindow).to_uppercase();
        let cw = self.ui.label_sp(T11S, &cap, rx, top + 9.0, p.text3, 0.77);
        let mut kx = rx + cw + 10.0;
        kx += self.ui.kbd("Alt", kx, top + 9.0) + 5.0;
        kx += self.ui.label(T11, self.ui.tr(S::Or), kx, top + 9.0, p.text3) + 5.0;
        kx += self.ui.kbd("Super", kx, top + 9.0) + 5.0;
        self.ui.label(T11, "+", kx, top + 9.0, p.text3);
        let keys = [("F", S::SkFull), ("H", S::SkHome), ("B", S::SkBack), ("S", S::SkRecents), ("P", S::SkPower), ("R", S::SkRotate), ("V", S::SkPaste), ("O", S::SkOff)];
        let tw = (rw - 3.0 * 8.0) / 4.0;
        for (i, (k, lab)) in keys.iter().enumerate() {
            let (col, row) = (i % 4, i / 4);
            let tr = RectF::new(rx + col as f32 * (tw + 8.0), top + 26.0 + row as f32 * 42.0, tw, 34.0);
            self.ui.sc.fill(tr, 9.0, p.surface2);
            self.ui.sc.stroke(tr, 9.0, 1.0, p.line);
            let kw = self.ui.kbd(k, tr.x + 10.0, tr.cy());
            self.ui.label_fit(T125, self.ui.tr(*lab), tr.x + 10.0 + kw + 9.0, tr.cy(), tr.w - kw - 28.0, p.text2);
        }
    }

    /// A caption above a bare field, inside one bordered box.
    pub fn field_box(&mut self, id: Id, r: RectF, label: &str) -> bool {
        let p = self.ui.pal;
        let focused = self.ui.focus == Some(id);
        let h = self.ui.anim(id ^ 11, focused as u8 as f32, 22.0);
        if h > 0.0 {
            self.ui.sc.stroke(r.inset(-1.5), 10.5, 3.0, p.accent_soft.alpha(h));
        }
        self.ui.sc.fill(r, 9.0, p.surface2.mix(p.surface, h));
        self.ui.sc.stroke(r, 9.0, 1.0, p.line_strong.mix(p.accent_line, h));
        self.ui.label_sp(T10S, &label.to_uppercase(), r.x + 10.0, r.y + 13.0, p.text3, 0.5);
        self.ui.text_field(id, RectF::new(r.x + 10.0, r.y + 22.0, r.w - 20.0, 22.0), "", None, M125_F, FieldMode::Bare)
    }

    // ---------------------------------------------------------------- select menus

    pub fn menu_items(&self, t: MenuTarget) -> Vec<(String, String)> {
        let lang = self.st.lang;
        let tr = |s: S| s.text(lang).to_string();
        match t {
            MenuTarget::Renderer => {
                let mut v = vec![("auto".to_string(), tr(S::Auto))];
                if self.st.drivers.is_empty() {
                    for (k, l) in [("direct3d", "D3D11 (Direct3D)"), ("opengl", "OpenGL"), ("opengles2", "OpenGL ES 2"), ("vulkan", "Vulkan"), ("software", "Software")] {
                        v.push((k.to_string(), l.to_string()));
                    }
                } else {
                    v.extend(self.st.drivers.iter().cloned());
                }
                v
            }
            MenuTarget::AudioCodec => vec![("auto".into(), tr(S::Auto)), ("opus".into(), "Opus".into()), ("aac".into(), "AAC".into()), ("flac".into(), "FLAC".into()), ("raw".into(), "Raw".into())],
            MenuTarget::Res => {
                let mut v = vec![("0".to_string(), tr(S::Original))];
                v.extend(RES_STEPS.iter().map(|r| (r.to_string(), res_name(*r, lang))));
                v
            }
            MenuTarget::ResCam => {
                let mut v = vec![("0".to_string(), "1920x1080".to_string())];
                v.extend(RES_STEPS.iter().map(|r| (r.to_string(), cam_size(&r.to_string()).to_string())));
                v
            }
            MenuTarget::Rotation => vec![("0".into(), tr(S::RotDefault)), ("90".into(), "90\u{b0}".into()), ("180".into(), "180\u{b0}".into()), ("270".into(), "270\u{b0}".into()), ("flip0".into(), tr(S::RotMirror))],
            MenuTarget::CameraId => {
                let mut v = vec![(String::new(), tr(S::Auto))];
                v.extend(self.st.cameras.iter().cloned());
                v
            }
            MenuTarget::CameraAr => vec![("0".into(), tr(S::Sensor)), ("4:3".into(), "4:3".into()), ("16:9".into(), "16:9".into()), ("16:10".into(), "16:10".into()), ("1:1".into(), "1:1".into())],
            MenuTarget::Lang => vec![("en".into(), "English".into()), ("fr".into(), "Fran\u{e7}ais".into())],
        }
    }

    pub fn menu_value(&self, t: MenuTarget) -> String {
        let c = &self.st.cfg;
        match t {
            MenuTarget::Renderer => c.render_driver.clone().unwrap_or_else(|| "auto".into()),
            MenuTarget::AudioCodec => c.audio_codec.clone().unwrap_or_else(|| "auto".into()),
            MenuTarget::Res | MenuTarget::ResCam => c.res.clone().unwrap_or_else(|| "0".into()),
            MenuTarget::Rotation => c.rotation.clone().unwrap_or_else(|| "0".into()),
            MenuTarget::CameraId => c.camera_id.clone().unwrap_or_default(),
            MenuTarget::CameraAr => c.camera_ar.clone().unwrap_or_else(|| "0".into()),
            MenuTarget::Lang => if self.st.lang == Lang::Fr { "fr".into() } else { "en".into() },
        }
    }

    pub fn menu_label(&self, t: MenuTarget) -> String {
        let cur = self.menu_value(t);
        let items = self.menu_items(t);
        items.iter().find(|i| i.0 == cur).map(|i| i.1.clone()).unwrap_or(cur)
    }

    pub fn select(&mut self, key: &str, r: RectF, prefix: &str, value: &str, t: MenuTarget, enabled: bool) {
        let open = self.st.menu.as_ref().is_some_and(|m| m.target == t);
        if self.ui.select_btn(hid(key, 0), r, prefix, value, open, enabled) {
            if t == MenuTarget::CameraId && self.st.cameras.is_empty() {
                self.load_cameras();
            }
            let items = self.menu_items(t);
            let cur = self.menu_value(t);
            let selected = items.iter().position(|i| i.0 == cur).unwrap_or(0);
            self.st.menu = Some(Menu { target: t, anchor: r, items, selected, hot: selected });
        }
    }

    pub fn apply_menu(&mut self, t: MenuTarget, v: &str) {
        let c = &mut self.st.cfg;
        match t {
            MenuTarget::Renderer => c.render_driver = Some(v.to_string()),
            MenuTarget::AudioCodec => c.audio_codec = Some(v.to_string()),
            MenuTarget::Res | MenuTarget::ResCam => c.res = Some(v.to_string()),
            MenuTarget::Rotation => c.rotation = Some(v.to_string()),
            MenuTarget::CameraId => c.camera_id = Some(v.to_string()),
            MenuTarget::CameraAr => c.camera_ar = Some(v.to_string()),
            MenuTarget::Lang => {
                self.st.lang = if v == "fr" { Lang::Fr } else { Lang::En };
                self.ui.lang = self.st.lang;
                self.save_prefs();
                return;
            }
        }
        self.cfg_changed();
    }
}

pub const M125_F: Font = Font::mono(25);

pub fn parse_hex(s: &str) -> Option<Color> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    u32::from_str_radix(t, 16).ok().map(Color::rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours_are_read_with_or_without_the_hash() {
        assert_eq!(parse_hex("#2196f3").unwrap().hex(), 0x2196f3);
        assert_eq!(parse_hex("2196F3").unwrap().hex(), 0x2196f3);
        assert!(parse_hex("#12345").is_none());
        assert!(parse_hex("#gggggg").is_none());
    }

    #[test]
    fn resolutions_are_named_the_way_people_say_them() {
        assert_eq!(res_name(1920, Lang::En), "1080p (Full HD)");
        assert_eq!(res_name(3840, Lang::Fr), "2160p (4K)");
    }
}
