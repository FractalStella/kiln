use super::model::*;
use eframe::egui::{Rect, Vec2, pos2, vec2};

fn colour(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
fn n(x: f32) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
use crate::util::text::xml_attr as escape;

pub fn path_data(shape: &Shape) -> String {
    let mut d = String::new();
    for s in &shape.subs {
        let Some(first) = s.anchors.first() else { continue };
        d += &format!("M{} {}", n(first.p[0]), n(first.p[1]));
        for k in 0..segments(s) {
            let (x, y) = (&s.anchors[k], &s.anchors[(k + 1) % s.anchors.len()]);
            if x.o == x.p && y.i == y.p {
                if !(s.closed && k == segments(s) - 1) {
                    d += &format!(" L{} {}", n(y.p[0]), n(y.p[1]));
                }
            } else {
                d += &format!(" C{} {} {} {} {} {}", n(x.o[0]), n(x.o[1]), n(y.i[0]), n(y.i[1]), n(y.p[0]), n(y.p[1]));
            }
        }
        if s.closed {
            d += " Z";
        }
        d.push(' ');
    }
    d.trim_end().to_string()
}

pub fn write(art: &Art) -> String {
    let mut out =
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">\n", n(art.w), n(art.h));
    if let Some(b) = art.background {
        out += &format!("  <rect width=\"{}\" height=\"{}\" fill=\"{}\"/>\n", n(art.w), n(art.h), colour([b[0], b[1], b[2], 255]));
    }
    for s in art.shapes.iter().filter(|s| s.shown) {
        let paint = |what: &str, c: Option<[u8; 4]>| match c {
            None => format!(" {what}=\"none\""),
            Some(c) => format!(
                " {what}=\"{}\"{}",
                colour(c),
                if c[3] < 255 { format!(" {what}-opacity=\"{}\"", n(c[3] as f32 / 255.0)) } else { String::new() }
            ),
        };
        let mut style = paint("fill", s.fill) + &paint("stroke", s.stroke);
        if let (Some(fade), Some(first)) = (s.fade, s.fill) {
            let b = s.bounds();
            let stops: String = [(0, first), (1, fade.to)]
                .iter()
                .map(|(at, c)| format!("<stop offset=\"{at}\" stop-color=\"{}\" stop-opacity=\"{}\"/>", colour(*c), n(c[3] as f32 / 255.0)))
                .collect();
            let def = if fade.radial {
                format!("<radialGradient id=\"fade{}\">{stops}</radialGradient>", s.id)
            } else {
                let (from, to) = fade.ends(b);
                format!(
                    "<linearGradient id=\"fade{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{stops}</linearGradient>",
                    s.id,
                    n(from.x),
                    n(from.y),
                    n(to.x),
                    n(to.y)
                )
            };
            out += &format!("  <defs>{def}</defs>\n");
            style = format!(" fill=\"url(#fade{})\"", s.id) + &paint("stroke", s.stroke);
        }
        if s.subs.len() > 1 {
            style += " fill-rule=\"evenodd\"";
        }
        if s.stroke.is_some() {
            style += &format!(" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"", n(s.width));
        }
        let curved = s.text.as_ref().filter(|t| t.path != 0).and_then(|t| art.letters_on_path(t, |_| t.size * 0.55).map(|l| (t, l)));
        if let Some((t, letters)) = curved {
            for (letter, at, turn) in letters {
                out += &format!(
                    "  <text x=\"{0}\" y=\"{1}\" transform=\"rotate({2} {0} {1})\" font-family=\"Inter, sans-serif\" font-size=\"{3}\"{style}>{4}</text>\n",
                    n(at.x),
                    n(at.y),
                    n(turn.to_degrees()),
                    n(t.size),
                    escape(&letter.to_string())
                );
            }
            continue;
        }
        match &s.text {
            Some(t) => {
                out += &format!(
                    "  <text x=\"{}\" y=\"{}\" font-family=\"Inter, sans-serif\" font-size=\"{}\"{style}>",
                    n(t.at[0]),
                    n(t.at[1]),
                    n(t.size)
                );
                for (k, line) in t.words.lines().enumerate() {
                    if k == 0 {
                        out += &escape(line);
                    } else {
                        out += &format!("<tspan x=\"{}\" dy=\"{}\">{}</tspan>", n(t.at[0]), n(t.size * 1.2), escape(line));
                    }
                }
                out += "</text>\n";
            }
            None => out += &format!("  <path id=\"{}-{}\" d=\"{}\"{style}/>\n", escape(&s.name.replace(' ', "_")), s.id, path_data(s)),
        }
    }
    out + "</svg>\n"
}

struct Reader<'a> {
    c: std::iter::Peekable<std::str::Chars<'a>>,
}
impl Reader<'_> {
    fn skip(&mut self) {
        while self.c.peek().is_some_and(|c| c.is_whitespace() || *c == ',') {
            self.c.next();
        }
    }
    fn number(&mut self) -> Option<f32> {
        self.skip();
        let mut s = String::new();
        let mut dot = false;
        let mut exp = false;
        while let Some(&c) = self.c.peek() {
            let ok = c.is_ascii_digit()
                || ((c == '-' || c == '+') && (s.is_empty() || s.ends_with(['e', 'E'])))
                || (c == '.' && !dot && !exp)
                || ((c == 'e' || c == 'E') && !exp && s.chars().any(|d| d.is_ascii_digit()));
            if !ok {
                break;
            }
            if c == '.' {
                dot = true;
            }
            if c == 'e' || c == 'E' {
                exp = true;
            }
            s.push(c);
            self.c.next();
        }
        s.parse::<f32>().ok().filter(|x| x.is_finite())
    }
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        match self.c.next() {
            Some('0') => Some(false),
            Some('1') => Some(true),
            _ => None,
        }
    }
    fn point(&mut self) -> Option<Vec2> {
        Some(vec2(self.number()?, self.number()?))
    }
}

