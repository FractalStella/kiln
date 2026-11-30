type M = [f32; 6];
type Pt = (f32, f32);
#[derive(Clone)]
struct Paint {
    fill: Option<[u8; 3]>,
    stroke: Option<[u8; 3]>,
    sw: f32,
    op: f32,
    fade: Option<usize>,
}

#[derive(Default)]
struct Fading {
    id: String,
    round: bool,
    line: [f32; 4],
    stops: Vec<(f32, [u8; 3], f32)>,
}

impl Fading {
    fn at(&self, t: f32) -> ([u8; 3], f32) {
        let t = t.clamp(0.0, 1.0);
        let Some(first) = self.stops.first() else { return ([0, 0, 0], 1.0) };
        let mut low = first;
        for stop in &self.stops {
            if stop.0 >= t {
                let share = if stop.0 > low.0 { ((t - low.0) / (stop.0 - low.0)).clamp(0.0, 1.0) } else { 1.0 };
                let mix = |a: f32, b: f32| a + (b - a) * share;
                let colour = std::array::from_fn(|i| mix(low.1[i] as f32, stop.1[i] as f32).round() as u8);
                return (colour, mix(low.2, stop.2));
            }
            low = stop;
        }
        (low.1, low.2)
    }
}

fn read_fades(svg: &str) -> Vec<Fading> {
    let mut found: Vec<Fading> = vec![];
    let mut open = false;
    for piece in svg.split('<').skip(1) {
        let tag = piece.split('>').next().unwrap_or("").trim_end_matches('/');
        let (name, rest) = tag.find(char::is_whitespace).map_or((tag, ""), |i| (&tag[..i], &tag[i..]));
        let at = attrs(rest);
        let get = |k: &str| at.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        match name {
            "linearGradient" | "radialGradient" => {
                let number = |k: &str, usual: f32| get(k).and_then(num1).unwrap_or(usual);
                found.push(Fading {
                    id: get("id").unwrap_or("").to_string(),
                    round: name == "radialGradient",
                    line: [number("x1", 0.0), number("y1", 0.0), number("x2", 1.0), number("y2", 0.0)],
                    stops: vec![],
                });
                open = true;
            }
            "stop" if open => {
                if let Some(last) = found.last_mut() {
                    let offset = get("offset").and_then(num1).unwrap_or(0.0);
                    let colour = get("stop-color").and_then(color).flatten().unwrap_or([0, 0, 0]);
                    let alpha = get("stop-opacity").and_then(num1).unwrap_or(1.0);
                    last.stops.push((offset, colour, alpha));
                }
            }
            "/linearGradient" | "/radialGradient" => open = false,
            _ => {}
        }
    }
    found
}

