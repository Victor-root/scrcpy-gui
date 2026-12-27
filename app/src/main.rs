#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bridge;
#[cfg(feature = "perf")]
mod bench;
#[cfg(feature = "demo")]
mod demo;
mod gfx;
mod i18n;
mod logo;
mod overlays;
mod platform;
mod scene;
mod sysdark;
mod theme;
mod ui;
mod view;
mod win32;

use app::{App, MIN_H, MIN_W};
use platform::Input;
use win32::*;

static mut APP: *mut App = std::ptr::null_mut();

/// Rebuilds the pixel buffer for the new window size and paints it at once.
fn resize_now() {
    let hwnd = platform::hwnd();
    let (w, h) = platform::client_size(hwnd);
    if w <= 8 || h <= 8 {
        return;
    }
    // SAFETY: only the interface thread calls this, and never while the app is already borrowed.
    let app = unsafe { &mut *std::ptr::addr_of_mut!(APP) };
    if app.is_null() {
        return;
    }
    let app = unsafe { &mut **app };
    platform::BUSY.store(true, std::sync::atomic::Ordering::Relaxed);
    let sc = platform::dpi_scale(hwnd);
    platform::set_scale(sc);
    app.ui.text.scale = sc;
    let canvas = platform::make_back(hwnd, w, h);
    app.r.reset(canvas, sc);
    if let Some(a) = app.frame(now_ms()) {
        platform::present(hwnd, a.x0, a.y0, a.x1 - a.x0, a.y1 - a.y0);
    }
    platform::BUSY.store(false, std::sync::atomic::Ordering::Relaxed);
}

fn main() {
    // With no console, a failure would otherwise leave nothing but a vanished window.
    std::panic::set_hook(Box::new(|info| {
        let text = wide(&format!("ScrcpyGUI stopped unexpectedly.\n\n{}", info));
        let caption = wide("ScrcpyGUI");
        unsafe { MessageBoxW(0, text.as_ptr(), caption.as_ptr(), 0x10) };
    }));
    #[cfg(feature = "demo")]
    let (lw, lh) = std::env::var("SCRCPYGUI_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((MIN_W as i32, MIN_H as i32));
    #[cfg(not(feature = "demo"))]
    let (lw, lh) = (MIN_W as i32, MIN_H as i32);
    let hwnd = platform::create_window("ScrcpyGUI", lw, lh);
    platform::set_min_logical(MIN_W as i32, MIN_H as i32);
    if let Some(w) = app::load_window() {
        platform::restore_placement(hwnd, &w);
    }
    let scale = platform::dpi_scale(hwnd);
    let (cw, ch) = platform::client_size(hwnd);
    let canvas = platform::make_back(hwnd, cw, ch);
    let mut app = App::new(hwnd, canvas, scale);
    #[cfg(feature = "demo")]
    app.demo();
    platform::set_icons(hwnd, platform::make_icon(&logo::icon_pixels(32), 32), platform::make_icon(&logo::icon_pixels(16), 16));
    platform::show(hwnd);
    unsafe {
        APP = &mut app;
        timeBeginPeriod(1);
    }
    platform::RESIZE_HOOK.store(resize_now as fn() as usize, std::sync::atomic::Ordering::Relaxed);
    #[cfg(feature = "perf")]
    if let Ok(out) = std::env::var("SCRCPYGUI_BENCH") {
        bench::run(&mut app, hwnd, &out);
        return;
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    let mut next_frame = 0.0f64;
    let mut last_theme_poll = 0.0f64;
    let mut dirty = true;
    let mut quit = false;
    while !quit {
        unsafe {
            while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {
                if msg.message == 0x0012 {
                    quit = true;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if quit {
            break;
        }
        let now = now_ms();
        let inputs = platform::drain();
        if inputs.iter().any(|i| matches!(i, Input::Resized | Input::Dpi)) {
            let (w, h) = platform::client_size(hwnd);
            let sc = platform::dpi_scale(hwnd);
            platform::set_scale(sc);
            app.ui.text.scale = sc;
            let canvas = platform::make_back(hwnd, w, h);
            app.r.reset(canvas, sc);
            dirty = true;
        }
        if !inputs.is_empty() {
            dirty = true;
        }
        app.ui.now = now;
        let had_msgs = app.process_msgs();
        dirty |= had_msgs;
        platform::BUSY.store(true, std::sync::atomic::Ordering::Relaxed);
        app.handle_inputs(inputs, now);
        platform::BUSY.store(false, std::sync::atomic::Ordering::Relaxed);
        if app.st.mode == theme::ThemeMode::Auto && now - last_theme_poll > 1500.0 {
            last_theme_poll = now;
            let dark = sysdark::is_dark();
            if dark != app.ui.pal.dark {
                app.rebuild_palette();
                dirty = true;
            }
        }
        let due = app.ui.next_wake.is_some_and(|t| t <= now);
        if (dirty || app.ui.animating || due) && now >= next_frame {
            let (cw, ch) = (app.r.canvas.w, app.r.canvas.h);
            if cw > 8 && ch > 8 {
                platform::BUSY.store(true, std::sync::atomic::Ordering::Relaxed);
                let area = app.frame(now);
                platform::BUSY.store(false, std::sync::atomic::Ordering::Relaxed);
                if let Some(a) = area {
                    platform::present(hwnd, a.x0, a.y0, a.x1 - a.x0, a.y1 - a.y0);
                }
            } else {
                // Minimised: nothing is drawn, so nothing may keep asking for the next frame.
                app.ui.animating = false;
                app.ui.next_wake = None;
                app.housekeeping(now);
            }
            dirty = false;
            next_frame = now + 15.0;
        }
        if !dirty && !app.ui.animating {
            app.warm_idle();
        }
        let now = now_ms();
        let timeout = if dirty || app.ui.animating {
            (next_frame - now).max(0.0).ceil() as u32
        } else if let Some(t) = app.ui.next_wake {
            (t - now).max(0.0).ceil() as u32
        } else if app.st.mode == theme::ThemeMode::Auto {
            1500
        } else {
            0xFFFF_FFFF
        };
        let timeout = if app.st.mode == theme::ThemeMode::Auto { timeout.min(1500) } else { timeout };
        unsafe { MsgWaitForMultipleObjectsEx(0, std::ptr::null(), timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    }
    app.flush_cfg();
    app.save_prefs();
    app.engine.shutdown();
    unsafe { timeEndPeriod(1) };
}
