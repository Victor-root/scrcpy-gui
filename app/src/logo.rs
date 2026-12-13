//! The application logo, drawn from a handful of rounded rectangles.

use crate::gfx::{Canvas, Color, RectF};
use crate::scene::Scene;

const TILE: u32 = 0x7b2ddc;
const WHITE: u32 = 0xffffff;
const DEEP: u32 = 0x541f96;

/// Shapes on a 256 unit grid: rectangle, corner radius, colour.
fn shapes() -> [(RectF, f32, u32); 6] {
    [
        (RectF::new(14.0, 14.0, 228.0, 228.0), 60.0, TILE),
        (RectF::new(60.0, 42.0, 104.0, 170.0), 26.0, WHITE),
        (RectF::new(72.0, 58.0, 80.0, 128.0), 13.0, DEEP),
        (RectF::new(107.5, 107.5, 121.0, 101.0), 20.5, TILE),
        (RectF::new(112.0, 112.0, 112.0, 92.0), 16.0, WHITE),
        (RectF::new(124.0, 130.0, 88.0, 62.0), 8.0, DEEP),
    ]
}

pub fn scene_logo(sc: &mut Scene, x: f32, y: f32, size: f32) {
    let k = size / 256.0;
    for (r, rad, c) in shapes() {
        sc.fill(RectF::new(x + r.x * k, y + r.y * k, r.w * k, r.h * k), rad * k, Color::rgb(c));
    }
}

/// Top-down BGRA pixels with straight alpha, for the window icon.
pub fn icon_pixels(size: i32) -> Vec<u32> {
    let k = size as f32 / 256.0;
    let mut alpha = Canvas::new(size, size);
    alpha.clear(Color::rgb(0));
    let t = shapes()[0];
    alpha.fill_rrect(RectF::new(t.0.x * k, t.0.y * k, t.0.w * k, t.0.h * k), t.1 * k, Color::rgb(0xffffff));
    let mut art = Canvas::new(size, size);
    art.clear(Color::rgb(0));
    for (r, rad, c) in shapes() {
        art.fill_rrect(RectF::new(r.x * k, r.y * k, r.w * k, r.h * k), rad * k, Color::rgb(c));
    }
    alpha
        .pixels()
        .iter()
        .zip(art.pixels())
        .map(|(a, c)| {
            let a = a & 0xFF;
            if a == 0 {
                return 0;
            }
            let un = |sh: u32| (((c >> sh) & 0xFF) * 255 / a).min(255);
            a << 24 | un(16) << 16 | un(8) << 8 | un(0)
        })
        .collect()
}