fn mul(a: &M, b: &M) -> M {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}
fn apply(m: &M, p: Pt) -> Pt {
    (m[0] * p.0 + m[2] * p.1 + m[4], m[1] * p.0 + m[3] * p.1 + m[5])
}
fn nums(s: &str) -> Vec<f32> {
    let mut out = vec![];
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() || b[i] == '-' || b[i] == '+' || b[i] == '.' {
            let st = i;
            i += 1;
            let mut dot = b[st] == '.';
            while i < b.len()
                && (b[i].is_ascii_digit()
                    || (b[i] == '.' && !dot)
                    || ((b[i] == 'e' || b[i] == 'E') && i + 1 < b.len() && (b[i + 1].is_ascii_digit() || b[i + 1] == '-')))
            {
                if b[i] == '.' {
                    dot = true;
                }
                if (b[i] == 'e' || b[i] == 'E') && i + 1 < b.len() {
                    i += 1;
                }
                i += 1;
            }
            if let Ok(v) = b[st..i].iter().collect::<String>().parse::<f32>() {
                out.push(v);
            }
        } else {
            i += 1;
        }
    }
    out
}
fn num1(s: &str) -> Option<f32> {
    nums(s).first().copied()
}
fn parse_transform(s: &str) -> M {
    let mut m: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut rest = s;
    while let Some(p) = rest.find('(') {
        let name = rest[..p].trim().trim_start_matches(',').trim();
        let Some(e) = rest[p..].find(')') else { break };
        let a = nums(&rest[p + 1..p + e]);
        rest = &rest[p + e + 1..];
        let t: M = match (name, a.as_slice()) {
            ("translate", [x]) => [1.0, 0.0, 0.0, 1.0, *x, 0.0],
            ("translate", [x, y, ..]) => [1.0, 0.0, 0.0, 1.0, *x, *y],
            ("scale", [x]) => [*x, 0.0, 0.0, *x, 0.0, 0.0],
            ("scale", [x, y, ..]) => [*x, 0.0, 0.0, *y, 0.0, 0.0],
            ("rotate", [d]) => {
                let r = d.to_radians();
                [r.cos(), r.sin(), -r.sin(), r.cos(), 0.0, 0.0]
            }
            ("rotate", [d, cx, cy]) => {
                let r = d.to_radians();
                let rot: M = [r.cos(), r.sin(), -r.sin(), r.cos(), 0.0, 0.0];
                mul(&mul(&[1.0, 0.0, 0.0, 1.0, *cx, *cy], &rot), &[1.0, 0.0, 0.0, 1.0, -cx, -cy])
            }
            ("matrix", [a, b, c, d, e, f]) => [*a, *b, *c, *d, *e, *f],
            _ => continue,
        };
        m = mul(&m, &t);
    }
    m
}
fn color(s: &str) -> Option<Option<[u8; 3]>> {
    let t = s.trim().to_lowercase();
    match t.as_str() {
        "none" | "transparent" => return Some(None),
        "black" | "currentcolor" => return Some(Some([0, 0, 0])),
        "white" => return Some(Some([255, 255, 255])),
        "red" => return Some(Some([255, 0, 0])),
        "green" => return Some(Some([0, 128, 0])),
        "lime" => return Some(Some([0, 255, 0])),
        "blue" => return Some(Some([0, 0, 255])),
        "yellow" => return Some(Some([255, 255, 0])),
        "orange" => return Some(Some([255, 165, 0])),
        "gray" | "grey" => return Some(Some([128, 128, 128])),
        "purple" => return Some(Some([128, 0, 128])),
        "cyan" | "aqua" => return Some(Some([0, 255, 255])),
        "magenta" | "fuchsia" => return Some(Some([255, 0, 255])),
        _ => {}
    }
    if let Some(h) = t.strip_prefix('#') {
        let v: Vec<u8> = h.chars().filter_map(|c| c.to_digit(16).map(|d| d as u8)).collect();
        return match v.len() {
            3 | 4 => Some(Some([v[0] * 17, v[1] * 17, v[2] * 17])),
            6 | 8 => Some(Some([v[0] * 16 + v[1], v[2] * 16 + v[3], v[4] * 16 + v[5]])),
            _ => None,
        };
    }
    if t.starts_with("rgb") {
        let n = nums(&t);
        if n.len() >= 3 {
            let pct = t.contains('%');
            let f = |v: f32| if pct { (v * 2.55).round() as u8 } else { v.round().clamp(0.0, 255.0) as u8 };
            return Some(Some([f(n[0]), f(n[1]), f(n[2])]));
        }
    }
    if t.starts_with("url(") {
        return Some(Some([128, 128, 128]));
    }
    None
}

