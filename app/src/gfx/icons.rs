//! The icon set: stroke drawings on a 24 unit grid, rasterised once per size.

use super::raster::{parse_path, rrect_poly, Accum};
use super::Mask;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Phone,
    Tv,
    Usb,
    Wifi,
    Play,
    Stop,
    Cast,
    Camera,
    Desktop,
    Volume,
    Video,
    Window,
    Sliders,
    Globe,
    Terminal,
    Upload,
    Package,
    Shot,
    Target,
    Move,
    Gear,
    Sun,
    Moon,
    Auto,
    Refresh,
    Chev,
    ChevUp,
    Check,
    X,
    Download,
    Folder,
    Record,
    Palette,
    Trash,
    Copy,
    Info,
    Alert,
    Zap,
    Link,
    Keyboard,
    Expand,
    Sync,
    Fullscreen,
    Home,
    Back,
    List,
    Power,
    Rotate,
    Clipboard,
    ScreenOff,
}

pub const ALL: &[Icon] = &[
    Icon::Phone,
    Icon::Tv,
    Icon::Usb,
    Icon::Wifi,
    Icon::Play,
    Icon::Stop,
    Icon::Cast,
    Icon::Camera,
    Icon::Desktop,
    Icon::Volume,
    Icon::Video,
    Icon::Window,
    Icon::Sliders,
    Icon::Globe,
    Icon::Terminal,
    Icon::Upload,
    Icon::Package,
    Icon::Shot,
    Icon::Target,
    Icon::Move,
    Icon::Gear,
    Icon::Sun,
    Icon::Moon,
    Icon::Auto,
    Icon::Refresh,
    Icon::Chev,
    Icon::ChevUp,
    Icon::Check,
    Icon::X,
    Icon::Download,
    Icon::Folder,
    Icon::Record,
    Icon::Palette,
    Icon::Trash,
    Icon::Copy,
    Icon::Info,
    Icon::Alert,
    Icon::Zap,
    Icon::Link,
    Icon::Keyboard,
    Icon::Expand,
    Icon::Sync,
    Icon::Fullscreen,
    Icon::Home,
    Icon::Back,
    Icon::List,
    Icon::Power,
    Icon::Rotate,
    Icon::Clipboard,
    Icon::ScreenOff,
];

/// `p` stroked path, `f` filled path, `r` stroked rounded rect, `R` filled rounded rect,
/// `c` stroked circle, `C` filled circle.
fn spec(i: Icon) -> &'static [(char, &'static str)] {
    use Icon::*;
    match i {
        Phone => &[('r', "7 2.5 10 19 2.5"), ('p', "M11 18.5h2")],
        Tv => &[('r', "3 4 18 12 2"), ('p', "M8 20h8M12 16v4")],
        Usb => &[('p', "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0V8zM12 17v4")],
        Wifi => &[('p', "M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.6 16a5 5 0 0 1 6.8 0"), ('C', "12 19.2 1.1")],
        Play => &[('f', "M7.5 4.8v14.4a.8.8 0 0 0 1.2.7l11-7.2a.8.8 0 0 0 0-1.4l-11-7.2a.8.8 0 0 0-1.2.7z")],
        Stop => &[('R', "6 6 12 12 2.5")],
        Cast => &[('p', "M3 8V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6M3 12a9 9 0 0 1 9 9M3 16a5 5 0 0 1 5 5"), ('C', "3.6 20.4 1")],
        Camera => &[('p', "M4 8h3l1.6-2.5h6.8L17 8h3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1z"), ('c', "12 13.2 3.4")],
        Desktop => &[('r', "2.5 4 19 13 2"), ('p', "M8 21h8M12 17v4M12 8v5M9.5 10.5h5")],
        Volume => &[('p', "M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11")],
        Video => &[('r', "3 6 13 12 2.5"), ('p', "M16 10.5l5-3v9l-5-3")],
        Window => &[('r', "3 4.5 18 15 2.5"), ('p', "M3 9h18")],
        Sliders => &[('p', "M4 7h9M17 7h3M4 17h3M11 17h9"), ('c', "15 7 2"), ('c', "9 17 2")],
        Globe => &[('c', "12 12 9"), ('p', "M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18")],
        Terminal => &[('p', "M5 8l4 4-4 4M12 16h7")],
        Upload => &[('p', "M12 16V4M7.5 8.5L12 4l4.5 4.5M5 15v3a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-3")],
        Package => &[('p', "M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3zM4 7.5l8 4.5 8-4.5M12 12v9")],
        Shot => &[('p', "M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"), ('c', "12 12 3")],
        Target => &[('c', "12 12 3"), ('p', "M12 3v3M12 18v3M3 12h3M18 12h3")],
        Move => &[('p', "M12 3v18M3 12h18M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3")],
        Gear => &[('c', "12 12 3"), ('p', "M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z")],
        Sun => &[('c', "12 12 4"), ('p', "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4")],
        Moon => &[('p', "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z")],
        Auto => &[('c', "12 12 8.5"), ('f', "M12 3.5a8.5 8.5 0 0 1 0 17z")],
        Refresh => &[('p', "M20 11a8 8 0 0 0-14.5-4M4 4v4h4M4 13a8 8 0 0 0 14.5 4M20 20v-4h-4")],
        Chev => &[('p', "M6 9l6 6 6-6")],
        ChevUp => &[('p', "M6 15l6-6 6 6")],
        Check => &[('p', "M5 12.5l4.5 4.5L19 7.5")],
        X => &[('p', "M6 6l12 12M18 6L6 18")],
        Download => &[('p', "M12 4v12M7.5 11.5L12 16l4.5-4.5M5 19h14")],
        Folder => &[('p', "M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z")],
        Record => &[('c', "12 12 8.5"), ('C', "12 12 3.5")],
        Palette => &[('p', "M12 3a9 9 0 1 0 0 18c1.2 0 2-.8 2-1.8 0-.5-.2-.9-.5-1.3-.3-.4-.5-.8-.5-1.3 0-1 .8-1.8 1.8-1.8H17a4 4 0 0 0 4-4C21 6.6 17 3 12 3z"), ('C', "7.5 11 1"), ('C', "10 7.3 1"), ('C', "14.5 7.3 1")],
        Trash => &[('p', "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13")],
        Copy => &[('r', "8.5 8.5 12 12 2.5"), ('p', "M15.5 8.5V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v7.5a2 2 0 0 0 2 2h2.5")],
        Info => &[('c', "12 12 9"), ('p', "M12 11v5M12 8h.01")],
        Alert => &[('p', "M12 3.5l9.5 16.5h-19L12 3.5zM12 10v4.5M12 17.5h.01")],
        Zap => &[('p', "M13 2L4 14h7l-1 8 9-12h-7l1-8z")],
        Link => &[('p', "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1")],
        Keyboard => &[('r', "2.5 6 19 12 2.5"), ('p', "M6.5 10h.01M10 10h.01M14 10h.01M17.5 10h.01M7 14h10")],
        Expand => &[('p', "M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7")],
        Sync => &[('p', "M17 3l4 4-4 4M21 7H8a5 5 0 0 0-5 5M7 21l-4-4 4-4M3 17h13a5 5 0 0 0 5-5")],
        Fullscreen => &[('p', "M4 9V5a1 1 0 0 1 1-1h4M15 4h4a1 1 0 0 1 1 1v4M20 15v4a1 1 0 0 1-1 1h-4M9 20H5a1 1 0 0 1-1-1v-4")],
        Home => &[('p', "M4 11l8-7 8 7M6 9.5V19a1 1 0 0 0 1 1h3.5v-5.5h3V20H17a1 1 0 0 0 1-1V9.5")],
        Back => &[('p', "M15 5l-7 7 7 7")],
        List => &[('p', "M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01")],
        Power => &[('p', "M12 3v8M7 6.2a8 8 0 1 0 10 0")],
        Rotate => &[('p', "M20 12a8 8 0 1 1-2.6-5.9M20 4v4.5h-4.5")],
        Clipboard => &[('r', "5 4.5 14 16.5 2.5"), ('p', "M9 4.5V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v.5")],
        ScreenOff => &[('r', "3 4 18 12 2"), ('p', "M8 20h8M12 16v4M4 3l16 16")],
    }
}

