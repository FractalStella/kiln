use super::geonodes::math;
use super::graph::*;
use super::matmore::MapKind;
use super::vpaint::Blend;
use super::*;
use crate::theme::size;
use crate::ui::menu;
use rayon::prelude::*;

const MIXES: &[&str] = &["Mix", "Add", "Subtract", "Multiply", "Lighten", "Darken", "Screen", "Overlay"];
const OPERATIONS: &[&str] = &[
    "Add",
    "Subtract",
    "Multiply",
    "Divide",
    "Power",
    "Minimum",
    "Maximum",
    "Modulo",
    "Sine",
    "Cosine",
    "Absolute",
    "Round",
    "Floor",
    "Square root",
];
const WAVES: &[&str] = &["Stripes", "Rings"];
const UV: Port = wire("UV", Ty::Vector);

macro_rules! def {
    ($key:literal, $title:literal, $group:literal, [$($port:expr),*], [$($out:expr),*], $tip:literal) => { Def { key: $key, title: $title, group: $group, inputs: &[$($port),*], outputs: &[$($out),*], tip: $tip } };
}

pub const DEFS: &[Def] = &[
    def!(
        "surface",
        "Surface",
        "Output",
        [
            colour("Base colour", [0.8, 0.8, 0.8]),
            number("Metallic", 0.0, 0.0, 1.0),
            number("Roughness", 0.8, 0.0, 1.0),
            number("Height", 0.5, 0.0, 1.0),
            number("Alpha", 1.0, 0.0, 1.0),
            colour("Glow colour", [0.0, 0.0, 0.0]),
            number("Glow strength", 1.0, 0.0, 20.0),
            number("Bump strength", 2.0, 0.0, 20.0)
        ],
        [],
        "What the material looks like"
    ),
    def!("uv", "UV", "Input", [], [("UV", Ty::Vector)], "Where on the texture this pixel is"),
    def!(
        "map_uv",
        "Move UV",
        "Input",
        [UV, point("Scale", [1.0, 1.0, 1.0]), point("Move", [0.0, 0.0, 0.0]), number("Turn (degrees)", 0.0, -360.0, 360.0)],
        [("UV", Ty::Vector)],
        "Tiles, slides and turns what comes after"
    ),
    def!("image", "Picture", "Input", [UV, picture("Picture")], [("Colour", Ty::Colour), ("Alpha", Ty::Number)], "A project texture"),
    def!("colour", "Colour", "Input", [colour("Colour", [0.7, 0.45, 0.25])], [("Colour", Ty::Colour)], "One colour"),
    def!("value", "Number", "Input", [number("Value", 0.5, -1000.0, 1000.0)], [("Value", Ty::Number)], "One number"),
    def!(
        "noise",
        "Noise",
        "Patterns",
        [UV, whole("Scale", 6, 1, 256), whole("Detail", 4, 1, 8), whole("Seed", 0, 0, 9999), number("Warp", 0.0, 0.0, 4.0)],
        [("Value", Ty::Number)],
        "Cloudy noise that tiles"
    ),
    def!(
        "cells",
        "Cells",
        "Patterns",
        [UV, whole("Scale", 8, 1, 256), whole("Seed", 0, 0, 9999), number("Jitter", 1.0, 0.0, 1.0)],
        [("Distance", Ty::Number), ("Edge", Ty::Number), ("Cell colour", Ty::Colour)],
        "Stones, scales, cracked mud"
    ),
    def!(
        "checker",
        "Checker",
        "Patterns",
        [UV, colour("A", [0.8, 0.8, 0.8]), colour("B", [0.2, 0.2, 0.2]), whole("Squares", 8, 1, 512)],
        [("Colour", Ty::Colour), ("Which", Ty::Number)],
        "A chess board"
    ),
    def!(
        "bricks",
        "Bricks",
        "Patterns",
        [
            UV,
            whole("Columns", 4, 1, 256),
            whole("Rows", 8, 1, 256),
            number("Gap", 0.06, 0.0, 0.5),
            number("Shift", 0.5, 0.0, 1.0),
            number("Variation", 0.3, 0.0, 1.0)
        ],
        [("Brick", Ty::Number), ("Shade", Ty::Number)],
        "1 on a brick, 0 in the mortar"
    ),
    def!(
        "waves",
        "Waves",
        "Patterns",
        [UV, pick("Shape", WAVES), whole("Count", 6, 1, 256), number("Wobble", 0.0, 0.0, 4.0)],
        [("Value", Ty::Number)],
        "Stripes or rings"
    ),
    def!(
        "gradient",
        "Gradient",
        "Patterns",
        [UV, number("Angle", 90.0, -360.0, 360.0)],
        [("Value", Ty::Number)],
        "0 on one side, 1 on the other"
    ),
    def!(
        "mix",
        "Mix Colours",
        "Colour",
        [pick("How", MIXES), number("Amount", 0.5, 0.0, 1.0), colour("A", [0.0, 0.0, 0.0]), colour("B", [1.0, 1.0, 1.0])],
        [("Colour", Ty::Colour)],
        "Blends two colours"
    ),
    def!(
        "ramp",
        "Colour Ramp",
        "Colour",
        [
            number("Value", 0.5, 0.0, 1.0),
            colour("Low", [0.1, 0.07, 0.05]),
            number("Middle at", 0.5, 0.0, 1.0),
            colour("Middle", [0.45, 0.28, 0.15]),
            colour("High", [0.85, 0.7, 0.5])
        ],
        [("Colour", Ty::Colour)],
        "Turns a number into colours"
    ),
    def!(
        "adjust",
        "Brightness and Contrast",
        "Colour",
        [
            colour("Colour", [0.5, 0.5, 0.5]),
            number("Brightness", 0.0, -1.0, 1.0),
            number("Contrast", 1.0, 0.0, 4.0),
            number("Saturation", 1.0, 0.0, 4.0),
            switch("Invert", false)
        ],
        [("Colour", Ty::Colour)],
        "Adjusts a colour"
    ),
    def!(
        "math",
        "Math",
        "Numbers",
        [pick("Operation", OPERATIONS), number("A", 0.5, -1000.0, 1000.0), number("B", 0.5, -1000.0, 1000.0)],
        [("Value", Ty::Number)],
        "Arithmetic"
    ),
    def!(
        "range",
        "Map Range",
        "Numbers",
        [
            number("Value", 0.0, -1000.0, 1000.0),
            number("From min", 0.0, -1000.0, 1000.0),
            number("From max", 1.0, -1000.0, 1000.0),
            number("To min", 0.0, -1000.0, 1000.0),
            number("To max", 1.0, -1000.0, 1000.0),
            switch("Clamp", true)
        ],
        [("Value", Ty::Number)],
        "Moves a number from one range to another"
    ),
    def!(
        "split",
        "Separate RGB",
        "Numbers",
        [colour("Colour", [0.5, 0.5, 0.5])],
        [("R", Ty::Number), ("G", Ty::Number), ("B", Ty::Number)],
        "The three channels"
    ),
    def!(
        "join",
        "Combine RGB",
        "Numbers",
        [number("R", 0.5, 0.0, 1.0), number("G", 0.5, 0.0, 1.0), number("B", 0.5, 0.0, 1.0)],
        [("Colour", Ty::Colour)],
        "Three numbers into a colour"
    ),
];