fn flatten_path(d: &str, m: &M) -> Vec<(Vec<Pt>, bool)> {
    let mut out: Vec<(Vec<Pt>, bool)> = vec![];
    let mut cur: Vec<Pt> = vec![];
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut lcx, mut lcy) = (0.0f32, 0.0f32);
    let mut last = ' ';
    let toks: Vec<(char, Vec<f32>)> = {
        let mut v = vec![];
        let mut i = 0;
        let b: Vec<char> = d.chars().collect();
        while i < b.len() {
            if b[i].is_ascii_alphabetic() && b[i] != 'e' && b[i] != 'E' {
                let c = b[i];
                let st = i + 1;
                i += 1;
                while i < b.len() && !(b[i].is_ascii_alphabetic() && b[i] != 'e' && b[i] != 'E') {
                    i += 1;
                }
                v.push((c, nums(&b[st..i].iter().collect::<String>())));
            } else {
                i += 1;
            }
        }
        v
    };
    let push = |cur: &mut Vec<Pt>, p: Pt| cur.push(apply(m, p));
    for (c, a) in toks {
        let rel = c.is_ascii_lowercase();
        let cu = c.to_ascii_uppercase();
        let per = match cu {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'C' => 6,
            'S' | 'Q' => 4,
            'A' => 7,
            _ => 0,
        };
        if cu == 'Z' {
            if !cur.is_empty() {
                out.push((std::mem::take(&mut cur), true));
            }
            x = sx;
            y = sy;
            last = 'Z';
            continue;
        }
        if per == 0 {
            continue;
        }
        for (k, ch) in a.chunks(per).enumerate() {
            if ch.len() < per {
                break;
            }
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            match cu {
                'M' => {
                    if k == 0 {
                        if !cur.is_empty() {
                            out.push((std::mem::take(&mut cur), false));
                        }
                        x = ox + ch[0];
                        y = oy + ch[1];
                        sx = x;
                        sy = y;
                        push(&mut cur, (x, y));
                    } else {
                        x = ox + ch[0];
                        y = oy + ch[1];
                        push(&mut cur, (x, y));
                    }
                }
                'L' => {
                    x = ox + ch[0];
                    y = oy + ch[1];
                    if cur.is_empty() {
                        push(&mut cur, (sx, sy));
                    }
                    push(&mut cur, (x, y));
                }
                'H' => {
                    x = ox + ch[0];
                    if cur.is_empty() {
                        push(&mut cur, (sx, sy));
                    }
                    push(&mut cur, (x, y));
                }
                'V' => {
                    y = oy + ch[0];
                    if cur.is_empty() {
                        push(&mut cur, (sx, sy));
                    }
                    push(&mut cur, (x, y));
                }
                'C' | 'S' | 'Q' | 'T' => {
                    if cur.is_empty() {
                        push(&mut cur, (x, y));
                        sx = x;
                        sy = y;
                    }
                    let (p0, p1, p2, p3): (Pt, Pt, Pt, Pt) = match cu {
                        'C' => ((x, y), (ox + ch[0], oy + ch[1]), (ox + ch[2], oy + ch[3]), (ox + ch[4], oy + ch[5])),
                        'S' => {
                            let r = if matches!(last, 'C' | 'S') { (2.0 * x - lcx, 2.0 * y - lcy) } else { (x, y) };
                            ((x, y), r, (ox + ch[0], oy + ch[1]), (ox + ch[2], oy + ch[3]))
                        }
                        'Q' => {
                            let q = (ox + ch[0], oy + ch[1]);
                            let e = (ox + ch[2], oy + ch[3]);
                            (
                                (x, y),
                                (x + 2.0 / 3.0 * (q.0 - x), y + 2.0 / 3.0 * (q.1 - y)),
                                (e.0 + 2.0 / 3.0 * (q.0 - e.0), e.1 + 2.0 / 3.0 * (q.1 - e.1)),
                                e,
                            )
                        }
                        _ => {
                            let q = if matches!(last, 'Q' | 'T') { (2.0 * x - lcx, 2.0 * y - lcy) } else { (x, y) };
                            let e = (ox + ch[0], oy + ch[1]);
                            lcx = q.0;
                            lcy = q.1;
                            (
                                (x, y),
                                (x + 2.0 / 3.0 * (q.0 - x), y + 2.0 / 3.0 * (q.1 - y)),
                                (e.0 + 2.0 / 3.0 * (q.0 - e.0), e.1 + 2.0 / 3.0 * (q.1 - e.1)),
                                e,
                            )
                        }
                    };
                    for s in 1..=16 {
                        let t = s as f32 / 16.0;
                        let u = 1.0 - t;
                        let px = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
                        let py = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
                        push(&mut cur, (px, py));
                    }
                    if cu == 'C' {
                        lcx = p2.0;
                        lcy = p2.1;
                    } else if cu == 'S' {
                        lcx = p2.0;
                        lcy = p2.1;
                    } else if cu == 'Q' {
                        lcx = ox + ch[0];
                        lcy = oy + ch[1];
                    }
                    x = p3.0;
                    y = p3.1;
                }
                'A' => {
                    let (ex, ey) = (ox + ch[5], oy + ch[6]);
                    if cur.is_empty() {
                        push(&mut cur, (x, y));
                    }
                    for p in arc((x, y), (ex, ey), ch[0], ch[1], ch[2], ch[3] != 0.0, ch[4] != 0.0) {
                        push(&mut cur, p);
                    }
                    x = ex;
                    y = ey;
                }
                _ => {}
            }
            last = cu;
        }
        last = cu;
    }
    if !cur.is_empty() {
        out.push((cur, false));
    }
    out
}
fn arc(p0: Pt, p1: Pt, rx: f32, ry: f32, rot: f32, large: bool, sweep: bool) -> Vec<Pt> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-4 || ry < 1e-4 || p0 == p1 {
        return vec![p1];
    }
    let phi = rot.to_radians();
    let (c, s) = (phi.cos(), phi.sin());
    let dx = (p0.0 - p1.0) / 2.0;
    let dy = (p0.1 - p1.1) / 2.0;
    let x1 = c * dx + s * dy;
    let y1 = -s * dx + c * dy;
    let lam = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lam > 1.0 {
        let k = lam.sqrt();
        rx *= k;
        ry *= k;
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let co = if den == 0.0 { 0.0 } else { (num / den).max(0.0).sqrt() } * if large == sweep { -1.0 } else { 1.0 };
    let cx1 = co * rx * y1 / ry;
    let cy1 = -co * ry * x1 / rx;
    let cx = c * cx1 - s * cy1 + (p0.0 + p1.0) / 2.0;
    let cy = s * cx1 + c * cy1 + (p0.1 + p1.1) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        a
    };
    let th1 = ang(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dth = ang((x1 - cx1) / rx, (y1 - cy1) / ry, (-x1 - cx1) / rx, (-y1 - cy1) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    (1..=24)
        .map(|i| {
            let t = th1 + dth * i as f32 / 24.0;
            let (ex, ey) = (rx * t.cos(), ry * t.sin());
            (c * ex - s * ey + cx, s * ex + c * ey + cy)
        })
        .collect()
}

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}
impl Canvas {
    fn fill(&mut self, polys: &[Vec<Pt>], rgb: [u8; 3], alpha: f32, evenodd: bool) {
        self.fill_with(polys, |_, _| (rgb, 1.0), alpha, evenodd);
    }
    fn fill_with(&mut self, polys: &[Vec<Pt>], shade: impl Fn(f32, f32) -> ([u8; 3], f32), alpha: f32, evenodd: bool) {
        let mut cov = vec![0.0f32; self.w * self.h];
        const SS: usize = 4;
        for row in 0..self.h {
            for sub in 0..SS {
                let y = row as f32 + (sub as f32 + 0.5) / SS as f32;
                let mut xs: Vec<(f32, i32)> = vec![];
                for poly in polys {
                    let n = poly.len();
                    if n < 2 {
                        continue;
                    }
                    for i in 0..n {
                        let (a, b) = (poly[i], poly[(i + 1) % n]);
                        if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                            let t = (y - a.1) / (b.1 - a.1);
                            xs.push((a.0 + t * (b.0 - a.0), if b.1 > a.1 { 1 } else { -1 }));
                        }
                    }
                }
                xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let mut wind = 0;
                for i in 0..xs.len().saturating_sub(1) {
                    wind += xs[i].1;
                    let inside = if evenodd { (i + 1) % 2 == 1 } else { wind != 0 };
                    if !inside {
                        continue;
                    }
                    let (x0, x1) = (xs[i].0.max(0.0), xs[i + 1].0.min(self.w as f32));
                    if x1 <= x0 {
                        continue;
                    }
                    let (c0, c1) = (x0 as usize, (x1.ceil() as usize).min(self.w));
                    for cx in c0..c1 {
                        let l = (cx as f32).max(x0);
                        let r = ((cx + 1) as f32).min(x1);
                        if r > l {
                            cov[row * self.w + cx] += (r - l) / SS as f32;
                        }
                    }
                }
            }
        }
        for (i, c) in cov.iter().enumerate() {
            if *c <= 0.0 {
                continue;
            }
            let (rgb, own) = shade((i % self.w) as f32 + 0.5, (i / self.w) as f32 + 0.5);
            let a = (c.min(1.0)) * alpha * own;
            if a <= 0.0 {
                continue;
            }
            let p = &mut self.px[i];
            let oa = a + p[3] * (1.0 - a);
            if oa > 0.0 {
                for k in 0..3 {
                    p[k] = (rgb[k] as f32 * a + p[k] * p[3] * (1.0 - a)) / oa;
                }
            }
            p[3] = oa;
        }
    }
}
fn stroke_quads(pts: &[Pt], closed: bool, w: f32) -> Vec<Vec<Pt>> {
    let mut out = vec![];
    let n = pts.len();
    let segs = if closed { n } else { n.saturating_sub(1) };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-4 {
            continue;
        }
        let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
        let q = vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)];
        out.push(q);
    }
    out
}
fn attrs(tag: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    let b: Vec<char> = tag.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_whitespace() {
            i += 1;
            continue;
        }
        let st = i;
        while i < b.len() && b[i] != '=' && !b[i].is_whitespace() {
            i += 1;
        }
        let name: String = b[st..i].iter().collect();
        while i < b.len() && (b[i].is_whitespace() || b[i] == '=') {
            i += 1;
        }
        if i < b.len() && (b[i] == '"' || b[i] == '\'') {
            let q = b[i];
            i += 1;
            let vs = i;
            while i < b.len() && b[i] != q {
                i += 1;
            }
            v.push((name, b[vs..i.min(b.len())].iter().collect()));
            i += 1;
        }
    }
    v
}

