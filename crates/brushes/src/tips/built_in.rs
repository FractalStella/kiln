//! The tips and textures that Kiln comes with. Each is worked out when it is first used.

use kiln_base::chance::{clouds, speck};

use super::{Mask, shapes};

/// One layer of [`clouds`].
pub fn hills(x: f32, y: f32, repeat: i32, seed: u32) -> f32 {
    clouds(x, y, repeat, seed, 1)
}

/// The tips, as a brush names them.
pub const TIPS: &[&str] = &[
    "Round",
    "Soft round",
    "Pencil",
    "Chalk",
    "Ink blob",
    "Splatter",
    "Square",
    "Flat bristle",
    "Charcoal",
    "Leaf",
    "Star",
    "Dry bristle",
    "Sponge",
    "Stipple",
    "Pastel",
    "Chalk stick",
    "Rake",
    "Grass",
    "Foliage",
    "Cloud",
    "Graphite",
    "Worn round",
    "Heart",
    "Lace heart",
    "Fern",
    "Ivy leaf",
    "Petal",
    "Bubble",
    "Dotted ring",
    "Sparkle",
    "Ripples",
    "Crackle",
    "Strands",
    "Scratches",
    "Debris",
    "Pitted",
    "Worn square",
    "Broken chalk",
    "Machine parts",
    "Blobs",
    "Claws",
    "Spines",
    "Bloom",
    "Scribble",
    "Drops",
    "Dapples",
    "Hatch lines",
    "Ridge",
];
/// The first tips are 128 × 128; the rest are 256 × 256, because their fine detail (blades, leaves, crumbs) needs it on
/// big stamps.
const SMALL_TIPS: usize = 15;
/// The textures, as a brush names them.
pub const GRAINS: &[&str] = &[
    "Paper",
    "Canvas",
    "Noise",
    "Sponge",
    "Linen",
    "Rough",
    "Watercolour paper",
    "Charcoal paper",
    "Stipple",
    "Gesso",
    "Hatching",
    "Coarse canvas",
    "Screentone",
    "Halftone",
    "Blotches",
    "Creases",
    "Scale skin",
];

