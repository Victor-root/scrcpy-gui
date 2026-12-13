//! Scanline rasteriser for filled polygons and stroked paths, with exact area coverage.

use super::Mask;

type Pt = (f32, f32);

pub struct Accum {
    w: i32,
    h: i32,
    a: Vec<f32>,
}

impl Accum {
    pub fn new(w: i32, h: i32) -> Accum {
        Accum { w, h, a: vec![0.0; (w * h + 4) as usize] }
    }

    fn line(&mut self, p0: Pt, p1: Pt) {
        if p0.1 == p1.1 {
            return;
        }
        let (dir, p0, p1) = if p0.1 < p1.1 { (1.0, p0, p1) } else { (-1.0, p1, p0) };
        let dxdy = (p1.0 - p0.0) / (p1.1 - p0.1);
        let mut x = p0.0;
        let y0 = p0.1.max(0.0) as i32;
        if p0.1 < 0.0 {
            x -= p0.1 * dxdy;
        }
        let ymax = (p1.1.ceil() as i32).min(self.h);
        for y in y0..ymax {
            let linestart = (y * self.w) as usize;
            let dy = ((y + 1) as f32).min(p1.1) - (y as f32).max(p0.1);
            let xnext = x + dxdy * dy;
            let d = dy * dir;
            let (x0, x1) = if x < xnext { (x, xnext) } else { (xnext, x) };
            let x0floor = x0.floor();
            let x0i = x0floor as i32;
            let x1ceil = x1.ceil();
            let x1i = x1ceil as i32;
            if x1i <= x0i + 1 {
                let xmf = 0.5 * (x + xnext) - x0floor;
                self.add(linestart, x0i, d - d * xmf);
                self.add(linestart, x0i + 1, d * xmf);
            } else {
                let s = 1.0 / (x1 - x0);
                let x0f = x0 - x0floor;
                let a0 = 0.5 * s * (1.0 - x0f) * (1.0 - x0f);
                let x1f = x1 - x1ceil + 1.0;
                let am = 0.5 * s * x1f * x1f;
                self.add(linestart, x0i, d * a0);
                if x1i == x0i + 2 {
                    self.add(linestart, x0i + 1, d * (1.0 - a0 - am));
                } else {
                    let a1 = s * (1.5 - x0f);
                    self.add(linestart, x0i + 1, d * (a1 - a0));
                    for xi in x0i + 2..x1i - 1 {
                        self.add(linestart, xi, d * s);
                    }
                    let a2 = a1 + (x1i - x0i - 3) as f32 * s;
                    self.add(linestart, x1i - 1, d * (1.0 - a2 - am));
                }
                self.add(linestart, x1i, d * am);
            }
            x = xnext;
        }
    }

    fn add(&mut self, line: usize, x: i32, v: f32) {
        if !(0..=self.w).contains(&x) {
            return;
        }
        let i = line + x as usize;
        if i < self.a.len() {
            self.a[i] += v;
        }
    }

    pub fn polygon(&mut self, pts: &[Pt]) {
        if pts.len() < 3 {
            return;
        }
        let mut area = 0.0;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            area += a.0 * b.1 - b.0 * a.1;
        }
        if area >= 0.0 {
            for i in 0..pts.len() {
                self.line(pts[i], pts[(i + 1) % pts.len()]);
            }
        } else {
            for i in (0..pts.len()).rev() {
                self.line(pts[(i + 1) % pts.len()], pts[i]);
            }
        }
    }

    /// A closed contour kept in its own winding direction, so that holes cancel the fill.
    pub fn contour(&mut self, pts: &[Pt]) {
        for i in 0..pts.len() {
            self.line(pts[i], pts[(i + 1) % pts.len()]);
        }
    }

    pub fn finish(self) -> Mask {
        let mut data = Vec::with_capacity((self.w * self.h) as usize);
        for y in 0..self.h {
            let mut acc = 0.0f32;
            for x in 0..self.w {
                acc += self.a[(y * self.w + x) as usize];
                data.push((acc.abs().min(1.0) * 255.0 + 0.5) as u8);
            }
        }
        Mask { w: self.w, h: self.h, data }
    }

    /// A stroked polyline with round joins and caps.
    pub fn stroke(&mut self, pts: &[Pt], width: f32, closed: bool) {
        let r = width / 2.0;
        let n = pts.len();
        if n == 0 {
            return;
        }
        let seg_count = if closed { n } else { n.saturating_sub(1) };
        for i in 0..seg_count {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-4 {
                continue;
            }
            let (nx, ny) = (-dy / len * r, dx / len * r);
            self.polygon(&[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]);
        }
        for p in pts {
            self.circle(p.0, p.1, r);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32) {
        let n = ((r * 6.0) as usize).clamp(12, 64);
        let pts: Vec<Pt> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.polygon(&pts);
    }
}

