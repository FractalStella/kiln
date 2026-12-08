use super::model::Brush;
use super::settings::{CSP, DIR, Dyn, FADE, PC, PRESS, PS, RAND, ROT, SPEED, TILT, WHEEL};
use super::tips::Mask;

#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub p: f32,
    pub tilt: f32,
    pub az: f32,
    pub speed: f32,
}

pub fn path(which: u8, w: f32, h: f32) -> Vec<Pt> {
    let band = h * 0.5;
    let cy = band * (which as f32 + 0.5);
    let n = 900;
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let x = w * (0.07 + 0.86 * u);
            let y = cy + (u * std::f32::consts::TAU * 1.0).sin() * band * 0.22 * (1.0 - 0.3 * u);
            let speed = 0.25 + 0.6 * (u * std::f32::consts::PI).sin();
            if which == 0 {
                Pt { x, y, p: (u * std::f32::consts::PI).sin().powf(0.9), tilt: 0.0, az: 0.0, speed }
            } else {
                Pt { x, y, p: 0.65, tilt: u, az: std::f32::consts::FRAC_PI_4 * 3.0, speed }
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub alpha: f32,
    pub angle: f32,
    pub round: f32,
    pub fx: bool,
    pub fy: bool,
    pub col: [f32; 3],
    pub g: (f32, f32),
    pub depth: f32,
    pub stroke: u8,
    pub dual: bool,
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub main: [f32; 3],
    pub second: [f32; 3],
    pub bg: u8,
}

pub fn background(bg: u8, x: f32, y: f32, w: f32, h: f32) -> [f32; 3] {
    match bg {
        1 => [0.11, 0.1, 0.1],
        2 => {
            let k = ((x / w * 5.0) as i32 + (y / h * 2.0) as i32 * 0) % 5;
            [[0.95, 0.83, 0.3], [0.33, 0.62, 0.86], [0.92, 0.42, 0.38], [0.45, 0.75, 0.48], [0.96, 0.95, 0.92]][k as usize]
        }
        _ => [0.965, 0.955, 0.94],
    }
}

fn hsv_jitter(c: [f32; 3], dh: f32, ds: f32, dv: f32) -> [f32; 3] {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let mut h = if d < 1e-5 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    let mut s = if mx > 0.0 { d / mx } else { 0.0 };
    let mut v = mx;
    h = (h + dh).rem_euclid(1.0);
    s = (s + ds).clamp(0.0, 1.0);
    v = (v + dv).clamp(0.0, 1.0);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn sources(app: u8, d: Dyn) -> u8 {
    if app != PS {
        return d.src;
    }
    let one = [FADE, PRESS, TILT, WHEEL, ROT, DIR].into_iter().find(|b| d.src & b != 0).unwrap_or(0);
    one | (d.src & RAND)
}
fn dynf(app: u8, d: Dyn, pt: &Pt, r: f32, idx: usize, fade: f32) -> f32 {
    let src = sources(app, d);
    let k = |x: f32| d.min + (1.0 - d.min) * x.clamp(0.0, 1.0).powf(d.curve.max(0.05));
    let mut v = 1.0;
    if src & PRESS != 0 {
        v *= k(pt.p);
    }
    if src & TILT != 0 {
        v *= k(pt.tilt);
    }
    if src & SPEED != 0 {
        v *= k(1.0 - pt.speed);
    }
    if src & FADE != 0 {
        v *= 1.0 - (1.0 - d.min) * (idx as f32 / fade.max(1.0)).min(1.0);
    }
    if src & RAND != 0 {
        v *= 1.0 - d.jitter * r;
    }
    v
}

pub fn plan(app: u8, b: &Brush, w: f32, h: f32, scale: f32, look: &Look) -> [Vec<Dab>; 2] {
    let mut made = plan_strokes(app, b, w, h, scale, look, &[path(0, w, h), path(1, w, h)]).into_iter();
    [made.next().unwrap_or_default(), made.next().unwrap_or_default()]
}

pub fn plan_strokes(app: u8, b: &Brush, w: f32, h: f32, scale: f32, look: &Look, strokes: &[Vec<Pt>]) -> Vec<Vec<Dab>> {
    let mut all: Vec<Vec<Dab>> = vec![];
    for (number, pts) in strokes.iter().enumerate() {
        let st = (number % 2) as u8;
        let mut out = [vec![], vec![]];
        if pts.is_empty() {
            all.push(vec![]);
            continue;
        }
        let mut rng = Rng(0x2545_F491 ^ (number as u32 + 1).wrapping_mul(0x9E37_79B9));
        let mut len = vec![0.0f32; pts.len()];
        for i in 1..pts.len() {
            len[i] = len[i - 1] + ((pts[i].x - pts[i - 1].x).powi(2) + (pts[i].y - pts[i - 1].y).powi(2)).sqrt();
        }
        let total = *len.last().unwrap_or(&1.0);
        let size = b.num(app, "size") * scale;
        let spacing_pct = match (app, b.pick(app, "gap_mode")) {
            (CSP, 0) => 4.0,
            (CSP, 1) => 10.0,
            (CSP, 2) => 25.0,
            _ => b.num(app, "spacing"),
        };
        let flow = b.num(app, "flow") / 100.0;
        let fade = b.num(app, "fade_steps");
        let (sz_d, op_d, fl_d, an_d, ro_d, sc_d, gd_d) = (
            b.dynm(app, "size_dyn"),
            b.dynm(app, "opacity_dyn"),
            b.dynm(app, "flow_dyn"),
            b.dynm(app, "angle_dyn"),
            b.dynm(app, "roundness_dyn"),
            b.dynm(app, "scatter_dyn"),
            b.dynm(app, "grain_depth_dyn"),
        );
        let stroke_rand = rng.f();
        let (sh, ss, sv) = (
            (rng.f() - 0.5) * b.num(app, "pc_stroke_hue") / 100.0,
            (rng.f() - 0.5) * b.num(app, "pc_stroke_sat") / 100.0,
            (rng.f() - 0.5) * (b.num(app, "pc_stroke_bri") - b.num(app, "pc_stroke_dark")) / 100.0,
        );
        let per_tip = b.on(app, "color_per_tip") || app == PC;
        let stroke_jit = [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5];
        let (ts, te) = (b.num(app, "taper_start") / 100.0 * 0.45, b.num(app, "taper_end") / 100.0 * 0.45);
        let charge = if app == PC {
            b.num(app, "pc_charge") / 100.0
        } else if app == PS && b.on(app, "mix_on") {
            b.num(app, "paint_amount") / 100.0
        } else {
            1.0
        };
        let mut at = 0.0f32;
        let mut i = 0usize;
        let mut idx = 0usize;
        while at <= total && idx < 6000 {
            while i + 1 < pts.len() && len[i + 1] < at {
                i += 1;
            }
            let pt = pts[i];
            let nx = pts[(i + 1).min(pts.len() - 1)];
            let pv = pts[i.saturating_sub(1)];
            let dir = (nx.y - pv.y).atan2(nx.x - pv.x);
            let u = at / total.max(1.0);
            let rnd = rng.f();
            let mut s = size * dynf(app, sz_d, &pt, rnd, idx, fade);
            if app == PS && sources(app, sz_d) & TILT != 0 {
                s *= 1.0 + pt.tilt * b.num(app, "tilt_scale") / 100.0;
            }
            if app == PC {
                s *= 1.0 - b.num(app, "pc_taper_pressure") / 100.0 * 0.0;
            }
            let k = {
                let a = if ts > 0.0 { (u / ts).min(1.0) } else { 1.0 };
                let e = if te > 0.0 { ((1.0 - u) / te).min(1.0) } else { 1.0 };
                a.min(e)
            };
            let mut alpha = flow * dynf(app, fl_d, &pt, rng.f(), idx, fade) * dynf(app, op_d, &pt, rng.f(), idx, fade);
            if k < 1.0 {
                if app == PC {
                    let sharp = 0.4 + b.num(app, "pc_taper_tip") / 100.0 * 1.6;
                    let kk = k.powf(sharp);
                    if b.on(app, "taper_size") {
                        s *= 1.0 - b.num(app, "pc_taper_size") / 100.0 * (1.0 - kk);
                    }
                    alpha *= 1.0 - b.num(app, "pc_taper_opacity") / 100.0 * (1.0 - kk);
                } else if app == CSP {
                    if b.on(app, "taper_size") {
                        s *= k;
                    }
                    if b.on(app, "taper_opacity") || b.on(app, "taper_density") {
                        alpha *= k;
                    }
                }
            }
            if app == PC {
                alpha *= 1.0 - b.num(app, "pc_falloff") / 100.0 * u;
            }
            if charge < 1.0 {
                alpha *= (-at / (charge.max(0.02) * total * 0.8)).exp().max(0.0);
            }
            if app == PC {
                alpha *= 1.0 - b.num(app, "pc_dilution") / 100.0 * 0.6;
            }
            if app == CSP && b.on(app, "mix_on") {
                alpha *= 0.4 + 0.6 * b.num(app, "paint_density") / 100.0;
            }
            let s = s.max(0.3);
            let mut ang = b.num(app, "angle").to_radians();
            let asrc = sources(app, an_d);
            if app == CSP && b.on(app, "follow_line") {
                ang += dir;
            }
            if app != PC {
                if asrc & DIR != 0 {
                    ang += dir;
                }
                if asrc & TILT != 0 {
                    ang += pt.az;
                }
                if asrc & PRESS != 0 {
                    ang += (1.0 - pt.p) * std::f32::consts::PI * (1.0 - an_d.min);
                }
                if asrc & RAND != 0 {
                    ang += (rng.f() - 0.5) * std::f32::consts::TAU * an_d.jitter;
                }
            }
            if app == PC {
                let r = b.num(app, "pc_rotation") / 100.0;
                if r > 0.0 {
                    ang += dir * r;
                }
                if b.on(app, "pc_azimuth") {
                    ang += pt.az;
                }
                if b.on(app, "pc_randomized") {
                    ang += stroke_rand * std::f32::consts::TAU;
                }
                ang += (rng.f() - 0.5) * std::f32::consts::TAU * (b.num(app, "scatter") / 100.0).min(1.0);
            }
            if app == CSP && b.pick(app, "thick_dir") == 1 {
                ang += std::f32::consts::FRAC_PI_2;
            }
            let mut round = b.num(app, "roundness") / 100.0 * dynf(app, ro_d, &pt, rng.f(), idx, fade);
            if app == PS {
                let mn = ro_d.min;
                round = round.max(mn * b.num(app, "roundness") / 100.0);
            }
            let fx = b.on(app, "flip_x") ^ (b.on(app, "flip_x_jit") && rng.f() < 0.5);
            let fy = b.on(app, "flip_y") ^ (b.on(app, "flip_y_jit") && rng.f() < 0.5);
            let mut col = look.main;
            let fg = b.dynm(app, "fgbg_dyn");
            if fg.src != 0 {
                let t = 1.0 - dynf(app, fg, &pt, rng.f(), idx, fade);
                col = [0, 1, 2].map(|c| col[c] + (look.second[c] - col[c]) * t);
            }
            let j = if per_tip { [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5] } else { stroke_jit };
            let mut dh = j[0] * b.num(app, "hue_jit") / 100.0 + sh;
            let mut ds = j[1] * b.num(app, "sat_jit") / 100.0 * 2.0 + ss + b.num(app, "purity") / 100.0;
            let mut dv = j[2] * b.num(app, "bri_jit") / 100.0 * 2.0 + sv - rng.f() * b.num(app, "pc_dark_jit") / 100.0;
            if app == PC {
                dh += pt.p * b.num(app, "pc_press_hue") / 200.0 + pt.tilt * b.num(app, "pc_tilt_hue") / 200.0;
                ds += pt.p * b.num(app, "pc_press_sat") / 100.0 + pt.tilt * b.num(app, "pc_tilt_sat") / 100.0;
                dv += pt.p * b.num(app, "pc_press_bri") / 100.0 + pt.tilt * b.num(app, "pc_tilt_bri") / 100.0;
                let sec = (pt.p * b.num(app, "pc_press_sec") + pt.tilt * b.num(app, "pc_tilt_sec") + rng.f() * b.num(app, "pc_stroke_sec"))
                    / 100.0;
                col = [0, 1, 2].map(|c| col[c] + (look.second[c] - col[c]) * sec.min(1.0));
            }
            if dh != 0.0 || ds != 0.0 || dv != 0.0 {
                col = hsv_jitter(col, dh, ds, dv);
            }
            let pick = match app {
                CSP if b.on(app, "mix_on") => 1.0 - b.num(app, "paint_amount") / 100.0 * 0.8,
                PS if b.on(app, "mix_on") => b.num(app, "ps_wet") / 100.0 * b.num(app, "ps_mix") / 100.0,
                PC => b.num(app, "pc_pull") / 100.0 * 0.7 + b.num(app, "pc_dilution") / 100.0 * 0.3,
                _ => 0.0,
            };
            if pick > 0.0 {
                let bgc = background(look.bg, pt.x, pt.y, w, h);
                col = [0, 1, 2].map(|c| col[c] + (bgc[c] - col[c]) * pick.min(1.0) * (at / total).min(1.0).sqrt());
            }
            let depth = b.num(app, "grain_depth") / 100.0
                * dynf(app, gd_d, &pt, rng.f(), idx, fade)
                * (1.0 + b.num(app, "pc_press_bleed") / 100.0 * (1.0 - pt.p) + b.num(app, "pc_tilt_bleed") / 100.0 * pt.tilt);
            let mut n = b.num(app, "count").round().max(1.0) as i32;
            let cj = b.num(app, "count_jitter") / 100.0;
            if cj > 0.0 {
                n = (n as f32 * (1.0 - cj * rng.f())).round().max(1.0) as i32;
            }
            let (nx_, ny_) = (-dir.sin(), dir.cos());
            for _ in 0..n {
                let (mut x, mut y) = (pt.x, pt.y);
                if app == PS {
                    let sc = b.num(app, "scatter") / 100.0 * dynf(app, sc_d, &pt, rng.f(), idx, fade);
                    let o = (rng.f() * 2.0 - 1.0) * sc * s;
                    x += nx_ * o;
                    y += ny_ * o;
                    if b.on(app, "scatter_both") {
                        let o2 = (rng.f() * 2.0 - 1.0) * sc * s;
                        x += dir.cos() * o2;
                        y += dir.sin() * o2;
                    }
                }
                if app == PC {
                    let jt = b.num(app, "pc_jitter") / 100.0;
                    if jt > 0.0 {
                        let o = (rng.f() * 2.0 - 1.0) * jt * s * 1.5;
                        x += nx_ * o;
                        y += ny_ * o;
                    }
                }
                let g = if b.on(app, "grain_moving") { (x, y) } else { (0.0, 0.0) };
                if app == CSP && b.on(app, "spray_on") {
                    let sd = b.dynm(app, "spray_density_dyn");
                    let k = (b.num(app, "spray_density") * dynf(app, sd, &pt, rng.f(), idx, fade)).round().max(1.0) as i32;
                    let ps = s * b.num(app, "spray_size") / 100.0 * dynf(app, b.dynm(app, "spray_size_dyn"), &pt, rng.f(), idx, fade);
                    let ex = 0.5 + b.num(app, "spray_dev") / 100.0 * 2.0;
                    for _ in 0..k {
                        let (a, rr) = (rng.f() * std::f32::consts::TAU, rng.f().powf(ex) * s * 0.5);
                        let pa = match b.pick(app, "spray_dir") {
                            1 => rng.f() * std::f32::consts::TAU,
                            2 => dir,
                            _ => ang,
                        };
                        out[st as usize].push(Dab {
                            x: x + a.cos() * rr,
                            y: y + a.sin() * rr,
                            r: (ps * 0.5).max(0.3),
                            alpha,
                            angle: pa,
                            round,
                            fx,
                            fy,
                            col,
                            g,
                            depth,
                            stroke: st,
                            dual: false,
                        });
                    }
                } else {
                    out[st as usize].push(Dab {
                        x,
                        y,
                        r: s * 0.5,
                        alpha,
                        angle: ang,
                        round,
                        fx,
                        fy,
                        col,
                        g,
                        depth,
                        stroke: st,
                        dual: false,
                    });
                }
            }
            at += (spacing_pct / 100.0 * s).max(0.5);
            idx += 1;
        }
        if b.on(app, "dual_on") {
            let ds = (b.num(app, "dual_size") * scale).max(0.6);
            let step = (b.num(app, "dual_spacing") / 100.0 * ds).max(0.6);
            let mut at = 0.0;
            let mut i = 0;
            while at <= total {
                while i + 1 < pts.len() && len[i + 1] < at {
                    i += 1;
                }
                let pt = pts[i];
                let sc = if app == PS { b.num(app, "dual_scatter") / 100.0 * ds } else { 0.0 };
                for _ in 0..b.num(app, "dual_count").max(1.0) as i32 {
                    let o = (rng.f() * 2.0 - 1.0) * sc;
                    out[st as usize].push(Dab {
                        x: pt.x,
                        y: pt.y + o,
                        r: ds * 0.5,
                        alpha: 1.0,
                        angle: rng.f() * std::f32::consts::TAU,
                        round: 1.0,
                        fx: b.on(app, "dual_flip") && rng.f() < 0.5,
                        fy: false,
                        col: [0.0; 3],
                        g: (0.0, 0.0),
                        depth: 0.0,
                        stroke: st,
                        dual: true,
                    });
                }
                at += step;
            }
        }
        all.push(std::mem::take(&mut out[st as usize]));
    }
    all
}

pub struct Buf {
    pub w: usize,
    pub h: usize,
    pub a: Vec<f32>,
    pub c: Vec<[f32; 3]>,
    pub dual: Vec<f32>,
}
impl Buf {
    pub fn new(w: usize, h: usize) -> Buf {
        Buf { w, h, a: vec![0.0; w * h], c: vec![[0.0; 3]; w * h], dual: vec![0.0; w * h] }
    }
}

pub struct Pics {
    pub tip: Mask,
    pub grain: Mask,
    pub dual: Mask,
}

fn grain_at(app: u8, b: &Brush, g: &Mask, x: f32, y: f32, d: &Dab) -> f32 {
    let sc = (b.num(app, "grain_scale") / 100.0).max(0.01) * 1.0;
    let rot = b.num(app, "grain_rotation").to_radians();
    let (s, c) = rot.sin_cos();
    let mv = if app == PC { b.num(app, "pc_grain_movement") / 100.0 } else { 1.0 };
    let (px, py) = (x - d.g.0 * mv, y - d.g.1 * mv);
    let (rx, ry) = (px * c - py * s, px * s + py * c);
    let mut v = g.sample(rx / (g.w as f32 * sc), ry / (g.h as f32 * sc), true);
    if b.on(app, "grain_invert") {
        v = 1.0 - v;
    }
    let con = 1.0 + b.num(app, "grain_contrast") / 50.0 * if b.on(app, "grain_emph") { 1.6 } else { 1.0 };
    v = ((v - 0.5) * con + 0.5 + b.num(app, "grain_brightness") / 300.0).clamp(0.0, 1.0);
    v
}

pub fn paint(app: u8, b: &Brush, pics: &Pics, buf: &mut Buf, dabs: &[Dab]) {
    let round_tip = app != PC && b.pick(app, "tip_kind") == 1;
    let hard = b.num(app, "hardness") / 100.0;
    let grain_on = b.on(app, "grain_on");
    let mode = if app == PC { b.pick(app, "pc_render") } else { 0 };
    let tblend = b.pick(app, "grain_blend");
    let aa = if app == CSP { b.pick(app, "antialias") } else { 2 };
    for d in dabs {
        let ext = d.r * 1.42 + 1.0;
        let (x0, x1) = (((d.x - ext).floor() as i32).max(0), ((d.x + ext).ceil() as i32).min(buf.w as i32 - 1));
        let (y0, y1) = (((d.y - ext).floor() as i32).max(0), ((d.y + ext).ceil() as i32).min(buf.h as i32 - 1));
        let (s, c) = d.angle.sin_cos();
        let ry = (d.r * d.round).max(0.3);
        let tip = if d.dual { &pics.dual } else { &pics.tip };
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
                let mut lx = (dx * c + dy * s) / d.r;
                let mut ly = (-dx * s + dy * c) / ry;
                if d.fx {
                    lx = -lx;
                }
                if d.fy {
                    ly = -ly;
                }
                if lx.abs() > 1.0 || ly.abs() > 1.0 {
                    continue;
                }
                let mut m = if round_tip && !d.dual {
                    let rr = (lx * lx + ly * ly).sqrt();
                    let edge = 1.0 / d.r.max(0.5);
                    if hard >= 0.999 {
                        ((1.0 - rr) / edge + 0.5).clamp(0.0, 1.0)
                    } else {
                        ((1.0 - rr) / (1.0 - hard).max(edge)).clamp(0.0, 1.0).powf(1.4)
                    }
                } else {
                    tip.sample(lx * 0.5 + 0.5, ly * 0.5 + 0.5, false)
                };
                if b.on(app, "pc_invert_shape") && !d.dual {
                    m = if lx * lx + ly * ly <= 1.0 { 1.0 - m } else { 0.0 };
                }
                if m <= 0.002 {
                    continue;
                }
                let i = y as usize * buf.w + x as usize;
                if d.dual {
                    buf.dual[i] = buf.dual[i].max(m);
                    continue;
                }
                if aa == 0 {
                    m = if m > 0.5 { 1.0 } else { 0.0 };
                }
                if grain_on {
                    let g = grain_at(app, b, &pics.grain, x as f32, y as f32, d);
                    let dep = d.depth.min(1.0);
                    m = match tblend {
                        1 => (m - (1.0 - g) * dep).max(0.0),
                        2 => m.min(1.0 - dep + g * dep),
                        3 => {
                            let o = if g < 0.5 { 2.0 * m * g } else { 1.0 - 2.0 * (1.0 - m) * (1.0 - g) };
                            m + (o - m) * dep
                        }
                        4 => (m / (1.0 - g * 0.9 * dep)).min(1.0),
                        5 => (1.0 - (1.0 - m) / (g * dep + (1.0 - dep)).max(0.05)).max(0.0),
                        6 => (m + g * dep - dep).max(0.0),
                        7 | 8 | 9 => (((m + g) - 1.0) * (1.0 + 3.0 * dep) + 0.5 - 0.5 * (1.0 - dep)).clamp(0.0, 1.0),
                        10 => {
                            if g * dep > (1.0 - m) {
                                m
                            } else {
                                m * (1.0 - dep)
                            }
                        }
                        _ => m * (1.0 - dep + g * dep),
                    };
                }
                let m = (m * d.alpha).min(1.0);
                if m <= 0.0 {
                    continue;
                }
                let a = buf.a[i];
                match mode {
                    1 | 4 => {
                        let na = a.max(m);
                        let sc = if a > 0.0 { [0, 1, 2].map(|k| buf.c[i][k] / a) } else { d.col };
                        let t = if mode == 4 { m * 0.5 } else { m };
                        let col = [0, 1, 2].map(|k| sc[k] + (d.col[k] - sc[k]) * t);
                        buf.c[i] = col.map(|v| v * na);
                        buf.a[i] = na;
                    }
                    2 | 5 => {
                        let m = (m * 1.6).min(1.0);
                        let col = if mode == 5 && a > 0.0 { [0, 1, 2].map(|k| d.col[k] * 0.6 + buf.c[i][k] / a * 0.4) } else { d.col };
                        for k in 0..3 {
                            buf.c[i][k] = col[k] * m + buf.c[i][k] * (1.0 - m);
                        }
                        buf.a[i] = m + a * (1.0 - m);
                    }
                    _ => {
                        for k in 0..3 {
                            buf.c[i][k] = d.col[k] * m + buf.c[i][k] * (1.0 - m);
                        }
                        buf.a[i] = m + a * (1.0 - m);
                    }
                }
            }
        }
    }
}

fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0; w * h];
    let mut out = vec![0.0; w * h];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let mut s: f32 = (0..=r).map(|i| row[i.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
        for x in 0..w {
            tmp[y * w + x] = s * k;
            s += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
        }
    }
    for x in 0..w {
        let mut s: f32 = (0..=r).map(|i| tmp[i.min(h - 1) * w + x]).sum::<f32>() + tmp[x] * r as f32;
        for y in 0..h {
            out[y * w + x] = s * k;
            s += tmp[(y + r + 1).min(h - 1) * w + x] - tmp[y.saturating_sub(r) * w + x];
        }
    }
    out
}

fn blend(mode: usize, s: f32, d: f32) -> f32 {
    match mode {
        1 => s.min(d),
        2 => s * d,
        3 => {
            if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - d) / s).min(1.0)
            }
        }
        4 => (s + d - 1.0).max(0.0),
        5 => s.max(d),
        6 => 1.0 - (1.0 - s) * (1.0 - d),
        7 => {
            if s >= 1.0 {
                1.0
            } else {
                (d / (1.0 - s)).min(1.0)
            }
        }
        8 => (s + d).min(1.0),
        9 => {
            if d < 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        10 => (1.0 - 2.0 * s) * d * d + 2.0 * s * d,
        11 => {
            if s < 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        12 => (s - d).abs(),
        _ => s,
    }
}