pub const BOOK: Book = Book { defs: DEFS, output: "surface" };

pub const PRESETS: [(&str, &str); 4] = [("plain", "Plain"), ("wood", "Wood"), ("brick", "Brick wall"), ("stone", "Cobbles")];

pub fn preset(key: &str) -> Graph {
    let mut g = Graph::default();
    let add = |g: &mut Graph, k: &str, x: f32, y: f32| g.add(&BOOK, k, [x, y]).unwrap_or(0);
    let link = |g: &mut Graph, a: u32, out: usize, b: u32, input: usize| {
        let _ = g.connect(&BOOK, Link { from: a, out, to: b, input });
    };
    let set = |g: &mut Graph, node: u32, input: usize, v: [f32; 3]| {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == node) {
            if let Some(slot) = n.values.get_mut(input) {
                *slot = v;
            }
        }
    };
    let end = add(&mut g, "surface", 660.0, 40.0);
    match key {
        "wood" => {
            let rings = add(&mut g, "waves", 0.0, 40.0);
            set(&mut g, rings, 2, [7.0; 3]);
            set(&mut g, rings, 3, [0.6; 3]);
            let ramp = add(&mut g, "ramp", 330.0, 40.0);
            link(&mut g, rings, 0, ramp, 0);
            link(&mut g, ramp, 0, end, 0);
            link(&mut g, rings, 0, end, 3);
            set(&mut g, end, 7, [0.6; 3]);
        }
        "brick" => {
            let wall = add(&mut g, "bricks", 0.0, 40.0);
            let ramp = add(&mut g, "ramp", 330.0, 40.0);
            set(&mut g, ramp, 1, [0.62, 0.6, 0.55]);
            set(&mut g, ramp, 3, [0.5, 0.2, 0.13]);
            set(&mut g, ramp, 4, [0.68, 0.32, 0.2]);
            link(&mut g, wall, 1, ramp, 0);
            link(&mut g, ramp, 0, end, 0);
            link(&mut g, wall, 0, end, 3);
            set(&mut g, end, 7, [4.0; 3]);
        }
        "stone" => {
            let stones = add(&mut g, "cells", 0.0, 40.0);
            let ramp = add(&mut g, "ramp", 330.0, 40.0);
            let height = add(&mut g, "range", 330.0, 260.0);
            set(&mut g, ramp, 1, [0.12, 0.11, 0.1]);
            set(&mut g, ramp, 2, [0.25; 3]);
            set(&mut g, ramp, 3, [0.4, 0.38, 0.35]);
            set(&mut g, ramp, 4, [0.58, 0.56, 0.52]);
            set(&mut g, height, 2, [0.35; 3]);
            link(&mut g, stones, 1, ramp, 0);
            link(&mut g, stones, 1, height, 0);
            link(&mut g, ramp, 0, end, 0);
            link(&mut g, height, 0, end, 3);
            set(&mut g, end, 7, [3.0; 3]);
        }
        _ => {}
    }
    g
}

