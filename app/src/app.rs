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
/// How long a change waits for the next one before the settings are written.
const SAVE_DELAY: f64 = 250.0;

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
    VdPreset,
    Lang,
}

pub struct Menu {
    pub target: MenuTarget,
    pub anchor: RectF,
    pub items: Vec<(String, String)>,
    pub selected: Option<usize>,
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
    /// Whether the latest release is known, so that "up to date" is only said when it is true.
    pub compared: bool,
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
    /// A scrcpy process ended on an error, not yet reported.
    pub exit_error: bool,
    pub relay: bool,
    /// Devices whose sharing is being switched on or off right now.
    pub sharing_busy: HashSet<String>,
    pub scrcpy: Tool,
    pub gn: Tool,
    pub drivers: Vec<(String, String)>,
    pub cameras: Vec<(String, String)>,
    pub cameras_loading: bool,
    /// The folder recordings go to when none is chosen.
    pub videos_dir: String,
    pub side_scroll: f32,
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
    /// Where the pairing in progress is headed, once its record is gone from the network.
    pub pair_address: String,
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
        let first_launch = !prefs_path().exists() && !SETTINGS_PATH.get().is_some_and(|p| p.exists());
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
            exit_error: false,
            relay: false,
            sharing_busy: HashSet::new(),
            scrcpy: Tool { found: false, version: String::new(), latest: None, downloading: false, pct: 0, checked: false, compared: false },
            gn: Tool { found: false, version: String::new(), latest: None, downloading: false, pct: 0, checked: false, compared: false },
            drivers: Vec::new(),
            cameras: Vec::new(),
            cameras_loading: false,
            videos_dir: rt.block_on(scrcpy_engine::get_videos_dir()).unwrap_or_default(),
            side_scroll: 0.0,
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
            pair_address: String::new(),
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
        if first_launch {
            app.save_prefs();
        }
        app
    }

    fn after_launch(&mut self) {
        #[cfg(windows)]
        {
            scrcpy_engine::grab::register(self.engine.scrcpy_state().clone());
        }
        self.st.hotkeys = platform::register_hotkeys(self.hwnd);
        self.check_tools();
        self.settle_devices();
        self.apply_frame_style();
    }

    /// Looks for devices until the list stops moving, for the moments adb has just (re)started.
    fn settle_devices(&self) {
        let e = self.engine.clone();
        self.rt.spawn(async move {
            // The background scan keeps trying, so a failure here needs no report.
            let _ = e.refresh_until_settled().await;
        });
    }

    pub fn refresh_devices(&self) {
        let e = self.engine.clone();
        self.rt.spawn(async move {
            bridge::send(Msg::Refreshed(e.refresh_devices().await));
        });
    }

    pub fn check_tools(&mut self) {
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let status = e.check_scrcpy().await;
            let found = status.tool.found;
            let path = e.settings().config.scrcpy_path;
            bridge::send(Msg::Scrcpy(status, scrcpy_engine::get_local_scrcpy_version(path.clone())));
            if found {
                let info = scrcpy_engine::check_scrcpy_update(path).await;
                bridge::send(Msg::Update(info));
            }
        });
        let e = self.engine.clone();
        self.rt.spawn(async move {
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
            let path_changed = self.engine.settings().config.scrcpy_path != cfg.scrcpy_path;
            self.st.cfg_dirty_at = None;
            if let Err(m) = self.engine.update_settings(|s| s.config = cfg) {
                self.report(&m);
            }
            if path_changed {
                self.check_tools();
            }
        }
    }

    /// Tells the user about a failure, in the log and on screen.
    fn report(&mut self, text: &str) {
        self.log_line(&format!("[SYSTEM] {}", text));
        self.toast(Icon::Alert, text);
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
        let mode = self.st.cfg.session_mode.clone();
        // The first side shown as selected must be the one filmed.
        if mode == "camera" && self.st.cfg.camera_facing.is_none() {
            self.st.cfg.camera_facing = Some("back".into());
            self.cfg_changed();
        }
        self.flush_cfg();
        self.st.running.insert(dev.clone(), mode);
        self.st.dirty_restart = false;
        let mut cfg = self.engine.settings().session_config(&dev);
        if cfg.session_mode == "camera" {
            // Nothing is controlled through a camera, and scrcpy refuses to start with some of
            // these. It also takes a size or an aspect, never both, and the engine gives the size.
            (cfg.hid_keyboard, cfg.hid_mouse, cfg.disable_mouse_hover, cfg.camera_ar) = (None, None, None, None);
        }
        let e = self.engine.clone();
        self.rt.spawn(async move {
            if let Err(m) = e.run_scrcpy(cfg).await {
                bridge::send(Msg::StartFailed(dev, m));
            }
        });
    }

    pub fn stop_session(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        let e = self.engine.clone();
        self.rt.spawn(async move {
            if let Err(m) = e.stop_scrcpy(dev).await {
                bridge::send(Msg::Failed(m));
            }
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
        self.set_devices(self.engine.devices());
    }

    /// Takes a new device list, and forgets what belonged to the device that was selected.
    fn set_devices(&mut self, mut snap: DeviceSnapshot) {
        // The engine keeps the choice of a device that left; nothing can be done on it meanwhile.
        if !snap.devices.iter().any(|d| Some(&d.serial) == snap.active.as_ref()) {
            snap.active = None;
        }
        let changed = snap.active != self.st.devices.active;
        self.st.devices = snap;
        if changed {
            self.st.cameras.clear();
            self.st.cameras_loading = false;
            if self.st.cfg.session_mode == "camera" {
                self.load_cameras();
            }
        }
    }

    pub fn load_cameras(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        if self.st.cameras_loading {
            return;
        }
        self.st.cameras_loading = true;
        let e = self.engine.clone();
        self.rt.spawn(async move {
            let r = e.list_cameras(&dev).await;
            bridge::send(Msg::Cameras(dev, r));
        });
    }

    pub fn toggle_sharing(&mut self) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        if !self.st.sharing_busy.insert(dev.clone()) {
            return;
        }
        let path = self.st.cfg.scrcpy_path.clone();
        let e = self.engine.clone();
        let stop = self.st.sharing.contains(&dev);
        self.rt.spawn(async move {
            let error = if stop {
                e.stop_reverse_tethering(dev.clone(), path).await.err()
            } else {
                match e.start_reverse_tethering(dev.clone(), path).await {
                    Ok(o) if !o.success => Some(o.message),
                    Ok(_) => None,
                    Err(m) => Some(m),
                }
            };
            bridge::send(Msg::SharingSwitched(dev, error));
        });
    }

    pub fn restart_adb(&mut self) {
        let path = self.st.cfg.scrcpy_path.clone();
        let e = self.engine.clone();
        self.rt.spawn(async move {
            bridge::send(Msg::AdbRestarted(e.kill_adb(path).await));
        });
    }

    /// Sends files to a device, or installs them, one after the other.
    fn send_files(&mut self, dev: String, files: Vec<(Pick, String)>) {
        for (what, path) in &files {
            let doing = if *what == Pick::InstallApk { S::LogInstalling } else { S::TSending };
            let line = format!("[SYSTEM] {}", self.ui.tr(doing).replace("{a}", path));
            self.log_line(&line);
        }
        let first = files.first().map(|(_, p)| file_name(p)).unwrap_or_default();
        self.toast(Icon::Upload, &self.ui.tr(S::TSending).replace("{a}", &first));
        let tools = self.st.cfg.scrcpy_path.clone();
        self.rt.spawn(async move {
            for (what, path) in files {
                let name = file_name(&path);
                let r = if what == Pick::InstallApk {
                    scrcpy_engine::install_apk(dev.clone(), path, tools.clone()).await
                } else {
                    scrcpy_engine::push_file(dev.clone(), path, tools.clone()).await
                };
                bridge::send(Msg::FileDone(what, name, r));
            }
        });
    }

    /// Hands the borderless mirror window to the mouse. The engine only grabs the window in
    /// front, so a click on our own button has to bring the mirror there first.
    pub fn grab_window(&mut self) {
        #[cfg(windows)]
        {
            let pid = self.st.devices.active.as_ref().and_then(|d| self.engine.scrcpy_state().processes.lock().ok()?.get(d)?.id());
            if pid.is_some_and(platform::focus_process_window) {
                scrcpy_engine::grab::toggle();
                self.toast(Icon::Move, self.ui.tr(S::TDrag));
            } else {
                self.toast(Icon::Alert, self.ui.tr(S::TNoWindow));
            }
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
        self.st.wifi_result = None;
        self.st.pair_address = addr.clone();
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
            match e.run_terminal(&cmd).await {
                Ok(o) if !o.success && o.stdout.trim().is_empty() && o.stderr.trim().is_empty() => bridge::send(Msg::CommandFailed),
                Ok(_) => {}
                Err(m) => bridge::send(Msg::Failed(m)),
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

    pub fn pick_files(&mut self, what: Pick) {
        let Some(dev) = self.st.devices.active.clone() else { return };
        if self.st.dialog_open {
            return;
        }
        self.st.dialog_open = true;
        let (name, pat) = if what == Pick::InstallApk { ("APK", "*.apk") } else { (self.ui.tr(S::AllFiles), "*.*") };
        std::thread::spawn(move || {
            let r = platform::pick_files(name, pat);
            bridge::send(Msg::PickedFiles(what, dev, r));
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

    /// Devices advertising wireless debugging, once each, preferring the record that says
    /// the pairing screen is open.
    pub fn discovered(&self) -> Vec<MdnsService> {
        let mut out: Vec<MdnsService> = Vec::new();
        for s in &self.st.devices.discovered {
            let s = MdnsService { name: device_name(&s.name).to_string(), ..s.clone() };
            if self.st.devices.devices.iter().any(|d| d.serial.contains(&s.name)) {
                continue;
            }
            match out.iter_mut().find(|o| o.name == s.name) {
                Some(o) if s.service.contains("pairing") => *o = s,
                Some(_) => {}
                None => out.push(s),
            }
        }
        out
    }

    pub fn open_pair(&mut self, name: &str) {
        self.st.pair_name = name.to_string();
        self.st.pair_poll_at = 0.0;
        self.ui.set_field(hid("pairmodalcode", 0), "");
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
                self.set_wifi_result(match r {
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
                let result = match r {
                    Ok(p) if p.outcome.success => WifiResult { ok: true, msg: self.ui.tr(S::Paired).replace("{a}", &addr), hint: None },
                    Ok(p) => WifiResult {
                        ok: false,
                        msg: self.ui.tr(S::PairFail).to_string(),
                        hint: p.protocol_fault.then(|| self.ui.tr(S::ProtocolFault).to_string()),
                    },
                    Err(e) => WifiResult { ok: false, msg: e, hint: None },
                };
                if result.ok {
                    self.ui.set_field(hid("paircode", 0), "");
                    if self.st.modal == Some(Modal::Pair) {
                        self.close_modal();
                    }
                }
                self.set_wifi_result(result);
            }
            Msg::Scrcpy(..) | Msg::Gnirehtet(_) | Msg::Update(_) if self.is_demo() => {}
            Msg::Scrcpy(s, version) => {
                self.st.scrcpy.found = s.tool.found;
                self.st.scrcpy.checked = true;
                self.st.scrcpy.version = version.unwrap_or_default();
                if let Some(d) = s.render_drivers {
                    self.st.drivers = d.supported_drivers.iter().map(|x| (x.id.clone(), x.label.clone())).collect();
                }
            }
            Msg::Gnirehtet(t) => {
                self.st.gn.found = t.found;
                self.st.gn.checked = true;
            }
            Msg::Update(u) => {
                self.st.scrcpy.compared = u.latest_version.is_some();
                self.st.scrcpy.latest = if u.update_available { u.latest_version } else { None };
                if let Some(v) = u.local_version {
                    self.st.scrcpy.version = v;
                }
            }
            Msg::Cameras(dev, r) => {
                if self.st.devices.active.as_deref() == Some(dev.as_str()) {
                    self.st.cameras_loading = false;
                    match r {
                        Ok(c) if c.is_empty() => self.report(self.ui.tr(S::NoCameras)),
                        Ok(c) => {
                            // A lens chosen on another device may not exist on this one.
                            if self.st.cfg.camera_id.as_ref().is_some_and(|id| !id.is_empty() && !c.iter().any(|x| &x.id == id)) {
                                self.st.cfg.camera_id = None;
                                self.cfg_changed();
                            }
                            self.st.cameras = c.into_iter().map(|x| (x.id, x.name)).collect();
                        }
                        Err(m) => self.report(&m),
                    }
                    if self.st.menu.as_ref().is_some_and(|m| m.target == MenuTarget::CameraId) {
                        self.fill_menu(MenuTarget::CameraId);
                    }
                }
            }
            Msg::SharingSwitched(dev, error) => {
                self.st.sharing_busy.remove(&dev);
                if let Some(m) = error {
                    self.report(&m);
                }
            }
            Msg::StartFailed(dev, m) => {
                self.st.running.remove(&dev);
                self.report(&m);
            }
            Msg::Refreshed(r) => match r {
                Ok(r) if r.added.is_empty() && r.removed.is_empty() => {
                    let line = format!("[SYSTEM] {}", self.ui.tr(S::LogFound).replace("{a}", &r.count.to_string()));
                    self.log_line(&line);
                }
                Ok(_) => {}
                Err(m) => self.report(&m),
            },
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
                        }
                        _ => {}
                    }
                }
            }
            Msg::PickedFiles(what, dev, paths) => {
                self.st.dialog_open = false;
                if !paths.is_empty() {
                    self.send_files(dev, paths.into_iter().map(|p| (what, p)).collect());
                }
            }
            Msg::FileDone(what, name, r) => {
                let (ok, text) = match r {
                    Ok(o) => (o.success, o.message),
                    Err(m) => (false, m),
                };
                self.log_line(&format!("[ADB] {}: {}", name, text));
                let (icon, s) = match (ok, what == Pick::InstallApk) {
                    (true, true) => (Icon::Check, S::TInstalled),
                    (true, false) => (Icon::Check, S::TSent),
                    (false, true) => (Icon::Alert, S::TInstallFailed),
                    (false, false) => (Icon::Alert, S::TSendFailed),
                };
                self.toast(icon, &self.ui.tr(s).replace("{a}", &name));
            }
            Msg::AdbRestarted(r) => match r {
                Ok(o) if o.success => {
                    self.toast(Icon::Sync, self.ui.tr(S::TAdb));
                    self.settle_devices();
                }
                Ok(o) => self.report(&o.message),
                Err(m) => self.report(&m),
            },
            Msg::Saved(r) => match r {
                Ok(path) => {
                    self.log_line(&format!("[SYSTEM] {}: {}", self.ui.tr(S::TSaved), path));
                    self.toast(Icon::Download, self.ui.tr(S::TSaved));
                }
                Err(m) => self.toast(Icon::Alert, &m),
            },
            Msg::Failed(text) => self.report(&text),
            Msg::CommandFailed => self.log_line(&format!("[SYSTEM] {}", self.ui.tr(S::LogCommandFailed))),
            Msg::Download(kind, ok) => {
                match kind {
                    DownloadKind::Scrcpy => self.st.scrcpy.downloading = false,
                    DownloadKind::Gnirehtet => self.st.gn.downloading = false,
                }
                if ok {
                    // The download lands next to the application: a custom folder would keep hiding it.
                    let hides_it = |dir: &String| std::path::Path::new(dir).join("scrcpy.exe").is_file();
                    if kind == DownloadKind::Scrcpy && self.st.cfg.scrcpy_path.as_ref().is_some_and(hides_it) {
                        self.st.cfg.scrcpy_path = None;
                        self.ui.set_field(hid("toolspath", 0), "");
                        self.toast(Icon::Folder, self.ui.tr(S::TToolsReset));
                        self.cfg_changed();
                        self.flush_cfg();
                    } else {
                        self.check_tools();
                    }
                    if kind == DownloadKind::Scrcpy {
                        self.settle_devices();
                    }
                }
            }
        }
    }

    /// Shows how a connection or a pairing went: in its dialog, or as a toast once that is closed.
    fn set_wifi_result(&mut self, r: WifiResult) {
        self.st.wifi_busy = false;
        if !self.st.modal_open || !matches!(self.st.modal, Some(Modal::Wifi | Modal::Pair)) {
            self.toast(if r.ok { Icon::Check } else { Icon::Alert }, &r.msg);
        }
        self.st.wifi_result = Some(r);
    }

    fn on_event(&mut self, ev: Event) {
        match ev {
            Event::Log(s) => {
                self.log_line(&s);
                // The log is the only place the engine says how a screenshot or a session went.
                match s.as_str() {
                    "[SYSTEM] Screenshot copied to clipboard" => self.toast(Icon::Shot, self.ui.tr(S::TShot)),
                    "[SYSTEM] Screenshot failed" => self.toast(Icon::Alert, self.ui.tr(S::TShotFailed)),
                    l if l.starts_with("[SYSTEM] Scrcpy process exited") => self.st.exit_error = !l.ends_with("exit code: 0"),
                    // The engine tries again with another audio codec: the session goes on.
                    l if l.starts_with("[SYSTEM] Default audio codec failed") => self.st.exit_error = false,
                    _ => {}
                }
            }
            Event::SessionStatus { device, running } => {
                if running {
                    let mode = self.st.cfg.session_mode.clone();
                    self.st.running.entry(device).or_insert(mode);
                } else {
                    self.st.running.remove(&device);
                    if std::mem::take(&mut self.st.exit_error) {
                        self.toast(Icon::Alert, self.ui.tr(S::TExitError));
                    }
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
                self.toast(Icon::Alert, self.ui.tr(S::TDisabled));
            }
            // The payloads can be older than a choice made meanwhile: the engine has the last word.
            Event::DevicesChanged(_) => {
                self.set_devices(self.engine.devices());
                let first = self.st.devices.devices.first().map(|d| d.serial.clone());
                if let (None, Some(serial)) = (&self.st.devices.active, first) {
                    self.select_device(serial);
                }
            }
            Event::DeviceAdded { serial } => self.log_line(&format!("[SYSTEM] {}", self.ui.tr(S::LogAdded).replace("{a}", &serial))),
            Event::DeviceRemoved { serial } => self.log_line(&format!("[SYSTEM] {}", self.ui.tr(S::LogRemoved).replace("{a}", &serial))),
            Event::DevicesSyncing(b) => self.st.syncing = b,
            Event::SettingsChanged(_) => {
                self.st.settings = self.engine.settings();
                if self.st.cfg_dirty_at.is_none() {
                    self.st.cfg = self.st.settings.config.clone();
                }
            }
        }
    }

    pub fn on_hotkey(&mut self, id: i32) {
        match id {
            platform::HK_SHOT => self.screenshot(),
            platform::HK_CENTER => self.engine.recenter_active(),
            #[cfg(windows)]
            platform::HK_DRAG => scrcpy_engine::grab::toggle(),
            _ => {}
        }
    }

    pub fn screenshot(&self) {
        let e = self.engine.clone();
        self.rt.spawn_blocking(move || e.screenshot_active());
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
                Input::Files(paths) if paths.is_empty() => {}
                Input::Files(paths) => {
                    let what = |p: &str| if p.to_lowercase().ends_with(".apk") { Pick::InstallApk } else { Pick::PushFile };
                    match self.st.devices.active.clone() {
                        Some(dev) => self.send_files(dev, paths.into_iter().map(|p| (what(&p), p)).collect()),
                        None => self.toast(Icon::Alert, self.ui.tr(S::NoSelected)),
                    }
                }
                // A device leaving while it shares the connection must still be noticed.
                Input::Minimized(m) => self.engine.set_monitoring_paused(m && self.st.sharing.is_empty()),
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
            if now - t > SAVE_DELAY {
                self.flush_cfg();
            } else {
                self.ui.wake_at(t + SAVE_DELAY + 1.0);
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

/// The mDNS name without the " (2)" added when a device is announced again before its
/// previous record has expired.
fn device_name(name: &str) -> &str {
    match name.rsplit_once(" (") {
        Some((base, n)) if n.strip_suffix(')').is_some_and(|n| n.parse::<u32>().is_ok()) => base,
        _ => name,
    }
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).find(|p| !p.is_empty()).unwrap_or(path).to_string()
}

#[cfg(test)]
mod tests {
    use super::{device_name, file_name};

    #[test]
    fn a_device_announced_twice_keeps_one_name() {
        assert_eq!(device_name("adb-R58M70ZK3QX-aBcDeF (2)"), "adb-R58M70ZK3QX-aBcDeF");
        assert_eq!(device_name("adb-R58M70ZK3QX-aBcDeF"), "adb-R58M70ZK3QX-aBcDeF");
        assert_eq!(device_name("Living room (TV)"), "Living room (TV)");
    }

    #[test]
    fn a_path_is_shown_by_its_last_part() {
        assert_eq!(file_name("C:\\a\\one.apk"), "one.apk");
        assert_eq!(file_name("C:\\a\\folder\\"), "folder");
    }
}