/// Draws a tip.
pub fn tip(name: &str) -> Mask {
    let n = if TIPS.iter().position(|t| *t == name).is_some_and(|k| k >= SMALL_TIPS) { 256usize } else { 128 };
    let mut a = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r = (u * u + v * v).sqrt();
            let (xi, yi) = (x as i32, y as i32);
            let edge = |r: f32, w: f32| (1.0 - (r - (1.0 - w)) / w).clamp(0.0, 1.0);
            let c = match name {
                "Soft round" => (1.0 - r).max(0.0).powf(1.6),
                "Pencil" => edge(r, 0.08) * (0.35 + 0.65 * (speck(xi, yi, 3) > 0.45) as u8 as f32) * (0.6 + 0.4 * speck(xi / 2, yi / 2, 9)),
                "Chalk" => {
                    let rr = r + (clouds(u * 3.0 + 9.0, v * 3.0, 64, 4, 3) - 0.5) * 0.5;
                    edge(rr, 0.1) * (clouds(u * 18.0, v * 18.0, 256, 7, 2) * 1.6 - 0.2).clamp(0.0, 1.0)
                }
                "Ink blob" => {
                    let ang = v.atan2(u);
                    let rr = r / (0.82 + 0.1 * (ang * 3.0).sin() + 0.06 * (ang * 7.0 + 1.0).sin());
                    edge(rr, 0.05)
                }
                "Splatter" => {
                    let mut m: f32 = 0.0;
                    for k in 0..22 {
                        let (cx, cy) = (speck(k, 1, 5) * 1.6 - 0.8, speck(k, 2, 5) * 1.6 - 0.8);
                        let rad = 0.04 + speck(k, 3, 5).powi(3) * 0.28;
                        let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt();
                        m = m.max(edge(d / rad, 0.2));
                    }
                    if r > 1.0 { 0.0 } else { m }
                }
                "Square" => {
                    let d = u.abs().max(v.abs());
                    edge(d, 0.04)
                }
                "Flat bristle" => {
                    let bristle = (speck(((u + 1.0) * 26.0) as i32, 0, 11) * 0.7 + 0.3) * (0.7 + 0.3 * speck(xi / 3, yi, 2));
                    let d = (u.abs() * 1.0).max(v.abs() * 3.2);
                    edge(d, 0.15) * bristle
                }
                "Charcoal" => {
                    let rr = r + (clouds(u * 2.0, v * 2.0 + 4.0, 64, 8, 3) - 0.5) * 0.6;
                    edge(rr, 0.25) * (clouds(u * 30.0, v * 6.0, 512, 1, 2) * 1.8 - 0.4).clamp(0.0, 1.0)
                }
                "Leaf" => {
                    let d = (u * u / 0.9 + (v * 2.4).powi(2)).sqrt() + if u.abs() < 0.03 { 0.4 } else { 0.0 } * (1.0 - u.abs() / 0.03);
                    edge(d, 0.08)
                }
                "Star" => {
                    let ang = v.atan2(u);
                    let e = 0.4 + 0.6 * ((ang * 2.5).cos().abs()).powf(6.0);
                    edge(r / e, 0.06)
                }
                "Dry bristle" => {
                    let lines = (speck(((u + 1.0) * 40.0) as i32, 0, 17) * 1.4 - 0.25).clamp(0.0, 1.0);
                    let streak = 0.55 + 0.45 * speck(((u + 1.0) * 40.0) as i32, yi / 6, 18);
                    edge(u.abs().max(v.abs() * 1.15), 0.12) * lines * streak
                }
                "Sponge" => {
                    let rr = r + (clouds(u * 3.0, v * 3.0 + 2.0, 64, 14, 3) - 0.5) * 0.4;
                    edge(rr, 0.2) * ((clouds(u * 9.0, v * 9.0, 128, 15, 4) - 0.38) * 4.0).clamp(0.0, 1.0)
                }
                "Stipple" => {
                    let cell = 9.0;
                    let (gx, gy) = ((u + 1.0) * cell, (v + 1.0) * cell);
                    let (ci, cj) = (gx.floor() as i32, gy.floor() as i32);
                    let (px, py) = (ci as f32 + 0.2 + 0.6 * speck(ci, cj, 19), cj as f32 + 0.2 + 0.6 * speck(ci, cj, 20));
                    let d = ((gx - px).powi(2) + (gy - py).powi(2)).sqrt();
                    edge(r, 0.1) * (1.0 - d / (0.2 + 0.25 * speck(ci, cj, 21))).clamp(0.0, 1.0).powf(0.6)
                }
                "Pastel" => {
                    let rr = r + (clouds(u * 2.5, v * 2.5 + 7.0, 64, 22, 3) - 0.5) * 0.35;
                    edge(rr, 0.18) * ((clouds(u * 40.0, v * 40.0, 512, 23, 2) - 0.2) * 1.9).clamp(0.0, 1.0)
                }
                _ => fine_tip(name, u, v, r).or_else(|| shapes::tip(name, u, v, r)).unwrap_or_else(|| edge(r, 0.03)),
            };
            a[y * n + x] = (c.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    Mask { w: n, h: n, a }
}

/// The first 256 px tips at (u, v) in -1..1, r from the middle; None for any other name.
fn fine_tip(name: &str, u: f32, v: f32, r: f32) -> Option<f32> {
    let edge = |r: f32, w: f32| (1.0 - (r - (1.0 - w)) / w).clamp(0.0, 1.0);
    Some(match name {
        // A broken stick of chalk laid on its side: a slanted, crumbly-edged slab with pits in it.
        "Chalk stick" => {
            let (p, q) = (u * 0.8 + v * 0.6, -u * 0.6 + v * 0.8);
            let wob = (clouds(p * 3.0 + 5.0, q * 3.0, 64, 101, 3) - 0.5) * 0.35;
            let d = (p.abs() * 1.05).max(q.abs() * 2.6) + wob;
            let pits = ((clouds(u * 20.0, v * 20.0, 256, 102, 3) - 0.28) * 2.6).clamp(0.0, 1.0);
            edge(d, 0.12) * pits
        }
        // Six round prongs in a row, for hair, fur and wood grain in one stroke.
        "Rake" => {
            let mut m: f32 = 0.0;
            for k in 0..6 {
                let cx = -0.78 + k as f32 * 0.312;
                let d = ((u - cx).powi(2) + (v * 0.9).powi(2)).sqrt() / 0.12;
                m = m.max(edge(d, 0.35));
            }
            m
        }
        // Blades of grass fanning up from the bottom, each tapering to a point.
        "Grass" => {
            let mut m: f32 = 0.0;
            for k in 0..22 {
                let root = -0.55 + speck(k, 1, 121) * 1.1;
                let lean = (speck(k, 2, 121) - 0.5) * 0.6;
                let tall = 1.0 + speck(k, 3, 121) * 0.85;
                // How far up the blade (0 at the root at the bottom, 1 at its tip), then its centre line there.
                let t = (0.95 - v) / tall;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let x = root + lean * t * t;
                let w = 0.035 * (1.0 - t).powf(0.7) + 0.003;
                m = m.max(((w - (u - x).abs()) * 200.0).clamp(0.0, 1.0) * (0.75 + 0.25 * speck(k, 4, 121)));
            }
            m
        }
        // A cluster of leaves: soft-edged ovals at random turns, denser in the middle.
        "Foliage" => {
            let mut m: f32 = 0.0;
            for k in 0..24 {
                let (cr, ca) = (speck(k, 1, 131).sqrt() * 0.68, speck(k, 2, 131) * std::f32::consts::TAU);
                let (cx, cy) = (cr * ca.cos(), cr * ca.sin());
                let turn = speck(k, 3, 131) * std::f32::consts::PI;
                let (s, c) = turn.sin_cos();
                let (p, q) = ((u - cx) * c + (v - cy) * s, -(u - cx) * s + (v - cy) * c);
                let size = 0.1 + speck(k, 4, 131) * 0.1;
                let d = ((p / size).powi(2) + (q / (size * 0.5)).powi(2)).sqrt();
                m = m.max(edge(d, 0.25) * (0.7 + 0.3 * speck(k, 5, 131)));
            }
            m
        }
        // A soft billow: lumps of noise inside a round falloff.
        "Cloud" => {
            let f = clouds(u * 2.5 + 3.0, v * 2.5, 64, 141, 5);
            let body = (1.0 - r).max(0.0).powf(0.7);
            ((f * 1.6 - 0.45) * body * 2.2).clamp(0.0, 1.0)
        }
        // A worn pencil lead: an uneven rim and crumbs coarse enough to still show on a stamp a few pixels wide.
        "Graphite" => {
            let rim = r + (clouds(u * 3.0 + 11.0, v * 3.0, 64, 201, 3) - 0.5) * 0.35;
            let crumbs = ((clouds(u * 10.0, v * 10.0, 256, 202, 3) - 0.3) * 2.6).clamp(0.0, 1.0);
            edge(rim, 0.35) * (0.25 + 0.75 * crumbs)
        }
        // Solid in the middle, breaking up into grains towards the edge, like a fingertip or a worn stump.
        "Worn round" => {
            let grains = clouds(u * 14.0 + 5.0, v * 14.0, 256, 211, 3);
            let left = ((1.0 - r) / 0.45).clamp(0.0, 1.0);
            ((left + grains - 0.75) * 4.0).clamp(0.0, 1.0) * left.powf(0.3)
        }
        _ => return None,
    })
}

/// Draws a texture.
pub fn grain(name: &str) -> Mask {
    let n = 256usize;
    let mut a = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let (xi, yi) = (x as i32, y as i32);
            let g = match name {
                "Canvas" => {
                    let wx = ((u * 48.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(0.6);
                    let wy = ((v * 48.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(0.6);
                    (if ((u * 48.0) as i32 + (v * 48.0) as i32) % 2 == 0 { wx } else { wy }) * 0.7
                        + clouds(u * 16.0, v * 16.0, 16, 2, 2) * 0.3
                }
                // Heavy painting canvas: 24 threads each way, passing over and under one another.
                "Coarse canvas" => {
                    let (tx, ty) = (u * 24.0, v * 24.0);
                    let (i, j) = (tx.floor() as i32, ty.floor() as i32);
                    let over = |f: f32| (f.fract() * std::f32::consts::PI).sin();
                    // How round the thread on top is across itself, how far it bows along itself, and which thread it is.
                    let (across, along, thread) =
                        if (i + j) % 2 == 0 { (over(ty), over(tx), speck(j, 0, 171)) } else { (over(tx), over(ty), speck(i, 1, 171)) };
                    let weave = across.max(0.0).powf(0.6) * (0.7 + 0.3 * along) * (0.8 + 0.2 * thread);
                    weave * 0.85 + clouds(u * 64.0, v * 64.0, 64, 172, 2) * 0.15
                }
                "Noise" => speck(xi, yi, 21) * 0.5 + speck(xi / 2, yi / 2, 22) * 0.5,
                "Sponge" => {
                    let f = clouds(u * 12.0, v * 12.0, 12, 31, 4);
                    ((f - 0.42) * 4.0).clamp(0.0, 1.0)
                }
                "Linen" => {
                    let f = clouds(u * 64.0, v * 4.0, 64, 41, 2) * 0.5 + clouds(u * 4.0, v * 64.0, 4, 43, 2) * 0.5;
                    ((f - 0.3) * 1.8).clamp(0.0, 1.0)
                }
                "Rough" => {
                    let f = clouds(u * 8.0, v * 8.0, 8, 51, 5);
                    ((f - 0.35) * 2.2).clamp(0.0, 1.0) * (0.75 + 0.25 * speck(xi, yi, 52))
                }
                "Watercolour paper" => {
                    let f = clouds(u * 24.0, v * 24.0, 24, 71, 4) * 0.7 + speck(xi, yi, 72) * 0.3;
                    ((f - 0.25) * 1.6).clamp(0.0, 1.0)
                }
                "Charcoal paper" => {
                    let f = clouds(u * 48.0, v * 48.0, 48, 81, 2) * 0.6 + speck(xi, yi, 82) * 0.4;
                    ((f - 0.4) * 3.0).clamp(0.0, 1.0)
                }
                // Brushed primer: long upright streaks over a fine tooth.
                "Gesso" => {
                    // Noise along x alone, so the streaks run the tile's height and it still tiles.
                    let streak = hills(u * 96.0, 0.0, 96, 151) * 0.6 + hills(u * 192.0, 0.0, 192, 153) * 0.4;
                    let tooth = clouds(u * 48.0, v * 48.0, 48, 152, 2);
                    ((streak * 0.65 + tooth * 0.35 - 0.25) * 1.9).clamp(0.0, 1.0)
                }
                // Diagonal lines 8 texels apart (256 is a multiple, so it tiles), slightly uneven in weight.
                "Hatching" => {
                    let d = ((xi + yi) % 8) as f32 - 3.5;
                    let line = (1.0 - (d.abs() - 0.8).max(0.0) / 1.5).clamp(0.0, 1.0);
                    line * (0.8 + 0.2 * clouds(u * 8.0, v * 8.0, 8, 161, 2))
                }
                "Stipple" => {
                    let (gx, gy) = (u * 64.0, v * 64.0);
                    let (ci, cj) = (gx.floor() as i32, gy.floor() as i32);
                    let (px, py) = (ci as f32 + 0.5 + (speck(ci, cj, 91) - 0.5) * 0.5, cj as f32 + 0.5 + (speck(ci, cj, 92) - 0.5) * 0.5);
                    let d = ((gx - px).powi(2) + (gy - py).powi(2)).sqrt();
                    (1.0 - d / 0.55).clamp(0.0, 1.0)
                }
                _ => shapes::grain(name, u, v).unwrap_or_else(|| {
                    let f = clouds(u * 32.0, v * 32.0, 32, 61, 3);
                    ((f - 0.25) * 1.7).clamp(0.0, 1.0) * (0.8 + 0.2 * speck(xi, yi, 62))
                }),
            };
            a[y * n + x] = (g.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    Mask { w: n, h: n, a }
}
