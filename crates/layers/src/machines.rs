//! Old consoles: which colours, sizes and how many colours at once each of them shows.

use std::collections::HashMap;

use crate::pixels::Pixel;

/// One of them.
#[derive(Debug, PartialEq, Eq)]
pub struct Machine {
    /// Its name in files. Never changes.
    pub key: &'static str,
    /// What the user reads.
    pub name: &'static str,
    /// The same, said in a few words.
    pub note: &'static str,
    /// How many bits it has for red, green and blue.
    pub bits: [u32; 3],
    /// How many colours it shows at once.
    pub colours: usize,
    /// The sizes its sprites can have.
    pub sprites: &'static [[u32; 2]],
    /// How many pixels are on its screen.
    pub screen: [u32; 2],
    /// The only colours it can make; any that its bits allow when empty.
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
const SQUARE: &[[u32; 2]] = &[[8, 8], [16, 16], [32, 32], [64, 64]];

/// All that Kiln knows.
pub const MACHINES: [Machine; 7] = [
    Machine {
        key: "game_boy",
        name: "Game Boy",
        note: "4 greens; sprites show 3 of them plus see-through",
        bits: [8, 8, 8],
        colours: 4,
        sprites: &[[8, 8], [8, 16]],
        screen: [160, 144],
        fixed: &GREEN,
    },
    Machine {
        key: "game_boy_color",
        name: "Game Boy Color",
        note: "15-bit colour, 4 per palette (3 plus see-through for sprites)",
        bits: [5, 5, 5],
        colours: 3,
        sprites: &[[8, 8], [8, 16]],
        screen: [160, 144],
        fixed: &[],
    },
    Machine {
        key: "nes",
        name: "NES",
        note: "fixed 54-colour set, 3 colours per sprite palette",
        bits: [8, 8, 8],
        colours: 3,
        sprites: &[[8, 8], [8, 16]],
        screen: [256, 240],
        fixed: &NES,
    },
    Machine {
        key: "snes",
        name: "SNES",
        note: "15-bit colour, 15 colours plus see-through per palette",
        bits: [5, 5, 5],
        colours: 15,
        sprites: &[[8, 8], [16, 16], [32, 32], [64, 64]],
        screen: [256, 224],
        fixed: &[],
    },
    Machine {
        key: "mega_drive",
        name: "Mega Drive",
        note: "9-bit colour, 15 colours plus see-through per palette",
        bits: [3, 3, 3],
        colours: 15,
        sprites: &[[8, 8], [8, 16], [8, 24], [8, 32], [16, 16], [24, 24], [32, 32]],
        screen: [320, 224],
        fixed: &[],
    },
    Machine {
        key: "gba",
        name: "GBA",
        note: "15-bit colour, 15 colours plus see-through per 4bpp palette",
        bits: [5, 5, 5],
        colours: 15,
        sprites: &[[8, 8], [16, 16], [32, 32], [64, 64], [16, 8], [32, 8], [32, 16], [64, 32], [8, 16], [8, 32], [16, 32], [32, 64]],
        screen: [240, 160],
        fixed: &[],
    },
    Machine {
        key: "pico_8",
        name: "PICO-8",
        note: "16 fixed colours, 128 × 128 screen",
        bits: [8, 8, 8],
        colours: 16,
        sprites: SQUARE,
        screen: [128, 128],
        fixed: &PICO,
    },
];

/// How many of the most used colours are looked at when there are too many: comparing all of them would take very long.
const MOST_COMPARED: usize = 1024;

/// How far two colours are apart for the eye, squared: green counts most and blue least.
fn apart(a: [u8; 3], b: [u8; 3]) -> u32 {
    a.iter().zip(b).zip([3, 4, 2]).map(|((a, b), weight)| u32::from(a.abs_diff(b)).pow(2) * weight).sum()
}

impl Machine {
    /// The one with this name in files.
    pub fn from_key(key: &str) -> Option<&'static Machine> {
        MACHINES.iter().find(|machine| machine.key == key)
    }

    /// A colour as it shows it.
    pub fn shows(&self, colour: [u8; 3]) -> [u8; 3] {
        if let Some(near) = self.fixed.iter().min_by_key(|own| apart(**own, colour)) {
            return *near;
        }
        std::array::from_fn(|k| {
            let top = (1 << self.bits[k]) - 1;
            let step = (u32::from(colour[k]) * top + 127) / 255;
            ((step * 255 + top / 2) / top) as u8
        })
    }

    /// The colours it would show a picture with. `used` are the colours of the picture with how many pixels have each. The
    /// ones that are most alike are joined until there are as few as it shows at once.
    pub fn fitted(&self, used: &[([u8; 3], usize)]) -> Vec<[u8; 3]> {
        let mut shown: HashMap<[u8; 3], usize> = HashMap::new();
        for (colour, count) in used {
            *shown.entry(self.shows(*colour)).or_default() += count;
        }
        let mut left: Vec<([u8; 3], usize)> = shown.into_iter().collect();
        // By the colour when as many pixels have it, so that the same picture always gives the same.
        left.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        left.truncate(MOST_COMPARED);
        while left.len() > self.colours {
            let pairs = (0..left.len()).flat_map(|a| (a + 1..left.len()).map(move |b| (a, b)));
            let loss = |(a, b): &(usize, usize)| u64::from(apart(left[*a].0, left[*b].0)) * left[*a].1.min(left[*b].1) as u64;
            let Some((a, b)) = pairs.min_by_key(loss) else { break };
            let (colour, count) = left.remove(b);
            if count > left[a].1 {
                left[a].0 = colour;
            }
            left[a].1 += count;
        }
        left.into_iter().map(|(colour, _)| colour).collect()
    }

    /// What of a picture it cannot show, in words. `used` are the pixels that are not clear, with how many there are of each.
    pub fn problems(&self, [w, h]: [u32; 2], used: &[(Pixel, usize)]) -> Vec<String> {
        let mut out = vec![];
        let wrong = used.iter().filter(|([r, g, b, a], _)| *a < 255 || self.shows([*r, *g, *b]) != [*r, *g, *b]).count();
        if wrong > 0 {
            out.push(format!("{} {} cannot show", kiln_base::text::count(wrong, "colour"), self.name));
        }
        if used.len() > self.colours {
            out.push(format!("{} used, the most is {}", kiln_base::text::count(used.len(), "colour"), self.colours));
        }
        if w % 8 != 0 || h % 8 != 0 {
            out.push(format!("{w} × {h} does not divide into 8 × 8 tiles"));
        } else if !self.sprites.contains(&[w, h]) {
            out.push(format!("{w} × {h} is not the size of a sprite, so it needs several"));
        }
        if w > self.screen[0] || h > self.screen[1] {
            out.push(format!("larger than the screen of {} × {}", self.screen[0], self.screen[1]));
        }
        out
    }
}
