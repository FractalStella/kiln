use std::f32::consts::{PI, TAU};

pub type Shape = fn(f32, f32) -> u8;

fn circ(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    (x - cx).hypot(y - cy) <= r
}
fn ell(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    let (a, b) = ((x - cx) / rx, (y - cy) / ry);
    a * a + b * b <= 1.0
}
fn bx(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}
fn seg(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, w: f32) -> bool {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
    (x - ax - dx * t).hypot(y - ay - dy * t) <= w
}
fn poly(x: f32, y: f32, p: &[(f32, f32)]) -> bool {
    let mut ins = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[j]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            ins = !ins;
        }
        j = i;
    }
    ins
}
fn mirror(x: f32, y: f32, half: &[(f32, f32)]) -> bool {
    poly(x.abs(), y, half) || poly(-x.abs(), y, half)
}
fn star(x: f32, y: f32, cx: f32, cy: f32, n: f32, r1: f32, r2: f32) -> bool {
    let (px, py) = (x - cx, y - cy);
    let r = px.hypot(py);
    if r > r1 {
        return false;
    }
    if r <= r2 * 0.999 {
        return true;
    }
    let sec = TAU / n;
    let mut t = px.atan2(-py).rem_euclid(sec);
    if t > sec / 2.0 {
        t = sec - t;
    }
    let (qx, qy) = (r * t.sin(), r * t.cos());
    let (p2x, p2y) = (r2 * (sec / 2.0).sin(), r2 * (sec / 2.0).cos());
    let cr = |ax: f32, ay: f32| (p2x - 0.0) * (ay - r1) - (p2y - r1) * (ax - 0.0);
    cr(qx, qy).signum() == cr(0.0, 0.0).signum()
}
fn sparkle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    let (a, b) = (((x - cx) / r).abs(), ((y - cy) / r).abs());
    a.sqrt() + b.sqrt() <= 1.0
}
fn heart(x: f32, y: f32) -> bool {
    let (x, y) = (x * 1.25, -(y * 1.2 + 0.05));
    let a = x * x + y * y - 1.0;
    a * a * a - x * x * y * y * y <= 0.0
}
fn pumpkin_body(x: f32, y: f32) -> bool {
    ell(x, y, 0.0, 0.12, 0.42, 0.72) || ell(x, y, -0.42, 0.15, 0.48, 0.68) || ell(x, y, 0.42, 0.15, 0.48, 0.68)
}

const BAT: &[(f32, f32)] = &[
    (0.0, -0.2),
    (0.1, -0.42),
    (0.16, -0.18),
    (0.42, -0.42),
    (0.98, -0.32),
    (0.86, -0.02),
    (0.72, -0.08),
    (0.62, 0.16),
    (0.46, 0.04),
    (0.32, 0.3),
    (0.15, 0.1),
    (0.0, 0.35),
];
const CROWN: &[(f32, f32)] = &[(-0.85, 0.55), (0.85, 0.55), (0.92, -0.45), (0.45, 0.02), (0.0, -0.62), (-0.45, 0.02), (-0.92, -0.45)];
const BOLT: &[(f32, f32)] = &[(0.22, -0.98), (-0.52, 0.16), (-0.02, 0.16), (-0.24, 0.98), (0.54, -0.22), (0.04, -0.22), (0.38, -0.98)];
const ARROW: &[(f32, f32)] = &[(-0.95, -0.2), (0.25, -0.2), (0.25, -0.6), (0.95, 0.0), (0.25, 0.6), (0.25, 0.2), (-0.95, 0.2)];
const FISH: &[(f32, f32)] = &[(0.55, 0.0), (0.95, -0.42), (0.95, 0.42)];

