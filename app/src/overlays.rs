//! The console, the accent picker, the modal windows, menus and toasts.

use crate::app::{App, LogEntry, LogKind, LogView, Modal, VisLine};
use crate::bridge::{Msg, Pick};
use crate::gfx::icons::Icon;
use crate::gfx::text::Font;
use crate::gfx::{Color, RectF};
use crate::i18n::S;
use crate::theme::ACCENTS;
use crate::ui::*;
use crate::view::{accent_button, parse_hex, BAR_H, F135S, F14S};

impl App {
    // ---------------------------------------------------------------- console

    pub fn draw_console(&mut self, r: RectF, big: bool) {
        let p = self.ui.pal;
        if !big {
            self.ui.sc.fill(r, 15.0, p.log_bg);
            self.ui.sc.stroke(r, 15.0, 1.0, p.card_bd);
            let hh = 42.0;
            self.ui.sc.icon(Icon::Terminal, r.x + 23.0, r.y + 21.0, 16.0, p.accent_ink);
            self.ui.label(T13S, self.ui.tr(S::Activity), r.x + 40.0, r.y + 21.0, p.text);
            let tips = [S::CopyLog, S::SaveReport, S::ClearLog, S::OpenConsole];
            let icons = [Icon::Copy, Icon::Download, Icon::Trash, Icon::Expand];
            for i in 0..4 {
                let br = RectF::new(r.right() - 8.0 - (4 - i) as f32 * 32.0, r.y + 5.0, 32.0, 32.0);
                if self.ui.icon_button(hid("conbtn", i as u64), br, icons[i], true, false, self.ui.tr(tips[i])) {
                    self.console_action(i);
                }
            }
            self.ui.sc.fill(RectF::new(r.x, r.y + hh, r.w, 1.0), 0.0, p.line);
            let log = RectF::new(r.x, r.y + hh + 1.0, r.w, r.h - hh - 1.0 - 40.0);
            self.log_view(log, false);
            self.term_row(RectF::new(r.x, r.bottom() - 40.0, r.w, 40.0), false);
        } else {
            let log = RectF::new(r.x, r.y, r.w, r.h - 48.0);
            self.ui.sc.fill(log, 0.0, p.log_bg);
            self.log_view(log, true);
            self.term_row(RectF::new(r.x, r.bottom() - 48.0, r.w, 48.0), true);
        }
    }

    fn console_action(&mut self, i: usize) {
        match i {
            0 => {
                let text = self.log_text();
                crate::platform::clipboard_set(&text);
                self.toast(Icon::Copy, self.ui.tr(S::TCopied));
            }
            1 => {
                let text = self.log_text();
                let name = format!("scrcpygui-report-{}.txt", crate::win32::now_ms() as u64);
                self.rt.spawn(async move {
                    let r = scrcpy_engine::save_report(text, name).await;
                    crate::bridge::send(Msg::Saved(r));
                });
            }
            2 => {
                self.st.log.clear();
                self.st.log_version += 1;
                self.toast(Icon::Trash, self.ui.tr(S::TCleared));
            }
            _ => self.open_modal(Modal::Console),
        }
    }