fn arc(from: Vec2, radius: Vec2, turn: f32, large: bool, sweep: bool, to: Vec2, out: &mut Sub) {
    let (mut rx, mut ry) = (radius.x.abs(), radius.y.abs());
    if rx < 1e-4 || ry < 1e-4 || (from - to).length() < 1e-4 {
        out.anchors.push(Anchor::corner(to));
        return;
    }
    let (s, c) = turn.to_radians().sin_cos();
    let h = (from - to) * 0.5;
    let x1 = c * h.x + s * h.y;
    let y1 = -s * h.x + c * h.y;
    let over = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if over > 1.0 {
        rx *= over.sqrt();
        ry *= over.sqrt();
    }
    let top = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let bottom = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let k = (top / bottom.max(1e-9)).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let mid = (from + to) * 0.5;
    let centre = vec2(c * cx1 - s * cy1, s * cx1 + c * cy1) + mid;
    let angle = |x: f32, y: f32| y.atan2(x);
    let start = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut span = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry) - start;
    if !sweep && span > 0.0 {
        span -= std::f32::consts::TAU;
    }
    if sweep && span < 0.0 {
        span += std::f32::consts::TAU;
    }
    let parts = (span.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = span / parts as f32;
    let handle = 4.0 / 3.0 * (step / 4.0).tan();
    let on = |t: f32| {
        let (st, ct) = t.sin_cos();
        (centre + vec2(c * rx * ct - s * ry * st, s * rx * ct + c * ry * st), vec2(-c * rx * st - s * ry * ct, -s * rx * st + c * ry * ct))
    };
    for p in 0..parts {
        let (a0, a1) = (start + step * p as f32, start + step * (p + 1) as f32);
        let ((p0, d0), (p1, d1)) = (on(a0), on(a1));
        if let Some(last) = out.anchors.last_mut() {
            last.o = a(p0 + d0 * handle);
        }
        out.anchors.push(Anchor { p: a(if p + 1 == parts { to } else { p1 }), i: a(p1 - d1 * handle), o: a(p1) });
    }
}

