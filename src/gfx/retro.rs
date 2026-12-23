//! Old game hardware: what colours, sizes and palettes each machine shows, and moving pictures into them. Shared by
//! Pixel and Paint.

pub type Rgba = [u8; 4];

pub struct Machine {
    pub name: &'static str,
    pub note: &'static str,
    pub bits: [u8; 3],
    pub colours: usize,
    pub sprites: &'static [(u32, u32)],
    pub screen: (u32, u32),
    pub fixed: &'static [[u8; 3]],
}

const GREEN: [[u8; 3]; 4] = [[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]];
const PICO: [[u8; 3]; 16] = [
    [0, 0, 0],
    [29, 43, 83],
    [126, 37, 83],
    [0, 135, 81],
    [171, 82, 54],
    [95, 87, 79],
    [194, 195, 199],
    [255, 241, 232],
    [255, 0, 77],
    [255, 163, 0],
    [255, 236, 39],
    [0, 228, 54],
    [41, 173, 255],
    [131, 118, 156],
    [255, 119, 168],
    [255, 204, 170],
];
const NES: [[u8; 3]; 54] = [
    [124, 124, 124],
    [0, 0, 252],
    [0, 0, 188],
    [68, 40, 188],
    [148, 0, 132],
    [168, 0, 32],
    [168, 16, 0],
    [136, 20, 0],
    [80, 48, 0],
    [0, 120, 0],
    [0, 104, 0],
    [0, 88, 0],
    [0, 64, 88],
    [0, 0, 0],
    [188, 188, 188],
    [0, 120, 248],
    [0, 88, 248],
    [104, 68, 252],
    [216, 0, 204],
    [228, 0, 88],
    [248, 56, 0],
    [228, 92, 16],
    [172, 124, 0],
    [0, 184, 0],
    [0, 168, 0],
    [0, 168, 68],
    [0, 136, 136],
    [248, 248, 248],
    [60, 188, 252],
    [104, 136, 252],
    [152, 120, 248],
    [248, 120, 248],
    [248, 88, 152],
    [248, 120, 88],
    [252, 160, 68],
    [248, 184, 0],
    [184, 248, 24],
    [88, 216, 84],
    [88, 248, 152],
    [0, 232, 216],
    [120, 120, 120],
    [252, 252, 252],
    [164, 228, 252],
    [184, 184, 248],
    [216, 184, 248],
    [248, 184, 248],
    [248, 164, 192],
    [240, 208, 176],
    [252, 224, 168],
    [248, 216, 120],
    [216, 248, 120],
    [184, 248, 184],
    [184, 248, 216],
    [0, 252, 252],
];
const SQUARE: &[(u32, u32)] = &[(8, 8), (16, 16), (32, 32), (64, 64)];

pub const MACHINES: [Machine; 7] = [
    Machine {
        name: "Game Boy",
        note: "4 greens; sprites show 3 of them plus see-through",
        bits: [8, 8, 8],
        colours: 4,
        sprites: &[(8, 8), (8, 16)],
        screen: (160, 144),
        fixed: &GREEN,
    },
    Machine {
        name: "Game Boy Color",
        note: "15-bit colour, 4 per palette (3 plus see-through for sprites)",
        bits: [5, 5, 5],
        colours: 3,
        sprites: &[(8, 8), (8, 16)],
        screen: (160, 144),
        fixed: &[],
    },
    Machine {
        name: "NES",
        note: "fixed 54-colour set, 3 colours per sprite palette",
        bits: [8, 8, 8],
        colours: 3,
        sprites: &[(8, 8), (8, 16)],
        screen: (256, 240),
        fixed: &NES,
    },
    Machine {
        name: "SNES",
        note: "15-bit colour, 15 colours plus see-through per palette",
        bits: [5, 5, 5],
        colours: 15,
        sprites: &[(8, 8), (16, 16), (32, 32), (64, 64)],
        screen: (256, 224),
        fixed: &[],
    },
    Machine {
        name: "Mega Drive",
        note: "9-bit colour, 15 colours plus see-through per palette",
        bits: [3, 3, 3],
        colours: 15,
        sprites: &[(8, 8), (8, 16), (8, 24), (8, 32), (16, 16), (24, 24), (32, 32)],
        screen: (320, 224),
        fixed: &[],
    },
    Machine {
        name: "GBA",
        note: "15-bit colour, 15 colours plus see-through per 4bpp palette",
        bits: [5, 5, 5],
        colours: 15,
        sprites: &[(8, 8), (16, 16), (32, 32), (64, 64), (16, 8), (32, 8), (32, 16), (64, 32), (8, 16), (8, 32), (16, 32), (32, 64)],
        screen: (240, 160),
        fixed: &[],
    },
    Machine {
        name: "PICO-8",
        note: "16 fixed colours, 128 × 128 screen",
        bits: [8, 8, 8],
        colours: 16,
        sprites: SQUARE,
        screen: (128, 128),
        fixed: &PICO,
    },
];

