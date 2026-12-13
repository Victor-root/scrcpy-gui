//! The application: its state, the bridge to the engine, and the frame loop.

use crate::bridge::{self, DownloadKind, Msg, Pick};
use crate::gfx::icons::Icon;
use crate::gfx::text::Text;
use crate::gfx::{Color, RectF};
use crate::i18n::{Lang, S};
use crate::platform::{self, Input};
use crate::scene::Renderer;
use crate::theme::{Palette, ThemeMode, DEFAULT_ACCENT};
use crate::ui::{hid, FieldState, Id, Ui};
use scrcpy_engine::{
    Component, DeviceSnapshot, DownloadStage, Engine, EngineOptions, Event, MdnsService, ScrcpyConfig, Settings, SettingsStore,
};
use std::collections::{HashMap, HashSet};

pub const MIN_W: f32 = 1280.0;
pub const MIN_H: f32 = 800.0;
/// The bitrate in Mbps a fresh installation starts with.
const FIRST_BITRATE: u32 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    Settings,
    Wifi,
    Pair,
    Console,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuTarget {
    Renderer,
    AudioCodec,
    Res,
    ResCam,
    Rotation,
    CameraId,
    CameraAr,
    Lang,
}

pub struct Menu {
    pub target: MenuTarget,
    pub anchor: RectF,
    pub items: Vec<(String, String)>,
    pub selected: usize,
    pub hot: usize,
}

pub struct Toast {
    pub text: String,
    pub icon: Icon,
    pub born: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Sys,
    Adb,
    AdbErr,
    Gn,
    Cmd,
    Plain,
}

pub struct LogEntry {
    pub kind: LogKind,
    pub tag: String,
    pub text: String,
}

pub struct VisLine {
    pub kind: LogKind,
    pub tag: String,
    pub text: String,
}

#[derive(Default)]
pub struct LogView {
    pub scroll: f32,
    pub stick: bool,
    pub vis: Vec<VisLine>,
    pub key: (i32, u64),
    pub bar: f32,
}

pub struct Tool {
    pub found: bool,
    pub version: String,
    pub latest: Option<String>,
    pub downloading: bool,
    pub pct: u64,
    pub checked: bool,
}

pub struct WifiResult {
    pub ok: bool,
    pub msg: String,
    pub hint: Option<String>,
}

pub struct State {
    pub settings: Settings,
    pub cfg: ScrcpyConfig,
    pub cfg_dirty_at: Option<f64>,
    pub mode: ThemeMode,
    pub accent: Color,
    pub lang: Lang,
    pub devices: DeviceSnapshot,
    pub syncing: bool,
    pub running: HashMap<String, String>,
    pub sharing: HashSet<String>,
    pub relay: bool,
    pub scrcpy: Tool,
    pub gn: Tool,
    pub drivers: Vec<(String, String)>,
    pub cameras: Vec<(String, String)>,
    pub log: Vec<LogEntry>,
    pub log_version: u64,
    pub log_small: LogView,
    pub log_big: LogView,
    pub menu: Option<Menu>,
    pub modal: Option<Modal>,
    pub modal_open: bool,
    pub pop: bool,
    pub toasts: Vec<Toast>,
    pub dirty_restart: bool,
    pub wifi_result: Option<WifiResult>,
    pub wifi_busy: bool,
    /// Commands sent from the console, oldest first, and where the arrow keys are in them.
    pub term_history: Vec<String>,
    pub term_pos: Option<usize>,
    pub term_draft: String,
    /// The discovered device the pairing dialog is about, by mDNS name.
    pub pair_name: String,
    pub pair_poll_at: f64,
    pub digit_fields: HashSet<Id>,
    pub dialog_open: bool,
    pub hotkeys: [bool; 3],
    #[cfg(feature = "demo")]
    pub demo: bool,
}

pub struct App {
    pub ui: Ui,
    pub r: Renderer,
    pub engine: Engine,
    pub rt: tokio::runtime::Runtime,
    pub st: State,
    pub last_frame: f64,
    pub hwnd: isize,
    pub bg: Color,
}