pub fn parse_data(d: &str) -> Vec<Sub> {
    let mut r = Reader { c: d.chars().peekable() };
    let mut subs: Vec<Sub> = vec![];
    let mut cur = Sub::default();
    let (mut at, mut start) = (Vec2::ZERO, Vec2::ZERO);
    let mut command = ' ';
    let mut cubic_hand: Option<Vec2> = None;
    let mut quad_hand: Option<Vec2> = None;
    let mut guard = 0;
    loop {
        r.skip();
        let Some(&next) = r.c.peek() else { break };
        if next.is_ascii_alphabetic() {
            command = next;
            r.c.next();
        } else if command == 'M' {
            command = 'L';
        } else if command == 'm' {
            command = 'l';
        } else if command == ' ' || matches!(command, 'Z' | 'z') {
            break;
        }
        guard += 1;
        if guard > 200_000 {
            break;
        }
        let rel = command.is_ascii_lowercase();
        let base = if rel { at } else { Vec2::ZERO };
        let (mut new_cubic, mut new_quad) = (None, None);
        let ok = (|| -> Option<()> {
            match command.to_ascii_uppercase() {
                'M' => {
                    let p = r.point()? + base;
                    if !cur.anchors.is_empty() {
                        subs.push(std::mem::take(&mut cur));
                    }
                    cur.anchors.push(Anchor::corner(p));
                    at = p;
                    start = p;
                }
                'Z' => {
                    cur.closed = true;
                    if cur.anchors.len() > 1 && (v(cur.anchors[cur.anchors.len() - 1].p) - start).length() < 0.01 {
                        let last = cur.anchors.pop()?;
                        cur.anchors[0].i = last.i;
                    }
                    subs.push(std::mem::take(&mut cur));
                    at = start;
                }
                letter => {
                    if cur.anchors.is_empty() {
                        cur.anchors.push(Anchor::corner(at));
                    }
                    match letter {
                        'L' => {
                            let p = r.point()? + base;
                            cur.anchors.push(Anchor::corner(p));
                            at = p;
                        }
                        'H' => {
                            let x = r.number()? + if rel { at.x } else { 0.0 };
                            at = vec2(x, at.y);
                            cur.anchors.push(Anchor::corner(at));
                        }
                        'V' => {
                            let y = r.number()? + if rel { at.y } else { 0.0 };
                            at = vec2(at.x, y);
                            cur.anchors.push(Anchor::corner(at));
                        }
                        'C' | 'S' => {
                            let c1 = if letter == 'C' { r.point()? + base } else { cubic_hand.map_or(at, |h| at * 2.0 - h) };
                            let c2 = r.point()? + base;
                            let p = r.point()? + base;
                            cur.anchors.last_mut()?.o = a(c1);
                            cur.anchors.push(Anchor { p: a(p), i: a(c2), o: a(p) });
                            at = p;
                            new_cubic = Some(c2);
                        }
                        'Q' | 'T' => {
                            let q = if letter == 'Q' { r.point()? + base } else { quad_hand.map_or(at, |h| at * 2.0 - h) };
                            let p = r.point()? + base;
                            cur.anchors.last_mut()?.o = a(at + (q - at) * (2.0 / 3.0));
                            cur.anchors.push(Anchor { p: a(p), i: a(p + (q - p) * (2.0 / 3.0)), o: a(p) });
                            at = p;
                            new_quad = Some(q);
                        }
                        'A' => {
                            let radius = r.point()?;
                            let turn = r.number()?;
                            let large = r.flag()?;
                            let sweep = r.flag()?;
                            let p = r.point()? + base;
                            arc(at, radius, turn, large, sweep, p, &mut cur);
                            at = p;
                        }
                        _ => return None,
                    }
                }
            }
            Some(())
        })();
        cubic_hand = new_cubic;
        quad_hand = new_quad;
        if ok.is_none() {
            break;
        }
    }
    if !cur.anchors.is_empty() {
        subs.push(cur);
    }
    subs.retain(|s| s.anchors.len() > 1);
    subs
}