pub type Pictures<'a> = HashMap<u32, (u32, u32, &'a [u8])>;

struct Eval<'a> {
    g: &'a Graph,
    pictures: &'a Pictures<'a>,
}

fn wrap_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let (fx, fy) = (x - cx, y - cy);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let p = period.max(1);
    let corner =
        |dx: i32, dy: i32| meshplus::noise(seed, ((cx as i32 + dx).rem_euclid(p) + (cy as i32 + dy).rem_euclid(p) * 4099) as u32, 5);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx;
    top + (bottom - top) * sy
}
pub fn tiled_noise(u: f32, v: f32, scale: i32, detail: i32, seed: u32) -> f32 {
    let (mut sum, mut total) = (0.0, 0.0);
    for o in 0..detail.clamp(1, 8) {
        let f = scale.max(1) << o;
        let w = 0.5f32.powi(o);
        sum += wrap_noise(u * f as f32, v * f as f32, f, seed + o as u32) * w;
        total += w;
    }
    sum / total
}

impl Eval<'_> {
    fn input(&self, node: u32, input: usize, uv: Vec3, depth: u32) -> Vec3 {
        let Some(n) = self.g.node(node) else { return Vec3::ZERO };
        if let Some(l) = self.g.source(node, input) {
            return self.output(l.from, l.out, uv, depth + 1);
        }
        let def = BOOK.def(&n.key).and_then(|d| d.inputs.get(input));
        if def.is_some_and(|p| p.name == "UV") {
            return uv;
        }
        Vec3::from(self.g.value(n, &BOOK, input))
    }
    fn output(&self, node: u32, out: usize, uv: Vec3, depth: u32) -> Vec3 {
        if depth > 48 {
            return Vec3::ZERO;
        }
        let Some(n) = self.g.node(node) else { return Vec3::ZERO };
        let get = |i: usize| self.input(node, i, uv, depth);
        let num = |i: usize| get(i).x;
        let int = |i: usize| num(i).round() as i32;
        let grey = |v: f32| Vec3::splat(v);
        match n.key.as_str() {
            "uv" => uv,
            "map_uv" => {
                let p = get(0);
                let (s, c) = num(3).to_radians().sin_cos();
                let d = p - Vec3::new(0.5, 0.5, 0.0);
                let turned = Vec3::new(d.x * c - d.y * s, d.x * s + d.y * c, 0.0) + Vec3::new(0.5, 0.5, 0.0);
                turned * get(1) + get(2)
            }
            "image" => {
                let id = int(1).max(0) as u32;
                let p = get(0);
                let Some(&(w, h, px)) = self.pictures.get(&id) else { return if out == 1 { grey(1.0) } else { Vec3::new(1.0, 0.0, 1.0) } };
                let (x, y) =
                    (((p.x.rem_euclid(1.0) * w as f32) as u32).min(w - 1), (((1.0 - p.y).rem_euclid(1.0) * h as f32) as u32).min(h - 1));
                let i = ((y * w + x) * 4) as usize;
                let Some(c) = px.get(i..i + 4) else { return Vec3::ZERO };
                if out == 1 { grey(f32::from(c[3]) / 255.0) } else { Vec3::new(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])) / 255.0 }
            }
            "colour" | "value" => get(0),
            "noise" => {
                let p = get(0);
                let (scale, detail, seed, warp) = (int(1), int(2), int(3).max(0) as u32, num(4));
                let (mut u, mut v) = (p.x, p.y);
                if warp > 0.0 {
                    let (a, b) = (tiled_noise(u, v, scale, 2, seed + 101) - 0.5, tiled_noise(u, v, scale, 2, seed + 202) - 0.5);
                    u += a * warp / scale.max(1) as f32 * 2.0;
                    v += b * warp / scale.max(1) as f32 * 2.0;
                }
                grey(tiled_noise(u, v, scale, detail, seed))
            }
            "cells" => {
                let p = get(0);
                let scale = int(1).max(1);
                let seed = int(2).max(0) as u32;
                let jitter = num(3).clamp(0.0, 1.0);
                let (x, y) = (p.x * scale as f32, p.y * scale as f32);
                let (cx, cy) = (x.floor() as i32, y.floor() as i32);
                let (mut first, mut second, mut who) = (f32::MAX, f32::MAX, 0u32);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let key = ((cx + dx).rem_euclid(scale) + (cy + dy).rem_euclid(scale) * 4099) as u32;
                        let at = (
                            (cx + dx) as f32 + 0.5 + (meshplus::noise(seed, key, 1) - 0.5) * jitter,
                            (cy + dy) as f32 + 0.5 + (meshplus::noise(seed, key, 2) - 0.5) * jitter,
                        );
                        let d = ((x - at.0).powi(2) + (y - at.1).powi(2)).sqrt();
                        if d < first {
                            second = first;
                            first = d;
                            who = key;
                        } else if d < second {
                            second = d;
                        }
                    }
                }
                match out {
                    0 => grey(first.min(1.0)),
                    1 => grey((second - first).min(1.0)),
                    _ => Vec3::new(meshplus::noise(seed, who, 3), meshplus::noise(seed, who, 4), meshplus::noise(seed, who, 5)),
                }
            }
            "checker" => {
                let p = get(0);
                let k = int(3).max(1) as f32;
                let which = ((p.x * k).floor() as i32 + (p.y * k).floor() as i32).rem_euclid(2) as f32;
                if out == 1 {
                    grey(which)
                } else if which < 0.5 {
                    get(1)
                } else {
                    get(2)
                }
            }
            "bricks" => {
                let p = get(0);
                let (columns, rows) = (int(1).max(1), int(2).max(1));
                let gap = num(3);
                let shift = num(4);
                let vary = num(5);
                let y = p.y * rows as f32;
                let row = y.floor() as i32;
                let x = p.x * columns as f32 + if row.rem_euclid(2) == 1 { shift } else { 0.0 };
                let column = (x.floor() as i32).rem_euclid(columns);
                let (fx, fy) = (x - x.floor(), y - y.floor());
                let tall = columns as f32 / rows as f32;
                let inside = fx > gap * 0.5 * tall.min(1.0) && fx < 1.0 - gap * 0.5 * tall.min(1.0) && fy > gap && fy < 1.0 - gap;
                if out == 0 {
                    grey(if inside { 1.0 } else { 0.0 })
                } else {
                    grey(if inside {
                        (0.75 + (meshplus::noise(9, (column + row.rem_euclid(rows) * 977) as u32, 2) - 0.5) * vary).clamp(0.05, 1.0)
                    } else {
                        0.0
                    })
                }
            }
            "waves" => {
                let p = get(0);
                let count = int(2).max(1) as f32;
                let wobble = num(3);
                let base = if int(1) == 1 { ((p.x - 0.5).powi(2) + (p.y - 0.5).powi(2)).sqrt() } else { p.x };
                let bent = base + (tiled_noise(p.x, p.y, 3, 3, 17) - 0.5) * wobble * 0.25;
                grey(0.5 + 0.5 * (bent * count * std::f32::consts::TAU).sin())
            }
            "gradient" => {
                let p = get(0);
                let (s, c) = num(1).to_radians().sin_cos();
                grey(((p.x - 0.5) * c + (p.y - 0.5) * s + 0.5).clamp(0.0, 1.0))
            }
            "mix" => {
                let blend = Blend::ALL[(int(0).max(0) as usize).min(7)].0;
                Vec3::from(blend.apply(get(2).to_array(), get(3).to_array(), num(1)))
            }
            "ramp" => {
                let t = num(0).clamp(0.0, 1.0);
                let middle = num(2).clamp(0.001, 0.999);
                if t < middle { get(1).lerp(get(3), t / middle) } else { get(3).lerp(get(4), (t - middle) / (1.0 - middle)) }
            }
            "adjust" => {
                let mut c = get(0);
                c = (c - Vec3::splat(0.5)) * num(2) + Vec3::splat(0.5 + num(1));
                let luma = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
                c = Vec3::splat(luma).lerp(c, num(3));
                if num(4) > 0.5 {
                    c = Vec3::ONE - c;
                }
                c.clamp(Vec3::ZERO, Vec3::ONE)
            }
            "math" => grey(math(int(0).max(0) as usize, num(1), num(2))),
            "range" => {
                let (v, a, b, c, d) = (num(0), num(1), num(2), num(3), num(4));
                let mut t = if (b - a).abs() < 1e-9 { 0.0 } else { (v - a) / (b - a) };
                if num(5) > 0.5 {
                    t = t.clamp(0.0, 1.0);
                }
                grey(c + (d - c) * t)
            }
            "split" => grey(get(0)[out.min(2)]),
            "join" => Vec3::new(num(0), num(1), num(2)),
            _ => Vec3::ZERO,
        }
    }
}