/// The machine called `name`.
pub fn machine(name: &str) -> Option<&'static Machine> {
    MACHINES.iter().find(|m| m.name == name)
}

fn distance(a: Rgba, b: Rgba) -> u32 {
    let d = |k: usize| (a[k] as i32 - b[k] as i32).pow(2) as u32;
    3 * d(0) + 4 * d(1) + 2 * d(2) + 4 * d(3)
}

pub fn nearest(c: Rgba, palette: &[Rgba]) -> Option<usize> {
    (0..palette.len()).min_by_key(|k| distance(c, palette[*k]))
}

pub fn on_machine(c: Rgba, m: &Machine) -> Rgba {
    if !m.fixed.is_empty() {
        let set: Vec<Rgba> = m.fixed.iter().map(|f| [f[0], f[1], f[2], 255]).collect();
        return nearest([c[0], c[1], c[2], 255], &set).map_or(c, |k| set[k]);
    }
    let cut = |v: u8, bits: u8| {
        let top = (1u32 << bits) - 1;
        let level = (v as u32 * top + 127) / 255;
        ((level * 255 + top / 2) / top) as u8
    };
    [cut(c[0], m.bits[0]), cut(c[1], m.bits[1]), cut(c[2], m.bits[2]), 255]
}

pub fn used<'a>(cels: impl Iterator<Item = &'a Vec<u8>>) -> Vec<(Rgba, usize)> {
    let mut count: std::collections::HashMap<Rgba, usize> = Default::default();
    for cel in cels {
        for p in cel.chunks_exact(4) {
            if p[3] > 0 {
                *count.entry([p[0], p[1], p[2], p[3]]).or_default() += 1;
            }
        }
    }
    let mut v: Vec<(Rgba, usize)> = count.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

pub fn reduce(colours: &[(Rgba, usize)], limit: usize) -> Vec<Rgba> {
    let mut left: Vec<(Rgba, usize)> = colours.iter().take(1024).copied().collect();
    while left.len() > limit.max(1) {
        let mut best = (u64::MAX, 0, 1);
        for a in 0..left.len() {
            for b in a + 1..left.len() {
                let cost = distance(left[a].0, left[b].0) as u64 * left[a].1.min(left[b].1) as u64;
                if cost < best.0 {
                    best = (cost, a, b);
                }
            }
        }
        let (_, a, b) = best;
        let gone = left.remove(b);
        if gone.1 > left[a].1 {
            left[a].0 = gone.0;
        }
        left[a].1 += gone.1;
    }
    left.into_iter().map(|x| x.0).collect()
}

/// The palette machine `m` would show a picture of the colours `used` with: each as the machine makes it, the closest
/// ones merged down to as many as it has at once.
pub fn fitted(used: &[(Rgba, usize)], m: &Machine) -> Vec<Rgba> {
    let mut shown: std::collections::HashMap<Rgba, usize> = Default::default();
    for (c, n) in used {
        *shown.entry(on_machine(*c, m)).or_default() += n;
    }
    let mut shown: Vec<(Rgba, usize)> = shown.into_iter().collect();
    // The colour breaks ties, so the same picture always gives the same palette.
    shown.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    reduce(&shown, m.colours)
}

pub fn snap_cel(cel: &mut [u8], palette: &[Rgba]) {
    let mut seen: std::collections::HashMap<Rgba, Rgba> = Default::default();
    for p in cel.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let c = [p[0], p[1], p[2], p[3]];
        let to = *seen.entry(c).or_insert_with(|| nearest(c, palette).map_or(c, |k| palette[k]));
        p.copy_from_slice(&to);
    }
}

pub fn swap_colour(cel: &mut [u8], from: Rgba, to: Rgba) {
    for p in cel.chunks_exact_mut(4) {
        if p == from {
            p.copy_from_slice(&to);
        }
    }
}

pub fn problems(m: &Machine, size: (u32, u32), colours: &[(Rgba, usize)]) -> Vec<String> {
    let mut out = vec![];
    let off = colours.iter().filter(|(c, _)| c[3] < 255 || on_machine(*c, m) != *c).count();
    if off > 0 {
        out.push(format!("{off} colour{} the machine cannot show", if off == 1 { "" } else { "s" }));
    }
    if colours.len() > m.colours {
        out.push(format!("{} colours used, the limit is {}", colours.len(), m.colours));
    }
    if size.0 % 8 != 0 || size.1 % 8 != 0 {
        out.push(format!("{} × {} does not divide into 8 × 8 tiles", size.0, size.1));
    } else if !m.sprites.is_empty() && !m.sprites.contains(&size) {
        out.push(format!("{} × {} is not a hardware sprite size, so it needs several sprites", size.0, size.1));
    }
    if size.0 > m.screen.0 || size.1 > m.screen.1 {
        out.push(format!("larger than the {} × {} screen", m.screen.0, m.screen.1));
    }
    out
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/retro/tests.rs"]
mod tests;