type M = [f32; 6];
const SAME: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
fn mul(x: &M, y: &M) -> M {
    [
        x[0] * y[0] + x[2] * y[1],
        x[1] * y[0] + x[3] * y[1],
        x[0] * y[2] + x[2] * y[3],
        x[1] * y[2] + x[3] * y[3],
        x[0] * y[4] + x[2] * y[5] + x[4],
        x[1] * y[4] + x[3] * y[5] + x[5],
    ]
}
fn apply(m: &M, p: Vec2) -> Vec2 {
    vec2(m[0] * p.x + m[2] * p.y + m[4], m[1] * p.x + m[3] * p.y + m[5])
}
fn numbers(s: &str) -> Vec<f32> {
    let mut r = Reader { c: s.chars().peekable() };
    let mut out = vec![];
    loop {
        r.skip();
        match r.number() {
            Some(x) => out.push(x),
            None => {
                if r.c.next().is_none() {
                    break;
                }
            }
        }
    }
    out
}
fn transform(text: &str) -> M {
    let mut m = SAME;
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().trim_start_matches(',').trim().to_string();
        let Some(close) = rest[open..].find(')') else { break };
        let x = numbers(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
        let t: M = match (name.as_str(), x.as_slice()) {
            ("translate", [tx]) => [1.0, 0.0, 0.0, 1.0, *tx, 0.0],
            ("translate", [tx, ty, ..]) => [1.0, 0.0, 0.0, 1.0, *tx, *ty],
            ("scale", [s]) => [*s, 0.0, 0.0, *s, 0.0, 0.0],
            ("scale", [sx, sy, ..]) => [*sx, 0.0, 0.0, *sy, 0.0, 0.0],
            ("rotate", [deg, more @ ..]) => {
                let (s, c) = deg.to_radians().sin_cos();
                let turned = [c, s, -s, c, 0.0, 0.0];
                match more {
                    [cx, cy, ..] => mul(&mul(&[1.0, 0.0, 0.0, 1.0, *cx, *cy], &turned), &[1.0, 0.0, 0.0, 1.0, -cx, -cy]),
                    _ => turned,
                }
            }
            ("matrix", [p, q, r, s, tx, ty]) => [*p, *q, *r, *s, *tx, *ty],
            _ => SAME,
        };
        m = mul(&m, &t);
    }
    m
}
fn paint(text: &str) -> Option<Option<[u8; 3]>> {
    let t = text.trim().to_ascii_lowercase();
    let named = match t.as_str() {
        "none" | "transparent" => return Some(None),
        "black" | "currentcolor" => Some([0, 0, 0]),
        "white" => Some([255, 255, 255]),
        "red" => Some([255, 0, 0]),
        "green" => Some([0, 128, 0]),
        "blue" => Some([0, 0, 255]),
        "yellow" => Some([255, 255, 0]),
        "orange" => Some([255, 165, 0]),
        "gray" | "grey" => Some([128, 128, 128]),
        _ => None,
    };
    if named.is_some() {
        return Some(named);
    }
    if let Some(h) = t.strip_prefix('#') {
        let d: Vec<u8> = h.chars().filter_map(|c| c.to_digit(16).map(|d| d as u8)).collect();
        return match d.len() {
            3 | 4 => Some(Some([d[0] * 17, d[1] * 17, d[2] * 17])),
            6 | 8 => Some(Some([d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5]])),
            _ => None,
        };
    }
    if t.starts_with("rgb") {
        let x = numbers(&t);
        if x.len() >= 3 {
            return Some(Some(std::array::from_fn(|k| (if t.contains('%') { x[k] * 2.55 } else { x[k] }).round().clamp(0.0, 255.0) as u8)));
        }
    }
    if t.starts_with("url(") {
        return Some(Some([128, 128, 128]));
    }
    None
}

#[derive(Clone)]
struct Look {
    m: M,
    fill: Option<[u8; 3]>,
    stroke: Option<[u8; 3]>,
    width: f32,
    fill_a: f32,
    stroke_a: f32,
    opacity: f32,
    size: f32,
    group: u32,
}