pub struct Baked {
    pub colour: Vec<u8>,
    pub roughness: Option<Vec<u8>>,
    pub metallic: Option<Vec<u8>>,
    pub height: Option<Vec<u8>>,
    pub flat: [f32; 4],
    pub glow: [f32; 3],
    pub glow_strength: f32,
    pub bump: f32,
    pub see_through: bool,
}

pub fn bake(g: &Graph, size: u32, pictures: &Pictures) -> Option<Baked> {
    let end = g.output_node(&BOOK)?;
    let size = size.clamp(16, 4096);
    let eval = Eval { g, pictures };
    let wired = |i: usize| g.source(end, i).is_some();
    let rows: Vec<Vec<[f32; 7]>> = (0..size)
        .into_par_iter()
        .map(|y| {
            (0..size)
                .map(|x| {
                    let uv = Vec3::new((x as f32 + 0.5) / size as f32, 1.0 - (y as f32 + 0.5) / size as f32, 0.0);
                    let at = |i: usize| eval.input(end, i, uv, 0);
                    let c = at(0);
                    [c.x, c.y, c.z, at(1).x, at(2).x, at(3).x, at(4).x]
                })
                .collect()
        })
        .collect();
    let pixels: Vec<[f32; 7]> = rows.into_iter().flatten().collect();
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let channel = |k: usize| -> Vec<u8> {
        pixels
            .iter()
            .flat_map(|p| {
                let v = byte(p[k]);
                [v, v, v, 255]
            })
            .collect()
    };
    let colour: Vec<u8> = pixels.iter().flat_map(|p| [byte(p[0]), byte(p[1]), byte(p[2]), byte(p[6])]).collect();
    let middle = Vec3::new(0.5, 0.5, 0.0);
    let constant = |i: usize| eval.input(end, i, middle, 0);
    Some(Baked {
        see_through: pixels.iter().any(|p| p[6] < 0.996),
        colour,
        roughness: wired(2).then(|| channel(4)),
        metallic: wired(1).then(|| channel(3)),
        height: wired(3).then(|| channel(5)),
        flat: [constant(1).x.clamp(0.0, 1.0), constant(2).x.clamp(0.0, 1.0), constant(3).x, constant(4).x],
        glow: constant(5).to_array(),
        glow_strength: constant(6).x,
        bump: constant(7).x,
    })
}