static SETTINGS_PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub fn prefs_path() -> std::path::PathBuf {
    SETTINGS_PATH.get_or_init(SettingsStore::default_path).with_file_name("ui.conf")
}

/// Demo runs keep their own settings so that they never touch the real ones.
#[cfg(feature = "demo")]
fn demo_settings() -> Option<std::path::PathBuf> {
    std::env::var("SCRCPYGUI_DEMO").ok()?;
    let dir = std::env::temp_dir().join("scrcpygui-demo");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_file_name("ui.conf"));
    Some(path)
}

/// The saved window position, if any.
pub fn load_window() -> Option<String> {
    #[cfg(feature = "demo")]
    if std::env::var("SCRCPYGUI_DEMO").is_ok() {
        return None;
    }
    let text = std::fs::read_to_string(prefs_path()).ok()?;
    text.lines().find_map(|l| l.strip_prefix("window=")).map(|v| v.trim().to_string())
}

fn load_prefs() -> (ThemeMode, Color, Lang) {
    let mut mode = ThemeMode::Auto;
    let mut accent = Color::rgb(DEFAULT_ACCENT);
    let mut lang = None;
    if let Ok(text) = std::fs::read_to_string(prefs_path()) {
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "theme" => {
                    mode = match v.trim() {
                        "light" => ThemeMode::Light,
                        "dark" => ThemeMode::Dark,
                        _ => ThemeMode::Auto,
                    }
                }
                "accent" => {
                    if let Ok(n) = u32::from_str_radix(v.trim().trim_start_matches('#'), 16) {
                        accent = Color::rgb(n);
                    }
                }
                "lang" => lang = Some(if v.trim() == "fr" { Lang::Fr } else { Lang::En }),
                _ => {}
            }
        }
    }
    let lang = lang.unwrap_or_else(system_lang);
    (mode, accent, lang)
}

fn system_lang() -> Lang {
    if crate::sysdark::is_french() {
        Lang::Fr
    } else {
        Lang::En
    }
}

pub fn system_is_dark() -> bool {
    crate::sysdark::is_dark()
}

