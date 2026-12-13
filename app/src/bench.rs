//! Frame-time scenarios driven by synthetic input. Compiled only with the `perf` feature.

use crate::app::App;
use crate::platform::{self, Input};
use crate::win32::now_ms;

struct Stats {
    name: &'static str,
    times: Vec<f64>,
    areas: Vec<f64>,
}

fn step(app: &mut App, hwnd: isize, clock: &mut f64, inputs: Vec<Input>, st: &mut Stats) {
    *clock += 16.67;
    let t0 = now_ms();
    app.ui.now = *clock;
    app.handle_inputs(inputs, *clock);
    let area = app.frame(*clock);
    if let Some(a) = &area {
        platform::present(hwnd, a.x0, a.y0, a.x1 - a.x0, a.y1 - a.y0);
    }
    st.times.push(now_ms() - t0);
    st.areas.push(area.map_or(0.0, |a| ((a.x1 - a.x0) * (a.y1 - a.y0)) as f64));
}

fn idle(app: &mut App, hwnd: isize, clock: &mut f64, frames: usize, st: &mut Stats) {
    for _ in 0..frames {
        step(app, hwnd, clock, vec![], st);
    }
}

pub fn run(app: &mut App, hwnd: isize, out: &str) {
    let mut clock = 10_000.0;
    let mut report = String::new();
    let w = app.r.canvas.w as f32 / app.r.scale;
    let mut all: Vec<Stats> = Vec::new();
    let mut scenario = |name: &'static str, f: &mut dyn FnMut(&mut App, &mut f64, &mut Stats)| {
        let mut st = Stats { name, times: Vec::new(), areas: Vec::new() };
        f(app, &mut clock, &mut st);
        all.push(st);
    };
    scenario("warmup", &mut |a, c, s| {
        idle(a, hwnd, c, 20, s);
        a.warm_idle();
    });
    scenario("hover sweep", &mut |a, c, s| {
        for i in 0..200 {
            let x = 300.0 + (i as f32 / 200.0) * (w - 320.0);
            let y = 70.0 + ((i * 7) % 90) as f32 * 7.0;
            step(a, hwnd, c, vec![Input::Move(x, y)], s);
        }
    });
    scenario("slider drag", &mut |a, c, s| {
        step(a, hwnd, c, vec![Input::Move(320.0, 241.0), Input::Down(320.0, 241.0)], s);
        for i in 0..120 {
            step(a, hwnd, c, vec![Input::Move(320.0 + i as f32 * 2.2, 241.0)], s);
        }
        step(a, hwnd, c, vec![Input::Up(580.0, 241.0)], s);
        idle(a, hwnd, c, 10, s);
    });
    scenario("theme toggle x6", &mut |a, c, s| {
        let seg = w - 14.0 - 38.0 - 38.0 - 118.0;
        for i in 0..6 {
            let x = seg + 2.0 + (i % 2) as f32 * 40.0 + 20.0;
            step(a, hwnd, c, vec![Input::Move(x, 26.0), Input::Down(x, 26.0), Input::Up(x, 26.0)], s);
            idle(a, hwnd, c, 14, s);
        }
    });
    scenario("modal open+close", &mut |a, c, s| {
        let (x, y) = (w - 31.0, 26.0);
        step(a, hwnd, c, vec![Input::Move(x, y), Input::Down(x, y), Input::Up(x, y)], s);
        idle(a, hwnd, c, 30, s);
        step(a, hwnd, c, vec![Input::Key(0x1B, false, false)], s);
        idle(a, hwnd, c, 30, s);
    });
    scenario("accent popover + hue drag", &mut |a, c, s| {
        let (x, y) = (w - 14.0 - 38.0 - 17.0, 26.0);
        step(a, hwnd, c, vec![Input::Move(x, y), Input::Down(x, y), Input::Up(x, y)], s);
        idle(a, hwnd, c, 12, s);
        let hx = w - 52.0 - 372.0 + 20.0;
        step(a, hwnd, c, vec![Input::Move(hx, 154.0), Input::Down(hx, 154.0)], s);
        for i in 0..100 {
            step(a, hwnd, c, vec![Input::Move(hx + i as f32 * 3.0, 154.0)], s);
        }
        step(a, hwnd, c, vec![Input::Up(hx + 300.0, 154.0)], s);
        step(a, hwnd, c, vec![Input::Key(0x1B, false, false)], s);
        idle(a, hwnd, c, 10, s);
    });
    scenario("select menu", &mut |a, c, s| {
        let (x, y) = (440.0, 125.0 + 199.0 + 16.0);
        step(a, hwnd, c, vec![Input::Move(x, y), Input::Down(x, y), Input::Up(x, y)], s);
        for i in 0..40 {
            step(a, hwnd, c, vec![Input::Move(x, y + 30.0 + (i % 5) as f32 * 30.0)], s);
        }
        step(a, hwnd, c, vec![Input::Key(0x1B, false, false)], s);
        idle(a, hwnd, c, 10, s);
    });
    scenario("log burst + scroll", &mut |a, c, s| {
        for i in 0..120 {
            a.log_line(&format!("[ADB] line {} of a long burst of output that wraps over the console width", i));
            step(a, hwnd, c, vec![], s);
        }
        for _ in 0..40 {
            step(a, hwnd, c, vec![Input::Move(100.0, 700.0), Input::Wheel(1.0, 100.0, 700.0)], s);
        }
    });
    scenario("device spin (refresh)", &mut |a, c, s| {
        a.st.syncing = true;
        idle(a, hwnd, c, 60, s);
        a.st.syncing = false;
        idle(a, hwnd, c, 5, s);
    });
    scenario("random input", &mut |a, c, s| {
        let mut seed: u64 = 0x2545F4914F6CDD1D;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let keys = [0x08u32, 0x0D, 0x1B, 0x25, 0x27, 0x2E, 0x24, 0x23, 0x26, 0x28, 0x41, 0x43, 0x56, 0x58];
        for _ in 0..6000 {
            let (x, y) = ((rnd() % 1300) as f32, (rnd() % 820) as f32);
            let input = match rnd() % 9 {
                0 | 1 => vec![Input::Move(x, y)],
                2 | 3 => vec![Input::Move(x, y), Input::Down(x, y), Input::Up(x, y)],
                4 => vec![Input::Move(x, y), Input::Down(x, y)],
                5 => vec![Input::Move(x, y), Input::Up(x, y)],
                6 => vec![Input::Key(keys[(rnd() % keys.len() as u64) as usize], rnd() % 4 == 0, rnd() % 4 == 0)],
                7 => vec![Input::Char(char::from_u32(0x20 + (rnd() % 200) as u32).unwrap_or('a'))],
                _ => vec![Input::Wheel(if rnd() % 2 == 0 { 1.0 } else { -1.0 }, x, y)],
            };
            step(a, hwnd, c, input, s);
        }
        a.st.modal = None;
    });
    for st in all.iter() {
        let mut t = st.times.clone();
        t.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = t.len().max(1);
        let avg: f64 = t.iter().sum::<f64>() / n as f64;
        let area: f64 = st.areas.iter().sum::<f64>() / n as f64;
        report += &format!(
            "{:28} n={:4} avg={:6.2} p95={:6.2} max={:6.2} over16.7={:3} avgarea={:7.0}kpx\n",
            st.name,
            n,
            avg,
            t[(n * 95 / 100).min(n - 1)],
            t[n - 1],
            t.iter().filter(|x| **x > 16.7).count(),
            area / 1000.0
        );
    }
    let _ = std::fs::write(out, report);
}