fn put_texture(shared: &mut Shared, held: Option<u32>, name: &str, size: u32, pixels: Vec<u8>) -> u32 {
    match held.filter(|t| shared.texture(*t).is_some_and(|t| t.name.starts_with(name))) {
        Some(t) => {
            shared.update_texture(t, size, size, pixels);
            t
        }
        None => shared.add_texture(name, size, size, pixels),
    }
}

pub fn apply_to(material: &mut Material, baked: Baked, size: u32, shared: &mut Shared) {
    let stem = format!("{}_nodes", material.name);
    let colour = put_texture(shared, material.tex, &format!("{stem}_colour"), size, baked.colour);
    material.tex = Some(colour);
    material.color = [1.0; 3];
    if baked.see_through && material.alpha == AlphaMode::Opaque {
        material.alpha = AlphaMode::Blend;
    }
    for (kind, pixels, flat, suffix) in
        [(MapKind::Roughness, baked.roughness, baked.flat[1], "roughness"), (MapKind::Metal, baked.metallic, baked.flat[0], "metal")]
    {
        match pixels {
            Some(p) => {
                let t = put_texture(shared, material.map(kind), &format!("{stem}_{suffix}"), size, p);
                material.set_map(kind, Some(t));
            }
            None => {
                if material.map(kind).and_then(|t| shared.texture(t)).is_some_and(|t| t.name.starts_with(&stem)) {
                    material.set_map(kind, None);
                }
                if kind == MapKind::Metal {
                    material.metallic = flat;
                } else {
                    material.roughness = flat;
                }
            }
        }
    }
    match baked.height {
        Some(h) => {
            let normals = model::normal_from_height(size, size, &h, baked.bump);
            let t = put_texture(shared, material.normal_map(), &format!("{stem}_normal"), size, normals);
            material.set_normal_map(Some(t));
        }
        None => {
            if material.normal_map().and_then(|t| shared.texture(t)).is_some_and(|t| t.name.starts_with(&stem)) {
                material.set_normal_map(None);
            }
        }
    }
    material.emissive = baked.glow;
    material.emissive_strength = baked.glow_strength;
}