pub fn rasterize(svg: &str, max_w: u32, max_h: u32) -> Option<(usize, usize, Vec<u8>)> {
    let mut rest = svg;
    let mut stack: Vec<(M, Paint)> = vec![];
    let base = Paint { fill: Some([0, 0, 0]), stroke: None, sw: 1.0, op: 1.0, fade: None };
    let fades = read_fades(svg);
    let mut shapes: Vec<(Vec<(Vec<Pt>, bool)>, Paint, bool, M)> = vec![];
    let mut vb: Option<[f32; 4]> = None;
    let (mut w, mut h): (Option<f32>, Option<f32>) = (None, None);
    let mut cur: (M, Paint) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], base);
    let mut seen_svg = false;
    let mut skip = 0usize;
    while let Some(p) = rest.find('<') {
        rest = &rest[p + 1..];
        let Some(e) = rest.find('>') else { break };
        let tag = &rest[..e];
        rest = &rest[e + 1..];
        if tag.starts_with('!') || tag.starts_with('?') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            let name = name.trim();
            if skip > 0 {
                if matches!(
                    name,
                    "defs"
                        | "clipPath"
                        | "mask"
                        | "style"
                        | "symbol"
                        | "linearGradient"
                        | "radialGradient"
                        | "pattern"
                        | "metadata"
                        | "title"
                        | "desc"
                ) {
                    skip -= 1;
                }
                continue;
            }
            if name == "g" || name == "a" {
                if let Some(s) = stack.pop() {
                    cur = s;
                }
            }
            continue;
        }
        let selfclose = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let (name, ar) = match tag.find(char::is_whitespace) {
            Some(i) => (&tag[..i], &tag[i..]),
            None => (tag, ""),
        };
        let at = attrs(ar);
        let get = |k: &str| at.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        if matches!(
            name,
            "defs"
                | "clipPath"
                | "mask"
                | "style"
                | "symbol"
                | "linearGradient"
                | "radialGradient"
                | "pattern"
                | "metadata"
                | "title"
                | "desc"
        ) {
            if !selfclose {
                skip += 1;
            }
            continue;
        }
        if skip > 0 {
            continue;
        }
        let mut paint = cur.1.clone();
        let mut css: Vec<(String, String)> = vec![];
        if let Some(s) = get("style") {
            for d in s.split(';') {
                if let Some((k, v)) = d.split_once(':') {
                    css.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
        }
        let prop = |k: &str| css.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).or_else(|| get(k));
        if let Some(c) = prop("fill").and_then(color) {
            paint.fill = c;
            paint.fade = None;
        }
        if let Some(id) = prop("fill").and_then(|v| v.trim().strip_prefix("url(#")).and_then(|v| v.strip_suffix(')'))
            && let Some(i) = fades.iter().position(|f| f.id == id)
        {
            paint.fade = Some(i);
            paint.fill = Some(fades[i].at(0.0).0);
        }
        if let Some(c) = prop("stroke").and_then(color) {
            paint.stroke = c;
        }
        if let Some(v) = prop("stroke-width").and_then(num1) {
            paint.sw = v;
        }
        if let Some(v) = prop("opacity").and_then(num1) {
            paint.op *= v.clamp(0.0, 1.0);
        }
        if let Some(v) = prop("fill-opacity").and_then(num1) {
            paint.op *= v.clamp(0.0, 1.0);
        }
        if prop("display") == Some("none") || prop("visibility") == Some("hidden") {
            continue;
        }
        let tm = get("transform").map(parse_transform).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let m = mul(&cur.0, &tm);
        let f = |k: &str| get(k).and_then(num1).unwrap_or(0.0);
        let eo = prop("fill-rule") == Some("evenodd");
        match name {
            "svg" => {
                if !seen_svg {
                    seen_svg = true;
                    w = get("width").filter(|v| !v.contains('%')).and_then(num1);
                    h = get("height").filter(|v| !v.contains('%')).and_then(num1);
                    vb = get("viewBox").map(nums).filter(|v| v.len() == 4).map(|v| [v[0], v[1], v[2], v[3]]);
                    cur.1 = paint;
                }
            }
            "g" | "a" => {
                stack.push(cur.clone());
                cur = (m, paint);
                if selfclose {
                    cur = stack.pop().unwrap();
                }
            }
            "rect" => {
                let (x, y, rw, rh) = (f("x"), f("y"), f("width"), f("height"));
                shapes.push((
                    vec![(vec![apply(&m, (x, y)), apply(&m, (x + rw, y)), apply(&m, (x + rw, y + rh)), apply(&m, (x, y + rh))], true)],
                    paint,
                    eo,
                    m,
                ));
            }
            "circle" | "ellipse" => {
                let (rx, ry) = if name == "circle" { (f("r"), f("r")) } else { (f("rx"), f("ry")) };
                let (cx, cy) = (f("cx"), f("cy"));
                let pts: Vec<Pt> = (0..48)
                    .map(|i| {
                        let t = i as f32 / 48.0 * std::f32::consts::TAU;
                        apply(&m, (cx + rx * t.cos(), cy + ry * t.sin()))
                    })
                    .collect();
                shapes.push((vec![(pts, true)], paint, eo, m));
            }
            "line" => {
                shapes.push((vec![(vec![apply(&m, (f("x1"), f("y1"))), apply(&m, (f("x2"), f("y2")))], false)], paint, eo, m));
            }
            "polyline" | "polygon" => {
                let n = get("points").map(nums).unwrap_or_default();
                let pts: Vec<Pt> = n.chunks(2).filter(|c| c.len() == 2).map(|c| apply(&m, (c[0], c[1]))).collect();
                shapes.push((vec![(pts, name == "polygon")], paint, eo, m));
            }
            "path" => {
                if let Some(d) = get("d") {
                    shapes.push((flatten_path(d, &m), paint, eo, m));
                }
            }
            _ => {}
        }
    }
    let (vx, vy, vw, vh) = match (vb, w, h) {
        (Some(v), _, _) => (v[0], v[1], v[2], v[3]),
        (None, Some(a), Some(b)) => (0.0, 0.0, a, b),
        _ => (0.0, 0.0, 100.0, 100.0),
    };
    if vw <= 0.0 || vh <= 0.0 || !seen_svg {
        return None;
    }
    let scale = (max_w as f32 / vw).min(max_h as f32 / vh);
    let (pw, ph) = (((vw * scale).round() as usize).max(1), ((vh * scale).round() as usize).max(1));
    let fit: M = [scale, 0.0, 0.0, scale, -vx * scale, -vy * scale];
    let mut cv = Canvas { w: pw, h: ph, px: vec![[0.0; 4]; pw * ph] };
    for (subs, paint, eo, m) in shapes {
        let map = |pts: &Vec<Pt>| pts.iter().map(|p| apply(&fit, *p)).collect::<Vec<Pt>>();
        if let Some(c) = paint.fill {
            let polys: Vec<Vec<Pt>> = subs.iter().filter(|s| s.0.len() >= 3).map(|s| map(&s.0)).collect();
            match paint.fade.map(|i| &fades[i]) {
                None => cv.fill(&polys, c, paint.op, eo),
                Some(fade) if fade.round => {
                    let all = polys.iter().flatten();
                    let (low, high) = all.fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), p| {
                        ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1)))
                    });
                    let middle = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0);
                    let half = (((high.0 - low.0) / 2.0).max(0.5), ((high.1 - low.1) / 2.0).max(0.5));
                    cv.fill_with(&polys, |x, y| fade.at(((x - middle.0) / half.0).hypot((y - middle.1) / half.1)), paint.op, eo);
                }
                Some(fade) => {
                    let place = mul(&fit, &m);
                    let from = apply(&place, (fade.line[0], fade.line[1]));
                    let to = apply(&place, (fade.line[2], fade.line[3]));
                    let d = (to.0 - from.0, to.1 - from.1);
                    let long = (d.0 * d.0 + d.1 * d.1).max(1e-6);
                    cv.fill_with(&polys, |x, y| fade.at(((x - from.0) * d.0 + (y - from.1) * d.1) / long), paint.op, eo);
                }
            }
        }
        if let Some(c) = paint.stroke {
            let wpx = paint.sw * (m[0] * m[3] - m[1] * m[2]).abs().sqrt() * scale;
            let mut quads = vec![];
            for s in &subs {
                for q in stroke_quads(&map(&s.0), s.1, wpx.max(0.75)) {
                    let area: f32 = (0..4).map(|i| q[i].0 * q[(i + 1) % 4].1 - q[(i + 1) % 4].0 * q[i].1).sum();
                    quads.push(if area < 0.0 { q.into_iter().rev().collect() } else { q });
                }
            }
            cv.fill(&quads, c, paint.op, false);
        }
    }
    let mut out = Vec::with_capacity(pw * ph * 4);
    for p in &cv.px {
        out.extend_from_slice(&[p[0].round() as u8, p[1].round() as u8, p[2].round() as u8, (p[3] * 255.0).round() as u8]);
    }
    Some((pw, ph, out))
}

#[cfg(test)]
#[path = "../tests/unit/svgprev/tests.rs"]
mod tests;