/// One drawable path, already flattened to polylines.
pub struct Poly {
    pub pts: Vec<Pt>,
    pub closed: bool,
}

pub fn parse_path(d: &str) -> Vec<Poly> {
    let mut out: Vec<Poly> = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let mut tokens = Tokens::new(d);
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut cmd = b'M';
    let mut last_ctrl: Option<Pt> = None;
    loop {
        match tokens.peek() {
            None => break,
            Some(Tok::Cmd(c)) => {
                cmd = c;
                tokens.next();
                if cmd == b'Z' || cmd == b'z' {
                    if !cur.is_empty() {
                        out.push(Poly { pts: std::mem::take(&mut cur), closed: true });
                    }
                    x = sx;
                    y = sy;
                    last_ctrl = None;
                    continue;
                }
            }
            Some(Tok::Num(_)) => {}
        }
        let rel = cmd.is_ascii_lowercase();
        let c = cmd.to_ascii_uppercase();
        match c {
            b'M' => {
                let (nx, ny) = (tokens.num(), tokens.num());
                if !cur.is_empty() {
                    out.push(Poly { pts: std::mem::take(&mut cur), closed: false });
                }
                (x, y) = if rel { (x + nx, y + ny) } else { (nx, ny) };
                (sx, sy) = (x, y);
                cur.push((x, y));
                cmd = if rel { b'l' } else { b'L' };
                last_ctrl = None;
            }
            b'L' => {
                let (nx, ny) = (tokens.num(), tokens.num());
                (x, y) = if rel { (x + nx, y + ny) } else { (nx, ny) };
                cur.push((x, y));
                last_ctrl = None;
            }
            b'H' => {
                let nx = tokens.num();
                x = if rel { x + nx } else { nx };
                cur.push((x, y));
                last_ctrl = None;
            }
            b'V' => {
                let ny = tokens.num();
                y = if rel { y + ny } else { ny };
                cur.push((x, y));
                last_ctrl = None;
            }
            b'C' | b'S' => {
                let (x1, y1) = if c == b'C' {
                    let (a, b) = (tokens.num(), tokens.num());
                    if rel { (x + a, y + b) } else { (a, b) }
                } else {
                    match last_ctrl {
                        Some((lx, ly)) => (2.0 * x - lx, 2.0 * y - ly),
                        None => (x, y),
                    }
                };
                let (a, b) = (tokens.num(), tokens.num());
                let (x2, y2) = if rel { (x + a, y + b) } else { (a, b) };
                let (a, b) = (tokens.num(), tokens.num());
                let (x3, y3) = if rel { (x + a, y + b) } else { (a, b) };
                cubic(&mut cur, (x, y), (x1, y1), (x2, y2), (x3, y3));
                last_ctrl = Some((x2, y2));
                (x, y) = (x3, y3);
            }
            b'Q' => {
                let (a, b) = (tokens.num(), tokens.num());
                let (x1, y1) = if rel { (x + a, y + b) } else { (a, b) };
                let (a, b) = (tokens.num(), tokens.num());
                let (x2, y2) = if rel { (x + a, y + b) } else { (a, b) };
                let c1 = (x + 2.0 / 3.0 * (x1 - x), y + 2.0 / 3.0 * (y1 - y));
                let c2 = (x2 + 2.0 / 3.0 * (x1 - x2), y2 + 2.0 / 3.0 * (y1 - y2));
                cubic(&mut cur, (x, y), c1, c2, (x2, y2));
                (x, y) = (x2, y2);
                last_ctrl = None;
            }
            b'A' => {
                let (rx, ry, rot) = (tokens.num(), tokens.num(), tokens.num());
                let (large, sweep) = (tokens.flag(), tokens.flag());
                let (a, b) = (tokens.num(), tokens.num());
                let (ex, ey) = if rel { (x + a, y + b) } else { (a, b) };
                arc(&mut cur, (x, y), rx, ry, rot, large, sweep, (ex, ey));
                (x, y) = (ex, ey);
                last_ctrl = None;
            }
            _ => break,
        }
    }
    if !cur.is_empty() {
        out.push(Poly { pts: cur, closed: false });
    }
    out
}

fn cubic(out: &mut Vec<Pt>, p0: Pt, p1: Pt, p2: Pt, p3: Pt) {
    let n = 14;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        out.push((a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1));
    }
}