#[derive(Default)]
pub struct MatNodeState {
    pub open: Option<MatId>,
    view: nodeui::View,
    size: u32,
    dirty: bool,
    /// Bake at `size`, whatever changed.
    full: bool,
    /// Baked since the last undo step.
    baked: bool,
    settled: bool,
}

impl BuildTab {
    pub(super) fn open_material_nodes(&mut self, scene: &mut BuildScene, id: MatId) {
        if let Some(m) = scene.mat_mut(id) {
            if m.nodes.is_none() {
                m.nodes = Some(preset("plain"));
            }
        }
        self.matnodes = MatNodeState { open: Some(id), size: 512, ..Default::default() };
        self.geo_view.front = false;
        self.want_panel = Some(docks::NODES);
    }

    fn rebake(&mut self, scene: &mut BuildScene, shared: &mut Shared, id: MatId, size: u32) {
        let Some(mut material) = scene.mat(id).cloned() else { return };
        let Some(graph) = material.nodes.clone() else { return };
        let used: HashSet<u32> =
            graph.nodes.iter().filter(|n| n.key == "image").filter_map(|n| n.values.get(1).map(|v| v[0] as u32)).collect();
        let copies: Vec<(u32, u32, u32, Arc<Vec<u8>>)> =
            used.iter().filter_map(|&t| shared.texture(t).map(|s| (t, s.w, s.h, s.rgba.clone()))).filter(|t| t.1 > 0 && t.2 > 0).collect();
        let pictures: Pictures = copies.iter().map(|c| (c.0, (c.1, c.2, c.3.as_slice()))).collect();
        let Some(baked) = bake(&graph, size, &pictures) else { return };
        apply_to(&mut material, baked, size, shared);
        if let Some(t) = scene.mat_mut(id) {
            *t = material;
        }
        scene.touch();
    }

    /// The material whose nodes are open, while it still exists.
    pub(super) fn material_nodes_open(&self, scene: &BuildScene) -> bool {
        self.matnodes.open.is_some_and(|id| scene.mat(id).is_some())
    }