impl App {
    pub fn new(hwnd: isize, canvas: crate::gfx::Canvas, scale: f32) -> App {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build().expect("runtime");
        #[cfg(feature = "demo")]
        let settings_path = demo_settings();
        #[cfg(not(feature = "demo"))]
        let settings_path: Option<std::path::PathBuf> = None;
        if let Some(p) = &settings_path {
            let _ = SETTINGS_PATH.set(p.clone());
        }
        let engine = {
            let _g = rt.enter();
            let e = Engine::new(EngineOptions { settings_path }, |ev| bridge::send(Msg::Event(ev)));
            e.start_monitoring();
            e
        };
        let settings = engine.settings();
        let (mode, accent, lang) = load_prefs();
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::Auto => system_is_dark(),
        };
        let pal = Palette::new(dark, accent);
        let mut text = Text::new("Segoe UI");
        text.scale = scale;
        text.warm(&crate::ui::ALL_FONTS);
        text.warm(&[crate::view::F14S]);
        let mut ui = Ui::new(text, pal);
        ui.lang = lang;
        let devices = engine.devices();
        let mut cfg = settings.config.clone();
        let first_launch = !prefs_path().exists();
        if first_launch {
            cfg.bitrate = Some(FIRST_BITRATE);
        }
        let st = State {
            settings,
            cfg,
            cfg_dirty_at: first_launch.then_some(0.0),
            mode,
            accent,
            lang,
            devices,
            syncing: false,
            running: HashMap::new(),
            sharing: HashSet::new(),
            relay: false,
            scrcpy: Tool { found: false, version: String::new(), latest: None, downloading: false, pct: 0, checked: false },
            gn: Tool { found: false, version: String::new(), latest: None, downloading: false, pct: 0, checked: false },
            drivers: Vec::new(),
            cameras: Vec::new(),
            log: Vec::new(),
            log_version: 0,
            log_small: LogView { stick: true, ..Default::default() },
            log_big: LogView { stick: true, ..Default::default() },
            menu: None,
            modal: None,
            modal_open: false,
            pop: false,
            toasts: Vec::new(),
            dirty_restart: false,
            wifi_result: None,
            wifi_busy: false,
            term_history: Vec::new(),
            term_pos: None,
            term_draft: String::new(),
            pair_name: String::new(),
            pair_poll_at: 0.0,
            digit_fields: HashSet::new(),
            dialog_open: false,
            hotkeys: [false; 3],
            #[cfg(feature = "demo")]
            demo: false,
        };
        let r = Renderer::new(canvas, scale);
        let mut app = App { ui, r, engine, rt, st, last_frame: platform::now_ms_f(), hwnd, bg: Color::rgb(0) };
        app.bg = app.ui.pal.win;
        app.after_launch();
        app
    }

    fn after_launch(&mut self) {
        #[cfg(windows)]
        {
            scrcpy_engine::grab::register(self.engine.scrcpy_state().clone());
        }
        self.st.hotkeys = platform::register_hotkeys(self.hwnd);
        self.check_tools();
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let _ = e.refresh_until_settled().await;
        });
        self.apply_frame_style();
    }

    pub fn check_tools(&mut self) {
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let status = e.check_scrcpy().await;
            let found = status.tool.found;
            let path = e.settings().config.scrcpy_path;
            bridge::send(Msg::Scrcpy(status));
            if found {
                let info = scrcpy_engine::check_scrcpy_update(path).await;
                bridge::send(Msg::Update(info));
            }
            let g = e.check_gnirehtet().await;
            bridge::send(Msg::Gnirehtet(g));
        });
    }

    pub fn apply_frame_style(&mut self) {
        let p = self.ui.pal;
        platform::style_frame(self.hwnd, p.dark, p.bar.hex(), p.text.hex());
    }

    pub fn rebuild_palette(&mut self) {
        let dark = match self.st.mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::Auto => system_is_dark(),
        };
        self.ui.pal = Palette::new(dark, self.st.accent);
        self.bg = self.ui.pal.win;
        self.apply_frame_style();
        self.r.force_full();
    }

    pub fn save_prefs(&self) {
        let theme = match self.st.mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::Auto => "auto",
        };
        let lang = if self.st.lang == Lang::Fr { "fr" } else { "en" };
        let text = format!("theme={}\naccent={:06x}\nlang={}\nwindow={}\n", theme, self.st.accent.hex(), lang, platform::final_placement(self.hwnd));
        if let Some(dir) = prefs_path().parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(prefs_path(), text);
    }

    pub fn toast(&mut self, icon: Icon, text: &str) {
        let now = self.ui.now;
        self.st.toasts.push(Toast { text: text.to_string(), icon, born: now });
        if self.st.toasts.len() > 4 {
            self.st.toasts.remove(0);
        }
    }

    pub fn log_line(&mut self, s: &str) {
        for line in s.split('\n') {
            let line = line.trim_end_matches('\r');
            let entry = if let Some(rest) = line.strip_prefix('[') {
                if let Some((tag, text)) = rest.split_once(']') {
                    let kind = match tag {
                        "SYSTEM" => Some(LogKind::Sys),
                        "ADB" => Some(LogKind::Adb),
                        "ADB ERROR" => Some(LogKind::AdbErr),
                        "GNIREHTET" => Some(LogKind::Gn),
                        "SCRCPY" => Some(LogKind::Plain),
                        _ => None,
                    };
                    kind.map(|k| LogEntry { kind: k, tag: format!("[{}]", tag), text: text.trim_start().to_string() })
                } else {
                    None
                }
            } else {
                None
            };
            let entry = entry.unwrap_or_else(|| {
                if line.starts_with("> ") {
                    LogEntry { kind: LogKind::Cmd, tag: String::new(), text: line.to_string() }
                } else {
                    LogEntry { kind: LogKind::Plain, tag: String::new(), text: line.to_string() }
                }
            });
            self.st.log.push(entry);
        }
        if self.st.log.len() > 400 {
            let n = self.st.log.len() - 400;
            self.st.log.drain(..n);
        }
        self.st.log_version += 1;
    }

    pub fn flush_cfg(&mut self) {
        if self.st.cfg_dirty_at.is_some() {
            let cfg = self.st.cfg.clone();
            let _ = self.engine.update_settings(|s| s.config = cfg);
            self.st.cfg_dirty_at = None;
        }
    }

    pub fn cfg_changed(&mut self) {
        self.st.cfg_dirty_at = Some(self.ui.now);
        if self.running_selected() {
            self.st.dirty_restart = true;
        }
    }

    pub fn running_selected(&self) -> bool {
        self.st.devices.active.as_ref().is_some_and(|a| self.st.running.contains_key(a))
    }

    pub fn start_session(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        self.flush_cfg();
        let mode = self.st.cfg.session_mode.clone();
        self.st.running.insert(dev.clone(), mode);
        self.st.dirty_restart = false;
        let e = self.engine.clone();
        self.rt.spawn(async move {
            if let Err(m) = e.start_session(&dev).await {
                bridge::send(Msg::Failed(m));
            }
        });
    }

    pub fn stop_session(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let _ = e.stop_scrcpy(dev).await;
        });
    }

    pub fn select_device(&mut self, serial: String) {
        self.st.dirty_restart = false;
        #[cfg(feature = "demo")]
        if self.st.demo {
            self.st.devices.active = Some(serial);
            return;
        }
        self.engine.select_device(Some(serial));
        self.st.devices = self.engine.devices();
        if self.st.cfg.session_mode == "camera" {
            self.load_cameras();
        }
    }

    pub fn load_cameras(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let r = e.list_cameras(&dev).await;
            bridge::send(Msg::Cameras(r));
        });
    }

    pub fn toggle_sharing(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        let path = self.st.cfg.scrcpy_path.clone();
        let e = self.engine.clone();
        if self.st.sharing.contains(&dev) {
            self.rt.spawn(async move {
                let _ = e.stop_reverse_tethering(dev, path).await;
            });
        } else {
            self.rt.spawn(async move {
                match e.start_reverse_tethering(dev, path).await {
                    Ok(o) if !o.success && !o.message.is_empty() => bridge::send(Msg::Failed(o.message)),
                    Err(m) => bridge::send(Msg::Failed(m)),
                    _ => {}
                }
            });
        }
    }

    pub fn download(&mut self, kind: DownloadKind) {
        let e = self.engine.clone();
        match kind {
            DownloadKind::Scrcpy => {
                if self.st.scrcpy.downloading {
                    return;
                }
                self.st.scrcpy.downloading = true;
                self.st.scrcpy.pct = 0;
                self.rt.spawn(async move {
                    let r = e.download_scrcpy().await;
                    bridge::send(Msg::Download(DownloadKind::Scrcpy, r.is_ok()));
                    if let Err(m) = r {
                        bridge::send(Msg::Failed(m));
                    }
                });
            }
            DownloadKind::Gnirehtet => {
                if self.st.gn.downloading {
                    return;
                }
                self.st.gn.downloading = true;
                self.st.gn.pct = 0;
                self.rt.spawn(async move {
                    let r = e.download_gnirehtet().await;
                    bridge::send(Msg::Download(DownloadKind::Gnirehtet, r.is_ok()));
                    if let Err(m) = r {
                        bridge::send(Msg::Failed(m));
                    }
                });
            }
        }
    }

    pub fn connect(&mut self, addr: String) {
        let addr = addr.trim().to_string();
        if addr.is_empty() || self.st.wifi_busy {
            return;
        }
        self.st.wifi_busy = true;
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let r = e.connect_device(&addr).await;
            bridge::send(Msg::Connect(addr, r));
        });
    }

    pub fn pair(&mut self, addr: String, code: String) {
        let (addr, code) = (addr.trim().to_string(), code.trim().to_string());
        if addr.is_empty() || code.is_empty() || self.st.wifi_busy {
            return;
        }
        self.st.wifi_busy = true;
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let r = e.pair_device(&addr, &code).await;
            bridge::send(Msg::Pair(addr, r));
        });
    }

    pub fn run_terminal(&mut self, cmd: String) {
        if cmd.trim().is_empty() {
            return;
        }
        let e = self.engine.clone();
        self.rt.spawn(async move {
            if let Err(m) = e.run_terminal(&cmd).await {
                bridge::send(Msg::Failed(m));
            }
        });
    }

    pub fn pick_folder(&mut self, what: Pick) {
        if self.st.dialog_open {
            return;
        }
        self.st.dialog_open = true;
        std::thread::spawn(move || {
            let r = platform::pick_folder();
            bridge::send(Msg::PickedFolder(what, r));
        });
    }

    pub fn pick_file(&mut self, what: Pick) {
        if self.st.dialog_open {
            return;
        }
        self.st.dialog_open = true;
        let (name, pat) = if what == Pick::InstallApk { ("APK", "*.apk") } else { ("All files", "*.*") };
        std::thread::spawn(move || {
            let r = platform::pick_file(name, pat);
            bridge::send(Msg::PickedFile(what, r));
        });
    }

    pub fn open_modal(&mut self, m: Modal) {
        self.st.menu = None;
        self.st.pop = false;
        self.st.modal = Some(m);
        self.st.modal_open = true;
        if matches!(m, Modal::Wifi | Modal::Pair) {
            self.st.wifi_result = None;
        }
    }

    /// Devices advertising wireless debugging that are not connected yet, once each,
    /// preferring the record that says the pairing screen is open.
    pub fn discovered(&self) -> Vec<MdnsService> {
        let serials: Vec<&String> = self.st.devices.devices.iter().map(|d| &d.serial).collect();
        let mut out: Vec<MdnsService> = Vec::new();
        for s in &self.st.devices.discovered {
            if serials.iter().any(|d| **d == s.address || d.contains(&s.name)) {
                continue;
            }
            match out.iter_mut().find(|o| o.name == s.name) {
                Some(o) if s.service.contains("pairing") => *o = s.clone(),
                Some(_) => {}
                None => out.push(s.clone()),
            }
        }
        out
    }

    pub fn open_pair(&mut self, name: &str) {
        self.st.pair_name = name.to_string();
        self.st.pair_poll_at = 0.0;
        self.open_modal(Modal::Pair);
    }

    pub fn close_modal(&mut self) {
        self.st.modal_open = false;
        self.st.menu = None;
        self.ui.focus = None;
    }

    pub fn process_msgs(&mut self) -> bool {
        let msgs = bridge::take();
        let any = !msgs.is_empty();
        for m in msgs {
            self.on_msg(m);
        }
        any
    }

    /// Builds and paints one frame; returns the pixel region to present.
    pub fn frame(&mut self, now: f64) -> Option<crate::gfx::IRect> {
        let dt = ((now - self.last_frame) / 1000.0).clamp(0.0, 0.05) as f32;
        self.last_frame = now;
        self.build(now, dt);
        let scene = std::mem::replace(&mut self.ui.sc, crate::scene::Scene::new(RectF::default()));
        self.r.render(scene, &mut self.ui.text, self.bg)
    }

    fn on_msg(&mut self, m: Msg) {
        match m {
            Msg::Event(ev) => self.on_event(ev),
            Msg::Connect(addr, r) => {
                self.st.wifi_busy = false;
                self.st.wifi_result = Some(match r {
                    Ok(c) if c.outcome.success => WifiResult { ok: true, msg: self.ui.tr(S::ConnectedTo).replace("{a}", &addr), hint: None },
                    Ok(c) => WifiResult {
                        ok: false,
                        msg: self.ui.tr(S::FailedTo).replace("{a}", &addr),
                        hint: c.stale_port_hint.then(|| self.ui.tr(S::StalePort).to_string()),
                    },
                    Err(e) => WifiResult { ok: false, msg: e, hint: None },
                });
            }
            Msg::Pair(addr, r) => {
                self.st.wifi_busy = false;
                self.st.wifi_result = Some(match r {
                    Ok(p) if p.outcome.success => {
                        let msg = self.ui.tr(S::Paired).replace("{a}", &addr);
                        if self.st.modal == Some(Modal::Pair) {
                            self.close_modal();
                            self.toast(Icon::Check, &msg);
                        }
                        WifiResult { ok: true, msg, hint: None }
                    }
                    Ok(_) => WifiResult { ok: false, msg: self.ui.tr(S::PairFail).to_string(), hint: None },
                    Err(e) => WifiResult { ok: false, msg: e, hint: None },
                });
            }
            Msg::Scrcpy(_) | Msg::Gnirehtet(_) | Msg::Update(_) if self.is_demo() => {}
            Msg::Scrcpy(s) => {
                self.st.scrcpy.found = s.tool.found;
                self.st.scrcpy.checked = true;
                if s.tool.found {
                    self.st.scrcpy.version = scrcpy_engine::get_local_scrcpy_version(self.st.cfg.scrcpy_path.clone()).unwrap_or_default();
                }
                if let Some(d) = s.render_drivers {
                    self.st.drivers = d.supported_drivers.iter().map(|x| (x.id.clone(), x.label.clone())).collect();
                }
            }
            Msg::Gnirehtet(t) => {
                self.st.gn.found = t.found;
                self.st.gn.checked = true;
            }
            Msg::Update(u) => {
                self.st.scrcpy.latest = if u.update_available { u.latest_version } else { None };
                if let Some(v) = u.local_version {
                    self.st.scrcpy.version = v;
                }
            }
            Msg::Cameras(r) => {
                if let Ok(c) = r {
                    self.st.cameras = c.into_iter().map(|x| (x.id, x.name)).collect();
                }
            }
            Msg::PickedFolder(what, path) => {
                self.st.dialog_open = false;
                if let Some(p) = path {
                    match what {
                        Pick::RecordFolder => {
                            self.st.cfg.record_path = Some(p.clone());
                            self.ui.set_field(hid("recpath", 0), &p);
                            self.cfg_changed();
                        }
                        Pick::ToolsFolder => {
                            self.st.cfg.scrcpy_path = Some(p.clone());
                            self.ui.set_field(hid("toolspath", 0), &p);
                            self.cfg_changed();
                            self.flush_cfg();
                            self.check_tools();
                        }
                        _ => {}
                    }
                }
            }
            Msg::PickedFile(what, path) => {
                self.st.dialog_open = false;
                if let (Some(p), Some(dev)) = (path, self.st.devices.active.clone()) {
                    let cp = self.st.cfg.scrcpy_path.clone();
                    self.rt.spawn(async move {
                        let r = if what == Pick::InstallApk { scrcpy_engine::install_apk(dev, p, cp).await } else { scrcpy_engine::push_file(dev, p, cp).await };
                        match r {
                            Ok(o) => bridge::send(Msg::Outcome(what, o.success, o.message)),
                            Err(m) => bridge::send(Msg::Failed(m)),
                        }
                    });
                }
            }
            Msg::Outcome(what, ok, text) => {
                if what == Pick::KillAdb {
                    self.toast(Icon::Sync, self.ui.tr(S::TAdb));
                } else if ok {
                    let s = if what == Pick::InstallApk { S::TInstalled } else { S::TSent };
                    self.toast(Icon::Check, self.ui.tr(s));
                } else {
                    self.toast(Icon::Alert, &text);
                }
            }
            Msg::Saved(r) => match r {
                Ok(_) => self.toast(Icon::Download, self.ui.tr(S::TSaved)),
                Err(m) => self.toast(Icon::Alert, &m),
            },
            Msg::Failed(text) => {
                let line = format!("[SYSTEM] {}", text);
                self.log_line(&line);
                self.toast(Icon::Alert, &text);
            }
            Msg::Download(kind, ok) => {
                match kind {
                    DownloadKind::Scrcpy => self.st.scrcpy.downloading = false,
                    DownloadKind::Gnirehtet => self.st.gn.downloading = false,
                }
                if ok {
                    self.check_tools();
                }
            }
        }
    }

    fn on_event(&mut self, ev: Event) {
        match ev {
            Event::Log(s) => self.log_line(&s),
            Event::SessionStatus { device, running } => {
                if running {
                    let mode = self.st.cfg.session_mode.clone();
                    self.st.running.entry(device).or_insert(mode);
                } else {
                    self.st.running.remove(&device);
                    if self.st.devices.active.as_deref() == Some(device.as_str()) {
                        self.st.dirty_restart = false;
                    }
                }
            }
            Event::WindowPos { .. } => {}
            Event::Download { component, stage } => {
                let t = if component == Component::Scrcpy { &mut self.st.scrcpy } else { &mut self.st.gn };
                match stage {
                    DownloadStage::Fetching { .. } => {
                        t.downloading = true;
                    }
                    DownloadStage::Extracting => {}
                    DownloadStage::Complete { .. } => {
                        t.downloading = false;
                        t.pct = 100;
                    }
                }
            }
            Event::DownloadProgress { component, percent } => {
                let t = if component == Component::Scrcpy { &mut self.st.scrcpy } else { &mut self.st.gn };
                t.pct = percent;
            }
            Event::InternetSharing { device, active } => {
                if active {
                    self.st.sharing.insert(device);
                    self.st.relay = true;
                    self.toast(Icon::Globe, self.ui.tr(S::TEnabled));
                } else {
                    self.st.sharing.remove(&device);
                    self.st.relay = !self.st.sharing.is_empty();
                    self.toast(Icon::Globe, self.ui.tr(S::TDisabled));
                }
            }
            Event::RelayDown => {
                self.st.sharing.clear();
                self.st.relay = false;
            }
            Event::DevicesChanged(snap) => {
                let stale = snap.active.as_ref().is_none_or(|a| !snap.devices.iter().any(|d| &d.serial == a));
                let first = snap.devices.first().map(|d| d.serial.clone());
                self.st.devices = snap;
                if let (true, Some(serial)) = (stale, first) {
                    self.select_device(serial);
                }
            }
            Event::DeviceAdded { .. } | Event::DeviceRemoved { .. } => {}
            Event::DevicesSyncing(b) => self.st.syncing = b,
            Event::SettingsChanged(s) => {
                if self.st.cfg_dirty_at.is_none() {
                    self.st.cfg = s.config.clone();
                }
                self.st.settings = *s;
            }
        }
    }

    pub fn on_hotkey(&mut self, id: i32) {
        match id {
            platform::HK_SHOT => self.engine.screenshot_active(),
            platform::HK_CENTER => self.engine.recenter_active(),
            #[cfg(windows)]
            platform::HK_DRAG => scrcpy_engine::grab::toggle(),
            _ => {}
        }
    }

    pub fn handle_inputs(&mut self, ins: Vec<Input>, now: f64) {
        for i in ins {
            match i {
                Input::Move(x, y) => {
                    self.ui.mouse = (x, y);
                    self.ui.mouse_in = true;
                }
                Input::Down(x, y) => {
                    self.ui.mouse = (x, y);
                    self.ui.mouse_in = true;
                    self.ui.down = true;
                    self.ui.edge_down = true;
                    self.build(now, 0.0);
                }
                Input::Up(x, y) => {
                    self.ui.mouse = (x, y);
                    self.ui.down = false;
                    self.ui.edge_up = true;
                    self.build(now, 0.0);
                }
                Input::Wheel(d, x, y) => {
                    self.ui.mouse = (x, y);
                    self.ui.wheel += d;
                    self.build(now, 0.0);
                }
                Input::Leave => {
                    self.ui.mouse_in = false;
                }
                Input::Key(vk, ctrl, shift) => {
                    self.on_key(vk, ctrl, shift);
                    self.build(now, 0.0);
                }
                Input::Char(c) => {
                    let d = self.st.digit_fields.clone();
                    self.ui.on_char(c, &d);
                    self.build(now, 0.0);
                }
                Input::Focus(f) => {
                    self.ui.window_focused = f;
                }
                Input::Hotkey(id) => self.on_hotkey(id),
                Input::Resized | Input::Dpi | Input::Wake => {}
            }
        }
    }

    fn on_key(&mut self, vk: u32, ctrl: bool, shift: bool) {
        use crate::win32::VK_ESCAPE;
        if vk == VK_ESCAPE {
            if self.st.menu.is_some() {
                self.st.menu = None;
            } else if self.st.pop {
                self.st.pop = false;
            } else if self.st.modal_open {
                self.close_modal();
            } else {
                self.ui.focus = None;
            }
            return;
        }
        if let Some(menu) = &mut self.st.menu {
            use crate::win32::{VK_DOWN, VK_RETURN, VK_UP};
            let n = menu.items.len();
            match vk {
                VK_DOWN => menu.hot = (menu.hot + 1).min(n.saturating_sub(1)),
                VK_UP => menu.hot = menu.hot.saturating_sub(1),
                VK_RETURN => {
                    let (t, v) = (menu.target, menu.items.get(menu.hot).map(|i| i.0.clone()));
                    if let Some(v) = v {
                        self.apply_menu(t, &v);
                    }
                    self.st.menu = None;
                }
                _ => {}
            }
            return;
        }
        if matches!(vk, crate::win32::VK_UP | crate::win32::VK_DOWN) && self.ui.focus.is_some_and(|f| f == hid("term", 0) || f == hid("term2", 0)) {
            self.browse_history(vk == crate::win32::VK_UP);
            return;
        }
        let d = self.st.digit_fields.clone();
        self.ui.on_key(vk, ctrl, shift, &d);
    }

    /// Up and Down in the console: step through the commands already sent.
    fn browse_history(&mut self, older: bool) {
        let Some(id) = self.ui.focus else { return };
        let n = self.st.term_history.len();
        let shown = self.st.term_pos.and_then(|p| self.st.term_history.get(p));
        let pos = if shown.is_some_and(|c| c == self.ui.field_text(id)) { self.st.term_pos } else { None };
        let next = match (pos, older) {
            (None, true) if n > 0 => {
                self.st.term_draft = self.ui.field_text(id).to_string();
                Some(n - 1)
            }
            (Some(p), true) => Some(p.saturating_sub(1)),
            (Some(p), false) if p + 1 < n => Some(p + 1),
            _ => None,
        };
        if pos.is_none() && (!older || n == 0) {
            return;
        }
        self.st.term_pos = next;
        let text = match next {
            Some(p) => self.st.term_history[p].clone(),
            None => std::mem::take(&mut self.st.term_draft),
        };
        self.ui.set_field(id, &text);
    }

    /// Remembers a command the user just sent from the console.
    pub fn remember_command(&mut self, cmd: &str) {
        if self.st.term_history.last().map(String::as_str) != Some(cmd) {
            self.st.term_history.push(cmd.to_string());
            if self.st.term_history.len() > 100 {
                self.st.term_history.remove(0);
            }
        }
        self.st.term_pos = None;
        self.st.term_draft.clear();
    }

    /// Applies the settings that wait for the debounce, and expires toasts.
    pub fn housekeeping(&mut self, now: f64) {
        if let Some(t) = self.st.cfg_dirty_at {
            if now - t > 250.0 {
                self.flush_cfg();
            }
        }
        self.st.toasts.retain(|t| now - t.born < 3200.0);
    }

    fn is_demo(&self) -> bool {
        #[cfg(feature = "demo")]
        {
            self.st.demo
        }
        #[cfg(not(feature = "demo"))]
        {
            false
        }
    }

    pub fn field_default(&mut self, id: Id, text: &str) {
        self.ui.fields.entry(id).or_insert_with(|| FieldState::with(text));
    }
}