pub static HD: &[(&str, Shape)] = &[
    ("Circle", |x, y| circ(x, y, 0.0, 0.0, 0.98) as u8),
    ("Ring", |x, y| {
        let r = x.hypot(y);
        (r <= 0.98 && r >= 0.62) as u8
    }),
    ("Star", |x, y| star(x, y, 0.0, 0.08, 5.0, 0.98, 0.42) as u8),
    ("Star (6)", |x, y| star(x, y, 0.0, 0.0, 6.0, 0.98, 0.55) as u8),
    ("Sparkle", |x, y| {
        if sparkle(x, y, 0.0, 0.0, 0.98) {
            1
        } else if sparkle(x, y, 0.62, -0.62, 0.3) {
            1
        } else {
            0
        }
    }),
    ("Heart", |x, y| heart(x, y) as u8),
    ("Diamond", |x, y| (x.abs() / 0.72 + y.abs() / 0.98 <= 1.0) as u8),
    ("Hexagon", |x, y| {
        let (a, b) = (x.abs(), y.abs());
        (b <= 0.85 && a * 0.866 + b * 0.5 <= 0.85) as u8
    }),
    ("Triangle", |x, y| poly(x, y, &[(0.0, -0.9), (0.98, 0.8), (-0.98, 0.8)]) as u8),
    ("Moon", |x, y| (circ(x, y, 0.0, 0.0, 0.95) && !circ(x, y, 0.38, -0.22, 0.78)) as u8),
    ("Flower", |x, y| {
        let r = x.hypot(y);
        let a = y.atan2(x);
        if r <= 0.26 { 2 } else { (r <= 0.5 + 0.48 * (2.5 * a).cos().abs()) as u8 }
    }),
    ("Daisy", |x, y| {
        let r = x.hypot(y);
        let a = y.atan2(x);
        if r <= 0.3 { 2 } else { (r <= 0.42 + 0.56 * ((6.0 * a).cos() * 0.5 + 0.5).powf(0.6)) as u8 }
    }),
    ("Leaf", |x, y| {
        if seg(x, y, 0.0, -0.75, 0.0, 0.98, 0.035) && y > -0.8 {
            2
        } else {
            (circ(x, y, -0.62, 0.0, 1.02) && circ(x, y, 0.62, 0.0, 1.02)) as u8
        }
    }),
    ("Drop", |x, y| (circ(x, y, 0.0, 0.32, 0.62) || (y < 0.32 && y > -0.98 && x.abs() <= 0.62 * (y + 0.98) / 1.3)) as u8),
    ("Clover", |x, y| {
        let (x, y) = (x * 1.12, y * 1.12 + 0.1);
        if circ(x, y, 0.0, -0.45, 0.36)
            || circ(x, y, 0.0, 0.45, 0.36)
            || circ(x, y, -0.45, 0.0, 0.36)
            || circ(x, y, 0.45, 0.0, 0.36)
            || circ(x, y, 0.0, 0.0, 0.2)
        {
            1
        } else {
            seg(x, y, 0.1, 0.3, 0.42, 0.98, 0.07) as u8
        }
    }),
    ("Plus", |x, y| ((x.abs() <= 0.3 && y.abs() <= 0.95) || (y.abs() <= 0.3 && x.abs() <= 0.95)) as u8),
    ("Snowflake", |x, y| {
        let mut hit = false;
        for k in 0..6 {
            let a = k as f32 * PI / 3.0;
            let (c, s) = (a.cos(), a.sin());
            let (u, v) = (x * c + y * s, -x * s + y * c);
            if seg(u, v, 0.0, 0.0, 0.95, 0.0, 0.07) || seg(u, v, 0.5, 0.0, 0.75, 0.22, 0.055) || seg(u, v, 0.5, 0.0, 0.75, -0.22, 0.055) {
                hit = true;
                break;
            }
        }
        hit as u8
    }),
    ("Spider web", |x, y| {
        let r = x.hypot(y);
        if r > 0.98 {
            return 0;
        }
        let a = y.atan2(x).rem_euclid(PI / 4.0);
        let spoke = (r * (a.min(PI / 4.0 - a)).sin()) <= 0.025;
        let f = (r * 4.0).fract();
        let ring = (f < 0.08 || f > 0.92) && r > 0.12;
        (spoke || ring) as u8
    }),
    ("Bat", |x, y| if circ(x, y, 0.05, -0.12, 0.035) || circ(x, y, -0.05, -0.12, 0.035) { 2 } else { mirror(x, y, BAT) as u8 }),
    ("Pumpkin", |x, y| if bx(x, y, -0.08, -0.98, 0.1, -0.5) { 2 } else { pumpkin_body(x, y) as u8 }),
    ("Jack-o'-lantern", |x, y| {
        if bx(x, y, -0.08, -0.98, 0.1, -0.5) {
            return 2;
        }
        if !pumpkin_body(x, y) {
            return 0;
        }
        let eye = poly(x.abs(), y, &[(0.18, -0.02), (0.52, -0.02), (0.35, -0.3)]);
        let mouth = y > 0.25 && y < 0.55 && x.abs() < 0.6 - (y - 0.25) * 0.6 && !(bx(x, y, -0.1, 0.25, 0.1, 0.38));
        if eye || mouth { 2 } else { 1 }
    }),
    ("Ghost", |x, y| {
        let body = (y <= 0.0 && circ(x, y, 0.0, 0.0, 0.7)) || (y > 0.0 && x.abs() <= 0.7 && y <= 0.75 + 0.18 * (x * 9.0).cos());
        if !body {
            return 0;
        }
        if ell(x, y, -0.25, -0.1, 0.11, 0.16) || ell(x, y, 0.25, -0.1, 0.11, 0.16) || ell(x, y, 0.0, 0.3, 0.12, 0.14) { 2 } else { 1 }
    }),
    ("Skull", |x, y| {
        let head = circ(x, y, 0.0, -0.18, 0.75) || bx(x, y, -0.42, 0.2, 0.42, 0.85);
        if !head {
            return 0;
        }
        if circ(x, y, -0.3, -0.12, 0.2)
            || circ(x, y, 0.3, -0.12, 0.2)
            || poly(x, y, &[(0.0, 0.12), (0.1, 0.32), (-0.1, 0.32)])
            || (y > 0.55 && ((x + 0.42) * 6.0).fract() < 0.18)
        {
            2
        } else {
            1
        }
    }),
    ("Cat", |x, y| {
        let face = ell(x, y, 0.0, 0.15, 0.85, 0.72) || poly(x.abs(), y, &[(0.3, -0.35), (0.82, -0.95), (0.82, -0.1)]);
        if !face {
            return 0;
        }
        if ell(x.abs(), y, 0.32, 0.05, 0.1, 0.16) || poly(x, y, &[(-0.09, 0.3), (0.09, 0.3), (0.0, 0.42)]) { 2 } else { 1 }
    }),
    ("Paw", |x, y| {
        (ell(x, y, 0.0, 0.38, 0.48, 0.4)
            || ell(x, y, -0.62, -0.08, 0.17, 0.23)
            || ell(x, y, -0.24, -0.5, 0.18, 0.25)
            || ell(x, y, 0.24, -0.5, 0.18, 0.25)
            || ell(x, y, 0.62, -0.08, 0.17, 0.23)) as u8
    }),
    ("Spiral", |x, y| {
        let r = x.hypot(y);
        if r > 0.98 || r < 0.04 {
            return 0;
        }
        let a = y.atan2(x) / TAU + 0.5;
        ((r / 0.24 - a).rem_euclid(1.0) < 0.42) as u8
    }),
    ("Crown", |x, y| {
        if circ(x, y, 0.0, -0.62, 0.11)
            || circ(x, y, 0.92, -0.45, 0.1)
            || circ(x, y, -0.92, -0.45, 0.1)
            || bx(x, y, -0.85, 0.32, 0.85, 0.42)
        {
            2
        } else {
            poly(x, y, CROWN) as u8
        }
    }),
    ("Lightning", |x, y| poly(x, y, BOLT) as u8),
    ("Arrow", |x, y| poly(x, y, ARROW) as u8),
    ("Music note", |x, y| {
        (ell(x, y, -0.28, 0.62, 0.32, 0.24)
            || bx(x, y, -0.02, -0.92, 0.08, 0.62)
            || poly(x, y, &[(0.02, -0.92), (0.55, -0.55), (0.55, -0.3), (0.02, -0.62)])) as u8
    }),
    ("Eye", |x, y| {
        if !(circ(x, y, 0.0, 0.7, 1.15) && circ(x, y, 0.0, -0.7, 1.15)) {
            return 0;
        }
        if circ(x, y, 0.0, 0.0, 0.18) {
            1
        } else if circ(x, y, 0.0, 0.0, 0.42) {
            2
        } else {
            1
        }
    }),
    ("Mushroom", |x, y| {
        if bx(x, y, -0.25, -0.05, 0.25, 0.92) || ell(x, y, 0.0, 0.9, 0.25, 0.08) {
            return 1;
        }
        if y <= 0.0 && ell(x, y, 0.0, 0.0, 0.95, 0.85) {
            if circ(x, y, -0.4, -0.35, 0.14) || circ(x, y, 0.3, -0.55, 0.12) || circ(x, y, 0.45, -0.15, 0.1) { 2 } else { 1 }
        } else {
            0
        }
    }),
    ("Fish", |x, y| if circ(x, y, -0.4, -0.08, 0.09) { 2 } else { (ell(x, y, -0.15, 0.0, 0.75, 0.42) || poly(x, y, FISH)) as u8 }),
    ("Sun", |x, y| {
        let r = x.hypot(y);
        if r <= 0.5 {
            return 1;
        }
        let a = y.atan2(x).rem_euclid(TAU / 12.0) - TAU / 24.0;
        (r <= 0.98 && a.abs() * r <= (0.98 - r) * 0.35) as u8
    }),
    ("Cloud", |x, y| {
        (y <= 0.45
            && (circ(x, y, -0.45, 0.12, 0.38)
                || circ(x, y, 0.05, -0.15, 0.52)
                || circ(x, y, 0.52, 0.1, 0.4)
                || bx(x, y, -0.45, 0.1, 0.52, 0.45))) as u8
    }),
    ("Pine tree", |x, y| {
        if bx(x, y, -0.12, 0.7, 0.12, 0.98) {
            2
        } else {
            (poly(x, y, &[(0.0, -0.98), (-0.42, -0.35), (0.42, -0.35)])
                || poly(x, y, &[(0.0, -0.65), (-0.65, 0.2), (0.65, 0.2)])
                || poly(x, y, &[(0.0, -0.25), (-0.88, 0.7), (0.88, 0.7)])) as u8
        }
    }),
    ("Bow", |x, y| if ell(x, y, 0.0, 0.0, 0.16, 0.2) { 2 } else { (poly(x.abs(), y, &[(0.0, 0.0), (0.95, -0.6), (0.95, 0.6)])) as u8 }),
];