#[allow(clippy::too_many_arguments)]
fn arc(out: &mut Vec<Pt>, p0: Pt, rx: f32, ry: f32, rot_deg: f32, large: bool, sweep: bool, p1: Pt) {
    if (p0.0 - p1.0).abs() < 1e-6 && (p0.1 - p1.1).abs() < 1e-6 {
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 {
        out.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (cp, sp) = (phi.cos(), phi.sin());
    let dx2 = (p0.0 - p1.0) / 2.0;
    let dy2 = (p0.1 - p1.1) / 2.0;
    let x1p = cp * dx2 + sp * dy2;
    let y1p = -sp * dx2 + cp * dy2;
    let lam = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut co = (num / den).max(0.0).sqrt();
    if large == sweep {
        co = -co;
    }
    let cxp = co * rx * y1p / ry;
    let cyp = -co * ry * x1p / rx;
    let cx = cp * cxp - sp * cyp + (p0.0 + p1.0) / 2.0;
    let cy = sp * cxp + cp * cyp + (p0.1 + p1.1) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let th1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dth = ang((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let n = ((dth.abs() / std::f32::consts::FRAC_PI_2 * 8.0).ceil() as usize).max(4);
    for i in 1..=n {
        let t = th1 + dth * i as f32 / n as f32;
        let (ct, st) = (t.cos(), t.sin());
        out.push((cp * rx * ct - sp * ry * st + cx, sp * rx * ct + cp * ry * st + cy));
    }
}

#[derive(Clone, Copy)]
enum Tok {
    Cmd(u8),
    Num(f32),
}

struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
    peeked: Option<Tok>,
}

impl<'a> Tokens<'a> {
    fn new(d: &'a str) -> Self {
        Tokens { s: d.as_bytes(), i: 0, peeked: None }
    }

    fn lex(&mut self) -> Option<Tok> {
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b',') {
            self.i += 1;
        }
        if self.i >= self.s.len() {
            return None;
        }
        let c = self.s[self.i];
        if c.is_ascii_alphabetic() {
            self.i += 1;
            return Some(Tok::Cmd(c));
        }
        let start = self.i;
        if c == b'-' || c == b'+' {
            self.i += 1;
        }
        let mut dot = false;
        while self.i < self.s.len() {
            let ch = self.s[self.i];
            if ch.is_ascii_digit() {
                self.i += 1;
            } else if ch == b'.' && !dot {
                dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.s[start..self.i]).ok().and_then(|t| t.parse().ok()).map(Tok::Num)
    }

    fn peek(&mut self) -> Option<Tok> {
        if self.peeked.is_none() {
            self.peeked = self.lex();
        }
        self.peeked
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.peek();
        self.peeked = None;
        t
    }

    fn num(&mut self) -> f32 {
        match self.next() {
            Some(Tok::Num(n)) => n,
            _ => 0.0,
        }
    }

    /// Arc flags may be glued to the next number ("01"), so read a single digit.
    fn flag(&mut self) -> bool {
        if let Some(Tok::Num(n)) = self.peeked {
            self.peeked = None;
            return n != 0.0;
        }
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b',') {
            self.i += 1;
        }
        let f = self.s.get(self.i) == Some(&b'1');
        self.i += 1;
        f
    }
}

/// Rounded-rectangle outline as a closed polygon.
pub fn rrect_poly(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Pt> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.01 {
        return vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    }
    let mut pts = Vec::new();
    let corners = [(x + w - r, y + r, -90.0f32), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)];
    for (cx, cy, a0) in corners {
        for i in 0..=8 {
            let a = (a0 + 90.0 * i as f32 / 8.0).to_radians();
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_covers_its_interior_and_nothing_else() {
        let mut a = Accum::new(10, 10);
        a.polygon(&[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)]);
        let m = a.finish();
        assert_eq!(m.data[5 * 10 + 5], 255);
        assert_eq!(m.data[0], 0);
        assert_eq!(m.data[9 * 10 + 9], 0);
    }

    #[test]
    fn an_edge_through_a_pixel_gives_partial_coverage() {
        let mut a = Accum::new(8, 8);
        a.polygon(&[(2.5, 1.0), (6.0, 1.0), (6.0, 6.0), (2.5, 6.0)]);
        let m = a.finish();
        let c = m.data[3 * 8 + 2] as i32;
        assert!((c - 128).abs() <= 2, "coverage was {}", c);
    }

    #[test]
    fn relative_closed_paths_are_read() {
        let polys = parse_path("M1 1h4v4h-4z");
        assert_eq!(polys.len(), 1);
        assert!(polys[0].closed);
        assert_eq!(polys[0].pts[2], (5.0, 5.0));
    }

    #[test]
    fn an_arc_ends_where_it_was_asked_to() {
        let polys = parse_path("M0 0a5 5 0 0 1 10 0");
        let last = *polys[0].pts.last().unwrap();
        assert!((last.0 - 10.0).abs() < 1e-3 && last.1.abs() < 1e-3);
    }
}