fn attribute<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
}
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].split_whitespace().last().unwrap_or("").to_string();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            rest = after;
            continue;
        };
        let Some(end) = after[1..].find(quote) else { break };
        out.push((name, after[1..1 + end].to_string()));
        rest = &after[end + 2..];
    }
    if let Some(style) = attribute(&out, "style").map(str::to_string) {
        for part in style.split(';') {
            if let Some((k, val)) = part.split_once(':') {
                let k = k.trim().to_string();
                out.retain(|a| a.0 != k);
                out.push((k, val.trim().to_string()));
            }
        }
    }
    out
}
fn inherit(base: &Look, at: &[(String, String)]) -> Look {
    let mut l = base.clone();
    if let Some(t) = attribute(at, "transform") {
        l.m = mul(&l.m, &transform(t));
    }
    if let Some(c) = attribute(at, "fill").and_then(paint) {
        l.fill = c;
    }
    if let Some(c) = attribute(at, "stroke").and_then(paint) {
        l.stroke = c;
    }
    let first = |name: &str| attribute(at, name).and_then(|s| numbers(s).first().copied());
    if let Some(w) = first("stroke-width") {
        l.width = w;
    }
    if let Some(x) = first("fill-opacity") {
        l.fill_a = x;
    }
    if let Some(x) = first("stroke-opacity") {
        l.stroke_a = x;
    }
    if let Some(x) = first("opacity") {
        l.opacity *= x;
    }
    if let Some(x) = first("font-size") {
        l.size = x;
    }
    l
}