pub struct Raster {
    pub px: Vec<(i32, i32, f32, f32)>,
    pub outline: Vec<(i32, i32, f32)>,
}

pub fn render(id: usize, size: i32, angle: f32, flip: bool, out: i32) -> Raster {
    let f = HD[id.min(HD.len() - 1)].1;
    let size = size.max(2);
    let turned = (angle.rem_euclid(90.0)).abs() > 0.01;
    let side = if turned { (size as f32 * 1.415).ceil() as i32 } else { size };
    let pad = out.max(0);
    let full = side + 2 * pad;
    let c = full as f32 / 2.0;
    let half = size as f32 / 2.0;
    let (sn, cs) = (-angle.to_radians()).sin_cos();
    let mut cov = vec![0f32; (full * full) as usize];
    let mut det = vec![0f32; (full * full) as usize];
    for py in 0..full {
        for px in 0..full {
            let (mut n1, mut n2) = (0u32, 0u32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let (ox, oy) = ((px as f32 + (sx as f32 + 0.5) / 4.0 - c) / half, (py as f32 + (sy as f32 + 0.5) / 4.0 - c) / half);
                    let (mut ux, uy) = (ox * cs - oy * sn, ox * sn + oy * cs);
                    if flip {
                        ux = -ux;
                    }
                    if ux.abs() > 1.05 || uy.abs() > 1.05 {
                        continue;
                    }
                    match f(ux, uy) {
                        1 => n1 += 1,
                        2 => n2 += 1,
                        _ => {}
                    }
                }
            }
            let i = (py * full + px) as usize;
            let n = n1 + n2;
            if n > 0 {
                cov[i] = n as f32 / 16.0;
                det[i] = n2 as f32 / n as f32;
            }
        }
    }
    let lo = full / 2;
    let mut r = Raster { px: vec![], outline: vec![] };
    for py in 0..full {
        for px in 0..full {
            let i = (py * full + px) as usize;
            if cov[i] > 0.0 {
                r.px.push((px - lo, py - lo, cov[i], det[i]));
            }
        }
    }
    if out > 0 {
        let rr = out as f32;
        for py in 0..full {
            for px in 0..full {
                let mut m = 0f32;
                for dy in -out..=out {
                    for dx in -out..=out {
                        let d = ((dx * dx + dy * dy) as f32).sqrt();
                        if d > rr + 0.5 {
                            continue;
                        }
                        let (qx, qy) = (px + dx, py + dy);
                        if qx < 0 || qy < 0 || qx >= full || qy >= full {
                            continue;
                        }
                        let w = (rr + 0.5 - d).clamp(0.0, 1.0);
                        m = m.max(cov[(qy * full + qx) as usize] * w);
                    }
                }
                if m > 0.0 {
                    r.outline.push((px - lo, py - lo, m));
                }
            }
        }
    }
    r
}