    /// Whether a change of the nodes waits to be baked at full size and to become one undo step.
    pub(super) fn material_nodes_waiting(&self) -> bool {
        self.matnodes.open.is_some() && !self.matnodes.settled
    }

    /// The bar's part of the open material: `material_nodes_ui` draws the nodes under it.
    pub(super) fn material_nodes_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(material) = self.matnodes.open.and_then(|id| scene.mat_mut(id)) else { return };
        menu::pick(ui, "nodes", "Start from", false, "Replaces the nodes with a ready-made set", |ui| {
            for (key, label) in PRESETS {
                if menu::item(ui, "", &label).clicked() {
                    material.nodes = Some(preset(key));
                    self.matnodes.view = Default::default();
                    (self.matnodes.full, self.matnodes.settled) = (true, false);
                    ui.close();
                }
            }
        });
        crate::theme::kit::ComboBox::from_id_salt("bake_size")
            .selected_text(format!("{} px", self.matnodes.size))
            .width(size::NUMBER_W)
            .show_ui(ui, |ui| {
                for s in [64u32, 128, 256, 512, 1024, 2048] {
                    if crate::theme::kit::selectable_value(ui, &mut self.matnodes.size, s, format!("{s} px")).changed() {
                        self.matnodes.full = true;
                    }
                }
            })
            .response
            .on_hover_text("The size of the textures the nodes make");
        let tip = "Writes the textures at this size. They update by themselves while you edit, and are ordinary textures: the material \
                   looks the same in your game engine";
        if crate::theme::btn_any(ui, "Bake now").on_hover_text(tip).clicked() {
            self.matnodes.full = true;
        }
    }

    pub(super) fn material_nodes_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, shared: &Shared) {
        let Some(material) = self.matnodes.open.and_then(|id| scene.mat_mut(id)) else { return };
        let mut graph = material.nodes.clone().unwrap_or_else(|| preset("plain"));
        let own = format!("{}_nodes", material.name);
        let pictures: Vec<(u32, String)> =
            shared.textures.iter().filter(|t| !t.name.starts_with(&own)).map(|t| (t.id, t.name.clone())).collect();
        if nodeui::show(ui, &mut graph, &BOOK, &mut self.matnodes.view, &pictures) {
            // Moving a card changes nothing that is baked.
            let looks =
                |g: &Graph| (g.links.clone(), g.nodes.iter().map(|n| (n.id, n.key.clone(), format!("{:?}", n.values))).collect::<Vec<_>>());
            if !material.nodes.as_ref().is_some_and(|old| looks(old) == looks(&graph)) {
                self.matnodes.dirty = true;
            }
            material.nodes = Some(graph);
            self.matnodes.settled = false;
        }
    }

    /// Bakes what changed, small while the pointer is held, and makes one undo step of it once it is let go. Every
    /// frame, so a panel put away in the middle of a change leaves nothing behind.
    pub(super) fn material_nodes_settle(&mut self, ctx: &egui::Context, scene: &mut BuildScene, shared: &mut Shared) {
        let Some(id) = self.matnodes.open else { return };
        if scene.mat(id).is_none() {
            self.matnodes.open = None;
            return;
        }
        let held = ctx.input(|i| i.pointer.any_down());
        self.matnodes.baked |= self.matnodes.full || self.matnodes.dirty;
        if std::mem::take(&mut self.matnodes.full) {
            self.rebake(scene, shared, id, self.matnodes.size);
            (self.matnodes.dirty, self.matnodes.settled) = (false, false);
        } else if std::mem::take(&mut self.matnodes.dirty) {
            self.rebake(scene, shared, id, self.matnodes.size.min(if held { 128 } else { 256 }));
        }
        if !held && !self.matnodes.settled && !ctx.text_edit_focused() {
            let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.mat(id)).and_then(|m| m.nodes.clone());
            if saved != scene.mat(id).and_then(|m| m.nodes.clone()) {
                self.rebake(scene, shared, id, self.matnodes.size);
                self.commit(scene, "change material nodes");
            } else if self.matnodes.baked {
                self.commit(scene, "bake material nodes");
            }
            self.matnodes.baked = false;
            self.matnodes.settled = true;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/matnodes/tests.rs"]
mod tests;