pub fn read(text: &str) -> Result<Art, String> {
    if !text.contains("<svg") {
        return Err("That file is not an SVG drawing".into());
    }
    let mut art = Art::default();
    let mut sized = false;
    let start =
        Look { m: SAME, fill: Some([0, 0, 0]), stroke: None, width: 1.0, fill_a: 1.0, stroke_a: 1.0, opacity: 1.0, size: 16.0, group: 0 };
    let mut stack = vec![start];
    let mut rest = text;
    let mut groups = 0u32;
    let mut hidden_depth = 0usize;
    while let Some(open) = rest.find('<') {
        rest = &rest[open + 1..];
        if let Some(after) = rest.strip_prefix("!--") {
            rest = after.find("-->").map_or("", |e| &after[e + 3..]);
            continue;
        }
        let Some(close) = rest.find('>') else { break };
        let body = &rest[..close];
        rest = &rest[close + 1..];
        if body.starts_with(['?', '!']) {
            continue;
        }
        if let Some(name) = body.strip_prefix('/') {
            match name.trim() {
                "g" => {
                    if stack.len() > 1 {
                        stack.pop();
                    }
                }
                "defs" | "clipPath" | "mask" | "symbol" => hidden_depth = hidden_depth.saturating_sub(1),
                _ => {}
            }
            continue;
        }
        let single = body.ends_with('/');
        let body = body.trim_end_matches('/');
        let name = body.split_whitespace().next().unwrap_or("");
        if matches!(name, "defs" | "clipPath" | "mask" | "symbol") {
            if !single {
                hidden_depth += 1;
            }
            continue;
        }
        if hidden_depth > 0 {
            continue;
        }
        let at = attributes(&body[name.len()..]);
        let base = stack.last().cloned().ok_or("bad nesting")?;
        let get = |n: &str| attribute(&at, n).and_then(|s| numbers(s).first().copied()).unwrap_or(0.0);
        if name == "svg" && !sized {
            sized = true;
            let view = attribute(&at, "viewBox").map(numbers).filter(|v| v.len() == 4);
            let (w, h) = match &view {
                Some(v) => (v[2], v[3]),
                None => (get("width"), get("height")),
            };
            if w > 0.0 && h > 0.0 {
                art.w = w.min(20_000.0);
                art.h = h.min(20_000.0);
            }
            if let Some(v) = view {
                stack[0].m = [1.0, 0.0, 0.0, 1.0, -v[0], -v[1]];
            }
            continue;
        }
        let mut look = inherit(&base, &at);
        if name == "g" {
            if !single {
                groups += 1;
                if look.group == 0 {
                    look.group = 1_000_000 + groups;
                }
                stack.push(look);
            }
            continue;
        }
        let mut words = None;
        let subs = match name {
            "path" => attribute(&at, "d").map(parse_data).unwrap_or_default(),
            "rect" => {
                let (w, h) = (get("width"), get("height"));
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                let (x, y) = (get("x"), get("y"));
                let radius = get("rx").max(get("ry")).min(w * 0.5).min(h * 0.5);
                if radius > 0.01 {
                    parse_data(&format!(
                        "M{} {y} H{} A{radius} {radius} 0 0 1 {} {} V{} A{radius} {radius} 0 0 1 {} {} H{} A{radius} {radius} 0 0 1 {x} {} V{} A{radius} {radius} 0 0 1 {} {y} Z",
                        x + radius,
                        x + w - radius,
                        x + w,
                        y + radius,
                        y + h - radius,
                        x + w - radius,
                        y + h,
                        x + radius,
                        y + h - radius,
                        y + radius,
                        x + radius
                    ))
                } else {
                    vec![rect(Rect::from_min_size(pos2(x, y), vec2(w, h)))]
                }
            }
            "circle" | "ellipse" => {
                let (rx, ry) = if name == "circle" { (get("r"), get("r")) } else { (get("rx"), get("ry")) };
                if rx <= 0.0 || ry <= 0.0 {
                    continue;
                }
                vec![ellipse(Rect::from_center_size(pos2(get("cx"), get("cy")), vec2(rx * 2.0, ry * 2.0)))]
            }
            "line" => vec![Sub {
                anchors: vec![Anchor::corner(vec2(get("x1"), get("y1"))), Anchor::corner(vec2(get("x2"), get("y2")))],
                closed: false,
            }],
            "polyline" | "polygon" => {
                let x = attribute(&at, "points").map(numbers).unwrap_or_default();
                vec![Sub { anchors: x.chunks_exact(2).map(|p| Anchor::corner(vec2(p[0], p[1]))).collect(), closed: name == "polygon" }]
            }
            "text" if !single => {
                let end = rest.find("</text>").unwrap_or(rest.len());
                let inner = &rest[..end];
                rest = &rest[(end + 7).min(rest.len())..];
                let plain = inner
                    .replace("</tspan>", "")
                    .split("<tspan")
                    .enumerate()
                    .map(|(k, part)| if k == 0 { part.to_string() } else { format!("\n{}", part.split_once('>').map_or("", |p| p.1)) })
                    .collect::<String>()
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&quot;", "\"")
                    .replace("&amp;", "&");
                let plain = plain.trim().to_string();
                if plain.is_empty() {
                    continue;
                }
                words = Some(Words {
                    at: a(apply(&look.m, vec2(get("x"), get("y")))),
                    words: plain,
                    size: look.size * (look.m[0].hypot(look.m[1])),
                    ..Default::default()
                });
                vec![]
            }
            _ => continue,
        };
        let subs: Vec<Sub> = subs
            .into_iter()
            .filter(|s| s.anchors.len() > 1)
            .map(|mut s| {
                for x in &mut s.anchors {
                    *x = x.map(|p| apply(&look.m, p));
                }
                s
            })
            .collect();
        if subs.is_empty() && words.is_none() {
            continue;
        }
        let alpha = |c: Option<[u8; 3]>, k: f32| c.map(|c| [c[0], c[1], c[2], ((k * look.opacity).clamp(0.0, 1.0) * 255.0).round() as u8]);
        let label = attribute(&at, "id")
            .map(|s| s.rsplit_once('-').filter(|x| x.1.chars().all(|c| c.is_ascii_digit())).map_or(s, |x| x.0).replace('_', " "))
            .unwrap_or_else(|| name.to_string());
        art.add(Shape {
            name: label,
            subs,
            fill: alpha(look.fill, look.fill_a),
            stroke: alpha(look.stroke, look.stroke_a),
            width: look.width * look.m[0].hypot(look.m[1]),
            group: look.group,
            text: words,
            ..Shape::default()
        });
        if art.shapes.len() > 5000 {
            return Err("That drawing has too many shapes to edit here".into());
        }
    }
    if art.shapes.is_empty() {
        return Err("No shapes Kiln can edit were found in that file".into());
    }
    Ok(art)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/vector/svg/tests.rs"]
mod tests;