pub static PATS: &[(&str, bool)] = &[
    ("Stripes", false),
    ("Stripes (vertical)", false),
    ("Diagonal /", false),
    ("Diagonal \\", false),
    ("Checker", false),
    ("Dots", false),
    ("Polka (offset)", true),
    ("Grid", false),
    ("Crosshatch", false),
    ("Zigzag", false),
    ("Waves", false),
    ("Scales", true),
    ("Bricks", true),
    ("Argyle", false),
    ("Plaid", false),
    ("Hearts", false),
    ("Stars", false),
    ("Triangles", false),
];

fn pat1(kind: usize, u: f32, v: f32, w: f32) -> f32 {
    let fr = |a: f32| a.rem_euclid(1.0);
    let (fu, fv) = (fr(u), fr(v));
    let b = |c: bool| c as u8 as f32;
    match kind {
        0 => b(fv < w),
        1 => b(fu < w),
        2 => b(fr(u + v) < w),
        3 => b(fr(u - v) < w),
        4 => b(((u.floor() + v.floor()) as i64).rem_euclid(2) == 0),
        5 => b((fu - 0.5).hypot(fv - 0.5) < w * 0.5),
        6 => {
            let row = (v * 2.0).floor();
            let uu = fr(u + if (row as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 });
            b((uu - 0.5).hypot(fr(v * 2.0) * 0.5 - 0.25) < w * 0.35)
        }
        7 => b(fu < w * 0.5 || fv < w * 0.5),
        8 => b(fr(u + v) < w * 0.5 || fr(u - v) < w * 0.5),
        9 => b(fr(v + (fu - 0.5).abs()) < w),
        10 => b(fr(v + 0.22 * (TAU * u).sin()) < w),
        11 => {
            let row = v.floor();
            let uu = fr(u + if (row as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 });
            let d = (uu - 0.5).hypot(fv);
            b((d - 0.5).abs() < w * 0.18)
        }
        12 => {
            let v2 = v * 2.0;
            let row = v2.floor();
            let uu = fr(u + if (row as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 });
            b(fr(v2) < w * 0.35 || uu < w * 0.18)
        }
        13 => b((fu - 0.5).abs() + (fv - 0.5).abs() < w * 0.5),
        14 => (b(fu < w * 0.5) + b(fv < w * 0.5)) * 0.5,
        15 => b(heart((fu - 0.5) * 2.0 / w.max(0.15), (fv - 0.5) * 2.0 / w.max(0.15))),
        16 => b(star((fu - 0.5) * 2.0 / w.max(0.15), (fv - 0.5) * 2.0 / w.max(0.15), 0.0, 0.08, 5.0, 0.98, 0.42)),
        _ => b((fu - 0.5).abs() < fv * w),
    }
}
pub fn pattern(kind: usize, x: i32, y: i32, n: i32, k: i32, w: f32) -> f32 {
    let s = k as f32 / n as f32;
    let mut a = 0.0;
    for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
        a += pat1(kind, (x as f32 + ox) * s, (y as f32 + oy) * s, w.clamp(0.02, 0.98));
    }
    a / 4.0
}
pub fn repeats(kind: usize, n: i32, size: i32) -> i32 {
    let k = ((n as f32 / size.max(2) as f32).round() as i32).max(1);
    if PATS[kind.min(PATS.len() - 1)].1 && k % 2 == 1 { k + 1 } else { k }
}