pub struct IconCache {
    masks: HashMap<(Icon, i32, u8), Mask>,
}

impl IconCache {
    pub fn new() -> IconCache {
        IconCache { masks: HashMap::new() }
    }

    pub fn get(&mut self, icon: Icon, px: i32, rot: u8) -> &Mask {
        self.masks.entry((icon, px, rot)).or_insert_with(|| render(icon, px, rot))
    }
}

fn nums(s: &str) -> Vec<f32> {
    s.split_whitespace().filter_map(|t| t.parse().ok()).collect()
}

fn render(icon: Icon, px: i32, rot: u8) -> Mask {
    let k = px as f32 / 24.0;
    let ang = rot as f32 * std::f32::consts::TAU / 24.0;
    let (sn, cs) = ang.sin_cos();
    let tf = move |x: f32, y: f32| -> (f32, f32) {
        let (dx, dy) = (x - 12.0, y - 12.0);
        ((dx * cs - dy * sn + 12.0) * k, (dx * sn + dy * cs + 12.0) * k)
    };
    let sw = 1.75 * k;
    let mut acc = Accum::new(px, px);
    for (kind, data) in spec(icon) {
        match kind {
            'p' | 'f' => {
                for poly in parse_path(data) {
                    let pts: Vec<(f32, f32)> = poly.pts.iter().map(|p| tf(p.0, p.1)).collect();
                    if *kind == 'f' {
                        acc.polygon(&pts);
                    } else {
                        acc.stroke(&pts, sw, poly.closed);
                    }
                }
            }
            'r' | 'R' => {
                let n = nums(data);
                let pts: Vec<(f32, f32)> =
                    rrect_poly(n[0], n[1], n[2], n[3], n[4]).into_iter().map(|p| tf(p.0, p.1)).collect();
                if *kind == 'R' {
                    acc.polygon(&pts);
                } else {
                    acc.stroke(&pts, sw, true);
                }
            }
            'c' | 'C' => {
                let n = nums(data);
                if *kind == 'C' {
                    let c = tf(n[0], n[1]);
                    acc.circle(c.0, c.1, n[2] * k);
                } else {
                    let pts: Vec<(f32, f32)> = (0..48)
                        .map(|i| {
                            let a = i as f32 / 48.0 * std::f32::consts::TAU;
                            tf(n[0] + n[2] * a.cos(), n[1] + n[2] * a.sin())
                        })
                        .collect();
                    acc.stroke(&pts, sw, true);
                }
            }
            _ => {}
        }
    }
    acc.finish()
}