pub fn compose(app: u8, b: &Brush, bufs: &[Buf], look: &Look, done: &[bool], scale: f32) -> Vec<u8> {
    let (w, h) = (bufs[0].w, bufs[0].h);
    let mut out = vec![0u8; w * h * 4];
    let op = b.num(app, "opacity") / 100.0;
    let mode = if app == PC { b.pick(app, "pc_render") } else { 0 };
    let blend_mode = b.pick(app, "blend");
    let dual_on = b.on(app, "dual_on");
    let dmode = b.pick(app, "dual_blend");
    let noise = app == PS && b.on(app, "noise");
    let mut done_a: Vec<(Vec<f32>, Vec<f32>)> = vec![];
    for (si, buf) in bufs.iter().enumerate() {
        let mut a: Vec<f32> = buf.a.clone();
        if dual_on {
            for i in 0..a.len() {
                let d = buf.dual[i];
                a[i] = match dmode {
                    1 => a[i].min(d),
                    6 => {
                        if a[i] + d > 1.0 {
                            a[i]
                        } else {
                            0.0
                        }
                    }
                    7 => ((a[i] + d - 1.0).max(0.0) * 2.0).min(1.0),
                    _ => a[i] * d,
                };
            }
        }
        let mut dark = vec![0.0f32; a.len()];
        let need_blur = (app == PS && b.on(app, "ps_wet_edges"))
            || (app == CSP && b.on(app, "wc_on") && (done[si] || !b.on(app, "wc_release")))
            || (app == PC && (b.num(app, "pc_wet_edges") > 0.0 || b.num(app, "pc_burnt") > 0.0));
        if need_blur {
            let rad =
                if app == CSP { (b.num(app, "wc_range") * scale).max(1.0) } else { (b.num(app, "size") * scale * 0.18).max(1.5) } as usize;
            let bl = box_blur(&a, w, h, rad);
            for i in 0..a.len() {
                if a[i] <= 0.0 {
                    continue;
                }
                let edge = ((a[i] - bl[i]) * 3.0).clamp(0.0, 1.0);
                match app {
                    PS => {
                        a[i] *= 0.5 + 0.5 * edge;
                        dark[i] = edge * 0.15;
                    }
                    CSP => {
                        a[i] *= 1.0 - b.num(app, "wc_opacity") / 100.0 * (1.0 - edge);
                        dark[i] = edge * b.num(app, "wc_dark") / 100.0 * 0.6;
                    }
                    _ => {
                        let wet = b.num(app, "pc_wet_edges") / 100.0;
                        a[i] = a[i] * (1.0 - wet * 0.5) + bl[i] * wet * 0.5;
                        dark[i] = edge * b.num(app, "pc_burnt") / 100.0 * 0.7;
                    }
                }
            }
            if app == CSP && b.num(app, "wc_blur") > 0.0 {
                a = box_blur(&a, w, h, (b.num(app, "wc_blur") * scale) as usize);
            }
        }
        done_a.push((a, dark));
    }
    for y in 0..h {
        let si = (y * bufs.len() / h).min(bufs.len() - 1);
        let buf = &bufs[si];
        let (a, dark) = &done_a[si];
        for x in 0..w {
            let i = y * w + x;
            let o = i * 4;
            let mut al = a[i];
            if noise && al > 0.02 && al < 0.98 {
                let n = (((x * 7919 + y * 104_729) ^ (x * y)) % 97) as f32 / 97.0;
                al *= 0.6 + 0.8 * n;
            }
            al = if mode == 3 { al * op } else { al.min(op) }.clamp(0.0, 1.0);
            let col = if buf.a[i] > 0.0 { [0, 1, 2].map(|k| (buf.c[i][k] / buf.a[i] * (1.0 - dark[i])).clamp(0.0, 1.0)) } else { [0.0; 3] };
            if look.bg == 3 {
                out[o..o + 4].copy_from_slice(&[
                    (col[0] * 255.0) as u8,
                    (col[1] * 255.0) as u8,
                    (col[2] * 255.0) as u8,
                    (al * 255.0) as u8,
                ]);
                continue;
            }
            let under = background(look.bg, x as f32, y as f32, w as f32, h as f32);
            let res: [f32; 3] = match blend_mode {
                17 => under,
                18 => [0, 1, 2].map(|k| under[k] + (1.0 - under[k]) * al),
                m => [0, 1, 2].map(|k| {
                    let bl = blend(m, col[k], under[k]);
                    under[k] + (bl - under[k]) * al
                }),
            };
            out[o..o + 4].copy_from_slice(&[
                (res[0].clamp(0.0, 1.0) * 255.0) as u8,
                (res[1].clamp(0.0, 1.0) * 255.0) as u8,
                (res[2].clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
    }
    out
}

pub fn render(app: u8, b: &Brush, w: usize, h: usize, look: &Look) -> Vec<u8> {
    let scale = (h as f32 * 0.16 / b.num(app, "size").max(1.0)).min(1.0);
    let pics = Pics { tip: b.mask(0), grain: b.mask(1), dual: b.mask(2) };
    let plan = plan(app, b, w as f32, h as f32, scale, look);
    let mut bufs = [Buf::new(w, h), Buf::new(w, h)];
    for (k, buf) in bufs.iter_mut().enumerate() {
        paint(app, b, &pics, buf, &plan[k]);
    }
    compose(app, b, &bufs, look, &[true, true], scale)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/brushes/tabs/brushes/engine/tests.rs"]
mod tests;