    fn log_text(&self) -> String {
        self.st
            .log
            .iter()
            .map(|e| if e.tag.is_empty() { e.text.clone() } else { format!("{} {}", e.tag, e.text) })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn term_row(&mut self, r: RectF, big: bool) {
        let p = self.ui.pal;
        self.ui.sc.fill(RectF::new(r.x, r.y, r.w, 1.0), 0.0, p.line);
        let pad = if big { 18.0 } else { 15.0 };
        self.ui.label(Font::mono(24), "adb", r.x + pad, r.cy(), p.accent_ink);
        let bw = 76.0;
        let id = hid(if big { "term2" } else { "term" }, 0);
        let fr = RectF::new(r.x + pad + 34.0, r.y + 4.0, r.w - pad - 34.0 - bw - 14.0, r.h - 8.0);
        self.ui.text_field(id, fr, self.ui.tr(S::TermPh), None, Font::mono(24), FieldMode::Bare);
        let mut run = self.ui.submitted.contains(&id);
        let br = RectF::new(r.right() - bw - 8.0, r.cy() - 13.0, bw, 26.0);
        if self.ui.button(hid(if big { "runbtn2" } else { "runbtn" }, 0), br, self.ui.tr(S::Run), None, Kind::Primary, true) {
            run = true;
        }
        if run {
            let cmd = self.ui.field_text(id).to_string();
            if !cmd.trim().is_empty() {
                self.remember_command(cmd.trim());
                self.run_terminal(cmd);
            }
            self.ui.set_field(id, "");
            if let Some(f) = self.ui.fields.get_mut(&id) {
                *f = FieldState::default();
            }
        }
    }

    fn log_view(&mut self, r: RectF, big: bool) {
        let p = self.ui.pal;
        let mut lv = std::mem::take(if big { &mut self.st.log_big } else { &mut self.st.log_small });
        let font = if big { Font::mono(25) } else { Font::mono(24) };
        let lh = if big { 21.0 } else { 20.0 };
        let (padx, pady) = if big { (18.0, 10.0) } else { (15.0, 8.0) };
        let charw = self.ui.width(font, "0").max(1.0);
        let max_w = r.w - 2.0 * padx - 12.0;
        let cpl = max_w as i32;
        if lv.key != (cpl, self.st.log_version) {
            rewrap(&mut lv, &self.st.log, max_w, font, &mut self.ui.text);
            lv.key = (cpl, self.st.log_version);
        }
        let view_h = r.h - 2.0 * pady;
        let content_h = lv.vis.len() as f32 * lh;
        let max_scroll = (content_h - view_h).max(0.0);
        let hover = self.ui.hover_rect(r);
        if hover && self.ui.wheel != 0.0 {
            lv.scroll = (lv.scroll - self.ui.wheel * 3.0 * lh).clamp(0.0, max_scroll);
            lv.stick = lv.scroll >= max_scroll - 1.0;
            lv.bar = 1.0;
        }
        if lv.stick {
            lv.scroll = max_scroll;
        }
        lv.scroll = lv.scroll.clamp(0.0, max_scroll);
        self.ui.sc.clip(r);
        let first = (lv.scroll / lh).floor() as usize;
        let n = (view_h / lh).ceil() as usize + 1;
        for i in first..(first + n).min(lv.vis.len()) {
            let v = &lv.vis[i];
            let y = r.y + pady + i as f32 * lh - lv.scroll + lh / 2.0;
            let mut x = r.x + padx;
            let (tagc, textc) = match v.kind {
                LogKind::Sys => (p.accent_ink, p.text2),
                LogKind::Adb => (p.warn, p.text2),
                LogKind::AdbErr => (p.bad, p.text2),
                LogKind::Gn => (p.good, p.text2),
                LogKind::Cmd => (p.text, p.text),
                LogKind::Plain => (p.text2, p.text2),
            };
            if !v.tag.is_empty() {
                x += self.ui.label(font, &v.tag, x, y, tagc) + charw;
            }
            if !v.text.is_empty() {
                self.ui.label(font, &v.text, x, y, textc);
            }
        }
        self.ui.sc.unclip();
        let bar = self.ui.anim(hid(if big { "lvbar2" } else { "lvbar" }, 0), if hover { 1.0 } else { 0.0 }, 10.0);
        if max_scroll > 0.0 && bar > 0.01 {
            let th = (view_h * view_h / content_h).max(24.0);
            let ty = r.y + pady + (lv.scroll / max_scroll) * (view_h - th);
            self.ui.sc.fill(RectF::new(r.right() - 8.0, ty, 4.0, th), 2.0, p.text3.alpha(0.55 * bar));
        }
        *(if big { &mut self.st.log_big } else { &mut self.st.log_small }) = lv;
    }

    // ---------------------------------------------------------------- accent popover

    pub fn draw_accent_pop(&mut self, win: RectF) {
        if !self.st.pop {
            return;
        }
        let p = self.ui.pal;
        let w = 372.0;
        let h = 244.0;
        let right = win.w - 14.0 - 38.0;
        let r = RectF::new(right - w, win.h - BAR_H + 1.0 - h, w, h);
        if self.ui.edge_down && !r.contains(self.ui.mouse.0, self.ui.mouse.1) && !self.ui.block {
            let ab = accent_button(win, right);
            if !ab.contains(self.ui.mouse.0, self.ui.mouse.1) {
                self.st.pop = false;
                return;
            }
        }
        self.ui.sc.shadow(r.offset(0.0, 8.0), 16.0, 28.0, p.shadow);
        self.ui.sc.fill(r, 16.0, p.surface);
        self.ui.sc.stroke(r, 16.0, 1.0, p.line_strong);
        let x = r.x + 14.0;
        let iw = w - 28.0;
        let t = RectF::new(x, r.y + 14.0, 30.0, 30.0);
        self.ui.sc.fill(t, 9.0, p.accent_soft2);
        self.ui.sc.icon(Icon::Palette, t.cx(), t.cy(), 16.0, p.accent_ink);
        self.ui.label(F135S, self.ui.tr(S::AccentTitle), x + 40.0, r.y + 22.0, p.text);
        self.ui.label(T115, self.ui.tr(S::AccentSub), x + 40.0, r.y + 38.0, p.text3);

        let cols = 10;
        let gap = 8.0;
        let d = (iw - gap * (cols as f32 - 1.0)) / cols as f32;
        let cur = self.st.accent.hex();
        for (i, (hex, name)) in ACCENTS.iter().enumerate() {
            let (cx, cy) = (i % cols, i / cols);
            let c = RectF::new(x + cx as f32 * (d + gap), r.y + 58.0 + cy as f32 * (d + gap), d, d);
            let id = hid("accsw", i as u64);
            let resp = self.ui.interact(id, c);
            let hv = self.ui.anim(id ^ 1, resp.hover as u8 as f32, 22.0);
            let sel = *hex == cur;
            let grow = 1.0 + 0.08 * hv;
            let col = Color::rgb(*hex);
            if sel {
                self.ui.sc.circle(c.cx(), c.cy(), d / 2.0 + 4.5, col);
                self.ui.sc.circle(c.cx(), c.cy(), d / 2.0 + 2.5, p.surface);
            }
            self.ui.sc.circle(c.cx(), c.cy(), d / 2.0 * grow, col);
            if sel {
                let on = if col.luminance() > 0.5 { Color::rgb(0x06100c) } else { Color::rgb(0xffffff) };
                self.ui.sc.icon(Icon::Check, c.cx(), c.cy(), 15.0, on);
            }
            self.ui.tip(id, c, name);
            if resp.clicked {
                self.set_accent(col);
            }
        }
        let y = r.y + 58.0 + 2.0 * d + gap + 14.0;
        let cap = self.ui.tr(S::Custom);
        self.ui.caption(cap, x, y + 6.0);
        // Hue bar.
        let hb = RectF::new(x, y + 22.0, iw, 10.0);
        let steps = 86;
        let (cur_h, cur_s, cur_l) = self.st.accent.to_hsl();
        self.ui.sc.circle(hb.x + 5.0, hb.cy(), 5.0, Color::from_hsl(0.0, 0.8, 0.55));
        self.ui.sc.circle(hb.right() - 5.0, hb.cy(), 5.0, Color::from_hsl(360.0, 0.8, 0.55));
        for i in 0..steps {
            let hue = i as f32 / (steps - 1) as f32 * 360.0;
            let sx = hb.x + 5.0 + (iw - 10.0) * i as f32 / steps as f32;
            self.ui.sc.fill(RectF::new(sx, hb.y, (iw - 10.0) / steps as f32 + 0.6, hb.h), 0.0, Color::from_hsl(hue, 0.8, 0.52));
        }
        let hit = RectF::new(hb.x, hb.y - 6.0, hb.w, hb.h + 12.0);
        let hid_ = hid("huebar", 0);
        let hover = self.ui.hover_rect(hit);
        if hover && self.ui.edge_down {
            self.ui.active = Some(hid_);
        }
        if self.ui.active == Some(hid_) && self.ui.down {
            let t = ((self.ui.mouse.0 - hb.x - 9.0) / (hb.w - 18.0)).clamp(0.0, 1.0);
            let c = Color::from_hsl(t * 360.0, cur_s.max(0.7), cur_l.clamp(0.45, 0.55));
            self.set_accent(c);
        }
        let hx = hb.x + 9.0 + (hb.w - 18.0) * (cur_h / 360.0).clamp(0.0, 1.0);
        self.ui.sc.circle(hx, hb.cy(), 10.0, Color::rgba(0x000000, 60));
        self.ui.sc.circle(hx, hb.cy(), 9.0, Color::rgb(0xffffff));
        self.ui.sc.circle(hx, hb.cy(), 6.0, self.st.accent);
        // Preview, hex field, reset.
        let ry = y + 46.0;
        let pv = RectF::new(x, ry, 32.0, 32.0);
        self.ui.sc.fill(pv, 9.0, self.st.accent);
        self.ui.sc.stroke(pv, 9.0, 1.0, p.line_strong);
        let id = hid("acchex", 0);
        if self.ui.focus != Some(id) {
            self.ui.set_field(id, &format!("#{:06x}", self.st.accent.hex()));
        }
        let rb = RectF::new(r.right() - 14.0 - 100.0, ry, 100.0, 32.0);
        let fr = RectF::new(pv.right() + 10.0, ry, rb.x - pv.right() - 20.0, 32.0);
        if self.ui.text_field(id, fr, "#000000", Some(Icon::Palette), M12, FieldMode::Normal) {
            let t = self.ui.field_text(id).to_string();
            if t.len() == 7 {
                if let Some(c) = parse_hex(&t) {
                    self.set_accent(c);
                }
            }
        }
        if self.ui.button(hid("accreset", 0), rb, self.ui.tr(S::Reset), None, Kind::Default, true) {
            self.set_accent(Color::rgb(crate::theme::DEFAULT_ACCENT));
        }
    }

    fn set_accent(&mut self, c: Color) {
        if c.hex() == self.st.accent.hex() {
            return;
        }
        self.st.accent = c;
        self.save_prefs();
        self.rebuild_palette();
    }

    // ---------------------------------------------------------------- modals

    pub fn draw_modal(&mut self, win: RectF) {
        let Some(kind) = self.st.modal else { return };
        let p = self.ui.pal;
        let open = self.st.modal_open;
        let t = self.ui.anim(hid("modalfade", 0), open as u8 as f32, 18.0);
        if !open && t <= 0.001 {
            self.st.modal = None;
            self.ui.snap(hid("modalfade", 0), 0.0);
            return;
        }
        let target = self.discovered().into_iter().find(|d| d.name == self.st.pair_name);
        // The record leaves the network as soon as the code is accepted, well before adb is done.
        let pair_address = if self.st.wifi_busy {
            Some(self.st.pair_address.clone())
        } else {
            target.as_ref().filter(|d| d.service.contains("pairing")).map(|d| d.address.clone())
        };
        let (mw, mut mh) = modal_size(kind, win);
        if kind == Modal::Pair && pair_address.is_none() && self.st.wifi_result.is_some() {
            mh += 90.0;
        }
        let slide = (1.0 - t) * 10.0;
        let r = RectF::new((win.w - mw) / 2.0, (win.h - mh) / 2.0 + slide, mw, mh);
        self.ui.sc.backdrop(t, p.scrim);
        self.ui.sc.alpha = t;
        if self.ui.edge_down && !self.ui.block && !r.contains(self.ui.mouse.0, self.ui.mouse.1) && open {
            self.close_modal();
        }
        self.ui.sc.shadow(r.offset(0.0, 10.0), 18.0, 36.0, p.shadow.alpha(t));
        self.ui.sc.fill(r, 18.0, p.surface);
        self.ui.sc.stroke(r, 18.0, 1.0, p.line_strong);
        let (icon, title, subtitle) = match kind {
            Modal::Settings => (Icon::Gear, S::SettingsTitle, self.ui.tr(S::SettingsSub).to_string()),
            Modal::Wifi => (Icon::Wifi, S::WifiTitle, self.ui.tr(S::WifiSub).to_string()),
            Modal::Pair => {
                let name = self.st.pair_name.trim_start_matches("adb-");
                let sub = match &target {
                    Some(d) => format!("{} ({})", d.address, name),
                    None => name.to_string(),
                };
                (Icon::Link, if pair_address.is_some() { S::PairTitle } else { S::PairNotReady }, sub)
            }
            Modal::Console => (Icon::Terminal, S::Activity, "adb, scrcpy, Gnirehtet".to_string()),
        };
        let tile = RectF::new(r.x + 18.0, r.y + 16.0, 34.0, 34.0);
        self.ui.sc.fill(tile, 10.0, p.accent_soft2);
        self.ui.sc.icon(icon, tile.cx(), tile.cy(), 20.0, p.accent_ink);
        self.ui.label(F14S, self.ui.tr(title), r.x + 63.0, r.y + 26.0, p.text);
        self.ui.label_fit(T12, &subtitle, r.x + 63.0, r.y + 44.0, r.w - 63.0 - 60.0, p.text3);
        let xb = RectF::new(r.right() - 16.0 - 34.0, r.y + 14.0, 34.0, 34.0);
        if self.ui.icon_button(hid("modalx", 0), xb, Icon::X, true, false, self.ui.tr(S::Close)) {
            self.close_modal();
        }
        if kind == Modal::Console {
            let tips = [S::CopyLog, S::SaveReport, S::ClearLog];
            let icons = [Icon::Copy, Icon::Download, Icon::Trash];
            for i in 0..3 {
                let br = RectF::new(xb.x - 6.0 - (3 - i) as f32 * 34.0, r.y + 14.0, 34.0, 34.0);
                if self.ui.icon_button(hid("conbig", i as u64), br, icons[i], true, false, self.ui.tr(tips[i])) {
                    self.console_action(i);
                }
            }
            self.ui.sc.fill(RectF::new(r.x, r.y + 64.0, r.w, 1.0), 0.0, p.line);
            self.draw_console(RectF::new(r.x, r.y + 65.0, r.w, r.h - 65.0), true);
            return;
        }
        let body = RectF::new(r.x + 18.0, r.y + 68.0, r.w - 36.0, r.h - 68.0);
        match kind {
            Modal::Settings => self.settings_body(body, r),
            Modal::Wifi => self.wifi_body(body, r),
            Modal::Pair => self.pair_body(body, r, pair_address),
            Modal::Console => {}
        }
    }

    fn settings_body(&mut self, b: RectF, r: RectF) {
        let p = self.ui.pal;
        let mut y = b.y;
        self.ui.caption(self.ui.tr(S::Tools), b.x, y + 7.0);
        y += 20.0;
        let list = RectF::new(b.x, y, b.w, 92.0);
        self.ui.sc.stroke(list, 12.0, 1.0, p.line);
        for (i, scrcpy) in [true, false].iter().enumerate() {
            let row = RectF::new(list.x, list.y + i as f32 * 46.0, list.w, 46.0);
            if i == 1 {
                self.ui.sc.fill(RectF::new(row.x, row.y, row.w, 1.0), 0.0, p.line);
            }
            self.ui.sc.icon(if *scrcpy { Icon::Cast } else { Icon::Globe }, row.x + 26.0, row.cy(), 20.0, p.text3);
            let name = if *scrcpy { "scrcpy" } else { "Gnirehtet" };
            let nw = self.ui.label(T13S, name, row.x + 44.0, row.cy(), p.text);
            let (found, down, pct, ver, latest) = if *scrcpy {
                let t = &self.st.scrcpy;
                (t.found, t.downloading, t.pct, t.version.clone(), t.latest.clone())
            } else {
                let t = &self.st.gn;
                (t.found, t.downloading, t.pct, String::new(), None)
            };
            if *scrcpy && found {
                self.ui.label(M115, &ver, row.x + 44.0 + nw + 8.0, row.cy(), p.text3);
            }
            let kind = if *scrcpy { crate::bridge::DownloadKind::Scrcpy } else { crate::bridge::DownloadKind::Gnirehtet };
            if down {
                let s = format!("{}%", pct);
                self.ui.pill(&s, Lead::None, (row.right() - 14.0 - 52.0, row.cy()), p.warn, p.surface.mix(p.warn, 0.14));
            } else if !found {
                let br = RectF::new(row.right() - 12.0 - 110.0, row.cy() - 13.0, 110.0, 26.0);
                if self.ui.button(hid("setdl", *scrcpy as u64), br, self.ui.tr(S::Download), Some(Icon::Download), Kind::Primary, true) {
                    self.download(kind);
                }
            } else if let Some(v) = latest {
                let label = self.ui.tr(S::UpdateTo).replace("{v}", &v);
                let w = self.ui.width(T12S, &label) + 40.0;
                let br = RectF::new(row.right() - 12.0 - w, row.cy() - 13.0, w, 26.0);
                if self.ui.button(hid("setupd", 0), br, &label, Some(Icon::Zap), Kind::Primary, true) {
                    self.download(kind);
                }
            } else {
                let s = self.ui.tr(if *scrcpy && self.st.scrcpy.compared { S::UpToDate } else { S::Installed });
                let w = self.ui.width(T11S, s) + 16.0;
                self.ui.pill(s, Lead::None, (row.right() - 14.0 - w, row.cy()), p.good, p.surface.mix(p.good, 0.14));
            }
        }
        y += 92.0 + 8.0;
        let id = hid("toolspath", 0);
        self.field_default(id, self.st.cfg.scrcpy_path.clone().unwrap_or_default().as_str());
        let fr = RectF::new(b.x, y, b.w, 32.0);
        if self.ui.text_field(id, fr, self.ui.tr(S::PathPh), Some(Icon::Folder), M115, FieldMode::Normal) {
            let t = self.ui.field_text(id).to_string();
            self.st.cfg.scrcpy_path = if t.is_empty() { None } else { Some(t) };
            self.cfg_changed();
        }
        let br = RectF::new(fr.right() - 86.0 - 4.0, fr.y + 3.0, 86.0, 26.0);
        if self.ui.button(hid("browse_tools", 0), br, self.ui.tr(S::Browse), None, Kind::Default, true) {
            self.pick_folder(Pick::ToolsFolder);
        }
        y += 32.0 + 14.0;
        self.ui.caption(self.ui.tr(S::Language), b.x, y + 7.0);
        y += 20.0;
        let val = self.menu_label(crate::app::MenuTarget::Lang);
        self.select("langsel", RectF::new(b.x, y, b.w, 32.0), "", &val, crate::app::MenuTarget::Lang, true);
        y += 32.0 + 14.0;
        self.ui.caption(self.ui.tr(S::Adb), b.x, y + 7.0);
        y += 20.0;
        let w1 = self.ui.width(T125S, self.ui.tr(S::KillAdb)) + 48.0;
        if self.ui.button(hid("killadb", 0), RectF::new(b.x, y, w1, 32.0), self.ui.tr(S::KillAdb), Some(Icon::Sync), Kind::Default, true) {
            self.restart_adb();
        }
        let w2 = self.ui.width(T125S, self.ui.tr(S::ClearRecents)) + 48.0;
        if self.ui.button(hid("clearrecents", 0), RectF::new(b.x + w1 + 8.0, y, w2, 32.0), self.ui.tr(S::ClearRecents), Some(Icon::Trash), Kind::Default, true) {
            match self.engine.update_settings(|s| s.clear_recent_connections()) {
                Ok(()) => self.toast(Icon::Trash, self.ui.tr(S::TRecents)),
                Err(m) => crate::bridge::send(Msg::Failed(m)),
            }
        }
        let fy = r.bottom() - 56.0;
        self.ui.sc.fill(RectF::new(r.x, fy, r.w, 1.0), 0.0, p.line);
        let db = RectF::new(r.right() - 18.0 - 96.0, fy + 12.0, 96.0, 34.0);
        if self.ui.button(hid("setdone", 0), db, self.ui.tr(S::Done), None, Kind::Primary, true) {
            self.close_modal();
        }
    }

    fn wifi_body(&mut self, b: RectF, _r: RectF) {
        let p = self.ui.pal;
        let busy = self.st.wifi_busy;
        if busy {
            self.ui.animating = true;
        }
        let btn_w = 112.0;
        let mut y = b.y;

        self.ui.caption(self.ui.tr(S::SecConnect), b.x, y + 7.0);
        y += 22.0;
        let id = hid("wifiaddr", 0);
        self.ui.text_field(id, RectF::new(b.x, y, b.w - btn_w - 8.0, 34.0), "192.168.1.20:5555", Some(Icon::Wifi), M12, FieldMode::Normal);
        let enabled = !busy && !self.ui.field_text(id).trim().is_empty();
        let label = if busy { self.ui.tr(S::Connecting) } else { self.ui.tr(S::Connect) };
        let go = self.ui.button(hid("wificonnect", 0), RectF::new(b.right() - btn_w, y, btn_w, 34.0), label, None, Kind::Primary, enabled);
        if go || (self.ui.submitted.contains(&id) && enabled) {
            let a = self.ui.field_text(id).to_string();
            self.connect(a);
        }
        y += 34.0 + 12.0;

        let recents: Vec<String> = self.st.settings.recent_connections.iter().take(3).cloned().collect();
        if !recents.is_empty() {
            let list = RectF::new(b.x, y, b.w, recents.len() as f32 * 36.0);
            self.ui.sc.stroke(list, 12.0, 1.0, p.line);
            for (i, a) in recents.iter().enumerate() {
                let row = RectF::new(b.x, y + i as f32 * 36.0, b.w, 36.0);
                let rid = hid("recent", i as u64);
                let resp = self.ui.interact(rid, row);
                let hv = self.ui.anim(rid ^ 1, resp.hover as u8 as f32, 20.0);
                if i > 0 {
                    self.ui.sc.fill(RectF::new(row.x, row.y, row.w, 1.0), 0.0, p.line);
                }
                if hv > 0.0 {
                    self.ui.sc.fill(row.inset_xy(1.0, 1.0), 8.0, p.surface2.alpha(hv));
                }
                self.ui.sc.icon(Icon::Clock, row.x + 22.0, row.cy(), 14.0, p.text3);
                self.ui.label(M12, a, row.x + 38.0, row.cy(), p.text);
                let br = RectF::new(row.right() - 8.0 - 76.0, row.cy() - 13.0, 76.0, 26.0);
                if self.ui.button(hid("recentgo", i as u64), br, self.ui.tr(S::Connect), None, Kind::Default, !busy) {
                    self.ui.set_field(id, a);
                    self.connect(a.clone());
                }
            }
            y += list.h + 12.0;
        }

        self.ui.sc.fill(RectF::new(b.x, y + 4.0, b.w, 1.0), 0.0, p.line);
        y += 18.0;
        self.ui.caption(self.ui.tr(S::SecPair), b.x, y + 7.0);
        y += 22.0;
        let lines = self.ui.text.wrap(T12, self.ui.tr(S::PairHint), b.w);
        for l in &lines {
            self.ui.label(T12, l, b.x, y + 8.0, p.text3);
            y += 17.0;
        }
        y += 8.0;
        let (ida, idc) = (hid("pairaddr", 0), hid("paircode", 0));
        self.st.digit_fields.insert(idc);
        let code_w = 120.0;
        let addr_w = b.w - code_w - btn_w - 16.0;
        self.ui.text_field(ida, RectF::new(b.x, y, addr_w, 34.0), "192.168.1.20:41233", Some(Icon::Link), M12, FieldMode::Normal);
        self.ui.text_field(idc, RectF::new(b.x + addr_w + 8.0, y, code_w, 34.0), "123456", None, M12, FieldMode::Normal);
        let enabled = !busy && self.ui.field_text(idc).trim().len() == 6 && !self.ui.field_text(ida).trim().is_empty();
        let label = if busy { self.ui.tr(S::Connecting) } else { self.ui.tr(S::Pair) };
        let go = self.ui.button(hid("wifipair", 0), RectF::new(b.right() - btn_w, y, btn_w, 34.0), label, None, Kind::Default, enabled);
        if go || (self.ui.submitted.contains(&idc) && enabled) {
            let (a, c) = (self.ui.field_text(ida).to_string(), self.ui.field_text(idc).to_string());
            self.pair(a, c);
        }
        y += 34.0 + 14.0;
        self.wifi_result_box(b, y);
    }

    /// The dialog behind a discovered device: the pairing code when its pairing
    /// screen is open, otherwise where to go on the device.
    fn pair_body(&mut self, b: RectF, r: RectF, address: Option<String>) {
        let p = self.ui.pal;
        let by = r.bottom() - 14.0 - 36.0;
        let Some(address) = address else {
            let mut y = self.wifi_result_box(b, b.y + 6.0);
            for l in self.ui.text.wrap(T125, self.ui.tr(S::PairNotReadyBody), b.w) {
                self.ui.label(T125, &l, b.x, y + 9.0, p.text2);
                y += 19.0;
            }
            let rot = (((self.ui.now / 40.0) as u32) % 24) as u8;
            self.ui.animating = true;
            self.ui.sc.icon_rot(Icon::Refresh, b.x + 8.0, y + 26.0, 16.0, p.text3, rot);
            self.ui.label(T125, self.ui.tr(S::PairSearching), b.x + 24.0, y + 26.0, p.text3);
            if self.ui.now >= self.st.pair_poll_at {
                self.st.pair_poll_at = self.ui.now + 2000.0;
                let e = self.engine.clone();
                self.rt.spawn(async move {
                    let _ = e.refresh_devices().await;
                });
            }
            if self.ui.button(hid("paircancel", 0), RectF::new(b.x, by, b.w, 36.0), self.ui.tr(S::Cancel), None, Kind::Default, true) {
                self.close_modal();
            }
            return;
        };
        let id = hid("pairmodalcode", 0);
        self.st.digit_fields.insert(id);
        let busy = self.st.wifi_busy;
        if busy {
            self.ui.animating = true;
        }
        let mut y = b.y + 6.0;
        self.ui.text_field(id, RectF::new(b.x, y, b.w, 38.0), self.ui.tr(S::PairCode), None, M12, FieldMode::Normal);
        if self.ui.focus.is_none() && !busy {
            self.ui.focus = Some(id);
        }
        y += 38.0 + 12.0;
        self.wifi_result_box(b, y);
        let enabled = !busy && self.ui.field_text(id).trim().len() == 6;
        let label = if busy { self.ui.tr(S::Connecting) } else { self.ui.tr(S::Pair) };
        let go = self.ui.button(hid("pairmodalgo", 0), RectF::new(b.x, by, b.w, 36.0), label, None, Kind::Primary, enabled);
        if go || (self.ui.submitted.contains(&id) && enabled) {
            let code = self.ui.field_text(id).to_string();
            self.pair(address, code);
        }
    }

    fn wifi_result_box(&mut self, b: RectF, y: f32) -> f32 {
        let p = self.ui.pal;
        let Some(res) = &self.st.wifi_result else { return y };
        let (ok, msg, hint) = (res.ok, res.msg.clone(), res.hint.clone());
        let mut lines = self.ui.text.wrap(T125, &msg, b.w - 44.0);
        if let Some(h) = &hint {
            lines.extend(self.ui.text.wrap(T125, h, b.w - 44.0));
        }
        let bh = lines.len() as f32 * 18.0 + 20.0;
        let r = RectF::new(b.x, y, b.w, bh);
        let col = if ok { p.good } else { p.bad };
        self.ui.sc.fill(r, 11.0, p.surface.mix(col, 0.11));
        self.ui.sc.icon(if ok { Icon::Check } else { Icon::Alert }, r.x + 20.0, r.y + 19.0, 15.0, col);
        let nmsg = self.ui.text.wrap(T125, &msg, b.w - 44.0).len();
        for (i, l) in lines.iter().enumerate() {
            let c = if i < nmsg { p.text } else { p.text2 };
            self.ui.label(T125, l, r.x + 38.0, r.y + 19.0 + i as f32 * 18.0, c);
        }
        y + bh + 12.0
    }

    // ---------------------------------------------------------------- menu and toasts

    pub fn draw_menu(&mut self, win: RectF) {
        let Some(m) = &self.st.menu else { return };
        let p = self.ui.pal;
        let n = m.items.len();
        let h = n as f32 * 30.0 + 8.0;
        let widest = m.items.iter().map(|i| i.1.clone()).collect::<Vec<_>>();
        let widest = widest.iter().map(|l| self.ui.width(T125S, l)).fold(0.0f32, f32::max);
        let w = m.anchor.w.max(140.0).max((widest + 56.0).min(420.0));
        let mut x = m.anchor.x;
        x = x.min(win.w - w - 10.0).max(8.0);
        let below = m.anchor.bottom() + 6.0 + h < win.h - 4.0;
        let y = if below { m.anchor.bottom() + 6.0 } else { (m.anchor.y - h - 6.0).max(8.0) };
        let r = self.ui.on_pixels(RectF::new(x, y, w, h));
        let items = m.items.clone();
        let selected = m.selected;
        let target = m.target;
        let mut hot = m.hot;
        self.ui.sc.shadow(r.offset(0.0, 8.0), 12.0, 22.0, p.shadow);
        self.ui.sc.fill(r, 12.0, p.surface);
        self.ui.sc.stroke(r, 12.0, 1.0, p.line_strong);
        let mut chosen: Option<String> = None;
        for (i, (val, label)) in items.iter().enumerate() {
            let ir = RectF::new(r.x + 4.0, r.y + 4.0 + i as f32 * 30.0, r.w - 8.0, 30.0);
            let hover = self.ui.hover_rect(ir);
            if hover && (self.ui.mouse != (-1.0, -1.0)) {
                hot = i;
            }
            if hot == i {
                self.ui.sc.fill(ir, 8.0, p.accent_soft);
            }
            self.ui.label_fit(if Some(i) == selected { T125S } else { T125 }, label, ir.x + 10.0, ir.cy(), ir.w - 40.0, p.text);
            if Some(i) == selected {
                self.ui.sc.icon(Icon::Check, ir.right() - 18.0, ir.cy(), 14.0, p.accent_ink);
            }
            if hover && self.ui.edge_down {
                chosen = Some(val.clone());
            }
        }
        if let Some(m) = &mut self.st.menu {
            m.hot = hot;
        }
        if let Some(v) = chosen {
            self.apply_menu(target, &v);
            self.st.menu = None;
        } else if self.ui.edge_down && !r.contains(self.ui.mouse.0, self.ui.mouse.1) {
            self.st.menu = None;
        }
    }

    pub fn draw_toasts(&mut self, win: RectF) {
        let p = self.ui.pal;
        let now = self.ui.now;
        let mut y = win.h - BAR_H - 18.0;
        let toasts: Vec<(String, Icon, f64)> = self.st.toasts.iter().map(|t| (t.text.clone(), t.icon, t.born)).collect();
        for (text, icon, born) in toasts.iter().rev() {
            let age = (now - born) as f32;
            let tin = (age / 220.0).clamp(0.0, 1.0);
            let tin = 1.0 - (1.0 - tin).powi(3);
            let out = ((3200.0 - age) / 260.0).clamp(0.0, 1.0);
            let a = tin.min(out);
            if age < 260.0 || age > 2900.0 {
                self.ui.animating = true;
            }
            let w = (self.ui.width(T125S, text) + 58.0).min(win.w - 40.0);
            let r = self.ui.on_pixels(RectF::new(win.w - 18.0 - w, y - 40.0 + (1.0 - a) * 10.0, w, 40.0));
            self.ui.sc.shadow(r.offset(0.0, 6.0), 12.0, 18.0, p.shadow.alpha(a));
            self.ui.sc.fill(r, 12.0, p.tooltip_bg.alpha(a));
            self.ui.sc.icon(*icon, r.x + 22.0, r.cy(), 16.0, p.accent.alpha(a));
            let fit = self.ui.text.fit(T125S, text, w - 58.0, 0.0);
            self.ui.label(T125S, &fit, r.x + 40.0, r.cy(), p.tooltip_fg.alpha(a));
            y -= 48.0;
        }
        if !self.st.toasts.is_empty() {
            self.ui.wake_at(now + 100.0);
        }
    }
}

fn rewrap(lv: &mut LogView, entries: &[LogEntry], max_w: f32, font: Font, text: &mut crate::gfx::text::Text) {
    lv.vis.clear();
    let sp = text.width(font, " ", 0.0);
    for e in entries {
        let prefix = if e.tag.is_empty() { 0.0 } else { text.width(font, &e.tag, 0.0) + sp };
        let mut first = true;
        let mut cur = String::new();
        let mut w = 0.0;
        for ch in e.text.chars() {
            let cw = text.width(font, ch.encode_utf8(&mut [0; 4]), 0.0);
            let room = if first { max_w - prefix } else { max_w };
            if w + cw > room && !cur.is_empty() {
                lv.vis.push(VisLine { kind: e.kind, tag: if first { e.tag.clone() } else { String::new() }, text: std::mem::take(&mut cur) });
                first = false;
                w = 0.0;
            }
            cur.push(ch);
            w += cw;
        }
        lv.vis.push(VisLine { kind: e.kind, tag: if first { e.tag.clone() } else { String::new() }, text: cur });
    }
}

pub fn modal_size(kind: Modal, win: RectF) -> (f32, f32) {
    match kind {
        Modal::Settings => (540.0, 430.0),
        Modal::Wifi => (540.0, 476.0),
        Modal::Pair => (440.0, 270.0),
        Modal::Console => ((win.w - 80.0).min(1040.0), (win.h - 80.0).min(664.0)),
    }
}

impl App {
    /// Work that is better done while nothing moves, so that no frame pays for it later.
    pub fn warm_idle(&mut self) {
        self.r.warm_idle();
        let win = RectF::new(0.0, 0.0, self.r.canvas.w as f32 / self.r.scale, self.r.canvas.h as f32 / self.r.scale);
        for kind in [Modal::Settings, Modal::Wifi, Modal::Pair, Modal::Console] {
            let (w, h) = modal_size(kind, win);
            self.r.warm_shadow(w, h, 18.0, 36.0);
        }
        self.r.warm_icons(&[12.0, 13.0, 14.0, 15.0, 16.0, 18.0, 20.0, 23.0]);
    }
}
