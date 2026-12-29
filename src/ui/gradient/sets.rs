//! The ready-made gradients, in sets. All of Kiln's own colours. A ramp's colours are spread evenly from 0 to 1.

use super::Stop;

/// Added to a colour: that end is fully see-through.
const CLEAR: u32 = 1 << 24;

pub type Ramp = (&'static str, &'static [u32]);

pub const SETS: [(&str, &[Ramp]); 12] = [
    (
        "Basics",
        &[
            ("Mono", &[0x000000, 0xffffff]),
            ("Warm grey", &[0x1c1613, 0x8a7d74, 0xf4ede6]),
            ("Cool grey", &[0x10151d, 0x6f7c8c, 0xeef3f8]),
            ("Sunset", &[0x261454, 0xbe326e, 0xff8c32, 0xffe182]),
            ("Rainbow", &[0xe62828, 0xfac828, 0x3cc850, 0x3282f0, 0x963cdc]),
            ("Fire", &[0x0a0000, 0xa01400, 0xff7800, 0xffe678, 0xffffff]),
            ("Ice", &[0x0a1e50, 0x2878c8, 0x96dcfa, 0xffffff]),
            ("Chrome", &[0x282c34, 0xdce2ec, 0x5a606c, 0xfafcff, 0x787e8a]),
            ("Forest", &[0x082818, 0x1e6e32, 0x8cbe46, 0xebf096]),
        ],
    ),
    (
        "Fades",
        &[
            ("Black to clear", &[0x000000, CLEAR]),
            ("White to clear", &[0xffffff, 0xffffff | CLEAR]),
            ("Shadow to clear", &[0x2a1a4a, 0x2a1a4a | CLEAR]),
            ("Warm light to clear", &[0xffd9a0, 0xffd9a0 | CLEAR]),
            ("Cool light to clear", &[0xa8d8ff, 0xa8d8ff | CLEAR]),
            ("Red to clear", &[0xd82838, 0xd82838 | CLEAR]),
            ("Green to clear", &[0x2f9e55, 0x2f9e55 | CLEAR]),
            ("Blue to clear", &[0x2a62d8, 0x2a62d8 | CLEAR]),
            ("Band", &[CLEAR, 0x000000, CLEAR]),
            ("Soft edges", &[0x000000, CLEAR, CLEAR, 0x000000]),
        ],
    ),
    (
        "Sky",
        &[
            ("Clear noon", &[0x2f6fd0, 0x6fb0ee, 0xcfeaff]),
            ("Deep blue", &[0x0b2a6b, 0x2e6bbf, 0x9ccbf0]),
            ("Overcast", &[0x6b7683, 0x9aa5b0, 0xd5dbe0]),
            ("Storm", &[0x181c28, 0x3c4560, 0x6e7488, 0xa8a89c]),
            ("Dawn", &[0x3a3f78, 0x9a6fa8, 0xf0a090, 0xffe0b8]),
            ("Morning gold", &[0x5a8ac8, 0xbcd0e0, 0xffe2a0, 0xffc870]),
            ("Golden hour", &[0x4a3a6a, 0xc0607a, 0xf59a50, 0xffe090]),
            ("Red dusk", &[0x1a1040, 0x6a2058, 0xc83848, 0xf88838]),
            ("Twilight", &[0x0a0c28, 0x22205c, 0x5c4a90, 0xd090a8]),
            ("Night", &[0x02030a, 0x0a1030, 0x1c2a58]),
            ("Aurora", &[0x040a1e, 0x0c4a58, 0x38c888, 0x7060c0, 0x100828]),
        ],
    ),
    (
        "Water",
        &[
            ("Shallows", &[0x0e6f86, 0x38b8b8, 0xc8f4e4]),
            ("Lagoon", &[0x063a52, 0x0a8a94, 0x58d0b8, 0xf0f8d8]),
            ("Open sea", &[0x020f2a, 0x0a3a6e, 0x1e7aa8]),
            ("Abyss", &[0x000208, 0x021428, 0x083858]),
            ("Glacier", &[0x3a6a90, 0x8ac0d8, 0xd8f0f8, 0xffffff]),
            ("River", &[0x1c3a34, 0x3a7060, 0x86b098]),
            ("Swamp", &[0x141a0c, 0x3a4a1c, 0x7a8438]),
            ("Foam", &[0x4a98b0, 0xa8dce0, 0xffffff]),
        ],
    ),
    (
        "Earth",
        &[
            ("Grass", &[0x1a3a14, 0x3f7a26, 0x86b83a, 0xd8e878]),
            ("Spring leaves", &[0x3a6a20, 0x8ac040, 0xf0f4a0]),
            ("Autumn", &[0x3a1408, 0x8a2c10, 0xd86818, 0xf4b830]),
            ("Soil", &[0x120a06, 0x3a2414, 0x6e4a2c, 0xa07c50]),
            ("Sand", &[0x8a6a3c, 0xc8a870, 0xf4e4b8]),
            ("Clay", &[0x4a1c10, 0x9a442a, 0xd08860, 0xf0c8a0]),
            ("Stone", &[0x23252a, 0x555a60, 0x8e9294, 0xc6c6c0]),
            ("Moss rock", &[0x202420, 0x4a5240, 0x6e8038, 0xa8b860]),
            ("Wood", &[0x2a1408, 0x6a3a18, 0xa86c30, 0xd8a868]),
            ("Snow shade", &[0x6878a0, 0xb0c0dc, 0xeef4ff, 0xffffff]),
        ],
    ),
    (
        "Light",
        &[
            ("Candle", &[0x200800, 0x8a3000, 0xf09020, 0xfff0b0]),
            ("Embers", &[0x0c0202, 0x4a0a04, 0xc02808, 0xff9828]),
            ("Lava", &[0x140000, 0x780800, 0xf03800, 0xffc800]),
            ("Blue flame", &[0x02041a, 0x1030a0, 0x30a0f0, 0xe0f8ff]),
            ("Magic", &[0x10022a, 0x5a10a0, 0xd040e0, 0xffd8ff]),
            ("Poison", &[0x041402, 0x207010, 0x80e020, 0xf0ffb0]),
            ("Lightning", &[0x101038, 0x5058d0, 0xb0c8ff, 0xffffff]),
            ("Holy light", &[0x8a6a20, 0xf0d060, 0xfff8d0, 0xffffff]),
        ],
    ),
    (
        "Metal",
        &[
            ("Gold", &[0x4a2c04, 0xb87c10, 0xffe070, 0xa06808, 0xfff4b8, 0x7a4c04]),
            ("Old gold", &[0x2c2008, 0x806420, 0xc8a850, 0xf0dc98]),
            ("Silver", &[0x50555e, 0xd8dce4, 0x868c96, 0xf8faff, 0x9aa0aa]),
            ("Steel", &[0x14181e, 0x4a5662, 0x9aa8b4, 0x323c48, 0xc8d4de]),
            ("Copper", &[0x2a0c04, 0x9a3c18, 0xf09868, 0x7a2810, 0xffc8a0]),
            ("Bronze", &[0x221404, 0x6e4a18, 0xc09450, 0x50340c, 0xe0c080]),
            ("Iron", &[0x0c0c0e, 0x2e2e34, 0x6a6a72, 0x1a1a1e]),
            ("Oil slick", &[0x101018, 0x283a80, 0x20988a, 0xa8b838, 0xa83890, 0x181028]),
        ],
    ),
    (
        "Skin and hair",
        &[
            ("Porcelain", &[0xc88a80, 0xf4cbb8, 0xfff0e6]),
            ("Peach", &[0x9a5048, 0xe09878, 0xfcd8bc]),
            ("Tan", &[0x5a2c20, 0xb06c48, 0xe8b488]),
            ("Brown", &[0x321610, 0x7a4430, 0xbc8058]),
            ("Deep", &[0x140806, 0x3e1e16, 0x7c4a34]),
            ("Black hair", &[0x08060c, 0x1c1828, 0x4a4868]),
            ("Brown hair", &[0x180a06, 0x5a2e14, 0xb07438]),
            ("Blonde hair", &[0x6a4418, 0xc89c48, 0xf8e4a0]),
            ("Red hair", &[0x2a0604, 0x98240c, 0xf07030]),
            ("Silver hair", &[0x4a4a68, 0xa8a8c4, 0xf4f4ff]),
        ],
    ),
    (
        "Pastel",
        &[
            ("Cotton candy", &[0xffb8d8, 0xd8c8ff, 0xb8e0ff]),
            ("Peach cream", &[0xffc0a8, 0xffe0b8, 0xfff8d8]),
            ("Mint", &[0xa8e8d0, 0xd8f8e0, 0xfffff0]),
            ("Lavender", &[0x9890d8, 0xc8b8f0, 0xf4e8ff]),
            ("Lemonade", &[0xffd0c0, 0xfff0a8, 0xd0f0b8]),
            ("Opal", &[0xc0f0e8, 0xd0d0ff, 0xffd0e8, 0xfff0c8]),
            ("Rose", &[0xd87890, 0xf4b8c4, 0xfff0ee]),
            ("Baby blue", &[0x80b0e8, 0xb8d8f8, 0xf0f8ff]),
        ],
    ),
    (
        "Neon",
        &[
            ("Synth sunset", &[0x12043a, 0x78108a, 0xff2a78, 0xffb030]),
            ("Cyber", &[0x08001e, 0xff10c8, 0x10f0ff]),
            ("Laser lime", &[0x001408, 0x10d060, 0xe8ff20]),
            ("Hot pink", &[0x20001a, 0xe00878, 0xff80c0]),
            ("Electric blue", &[0x000428, 0x0038ff, 0x00e8ff]),
            ("Vapour", &[0x2ad8d0, 0x8890f0, 0xf078d0, 0xffd0a0]),
            ("Toxic", &[0x180028, 0x7800c0, 0x80ff00]),
        ],
    ),
    (
        "Retro",
        &[
            ("Handheld green", &[0x0f380f, 0x306230, 0x8bac0f, 0x9bbc0f]),
            ("Seventies", &[0x402018, 0xb83818, 0xe87820, 0xf0b830, 0xf0e0b0]),
            ("Diner", &[0x1a5a68, 0x68c0b8, 0xf8f0d8, 0xf08878, 0xc03848]),
            ("Sepia", &[0x1c0e04, 0x70482a, 0xc8a478, 0xf8ecd4]),
            ("Faded film", &[0x2a2c40, 0x746870, 0xc0a080, 0xf0e4c0]),
            ("Cyanotype", &[0x041430, 0x184890, 0x88b0d8, 0xf0f4f8]),
            ("Comic pop", &[0x101010, 0xe01828, 0xffd800, 0xfffff0]),
        ],
    ),
    (
        "Shading maps",
        &[
            ("Moonlight", &[0x04061a, 0x1c3060, 0x5878a8, 0xc8e0f0]),
            ("Warm and cool", &[0x1a1448, 0x60406a, 0xc87860, 0xffe0a8]),
            ("Teal and orange", &[0x042830, 0x207078, 0xd88848, 0xffe8c8]),
            ("Purple shadows", &[0x180828, 0x58286a, 0xd08078, 0xfff0d0]),
            ("Green shadows", &[0x08200c, 0x406048, 0xc8b078, 0xfff8e0]),
            ("Rose light", &[0x281030, 0x803858, 0xf08888, 0xffe8e0]),
            ("Noir", &[0x000000, 0x181820, 0x404450, 0xf0f0f0]),
            ("Washed", &[0x504868, 0x9890a0, 0xd8d0c8, 0xfffaf0]),
        ],
    ),
];

/// Whether a set has see-through in it.
pub fn see_through(ramps: &[Ramp]) -> bool {
    ramps.iter().any(|r| r.1.iter().any(|c| c & CLEAR != 0))
}

/// The stops of one ramp.
pub fn stops(cols: &[u32]) -> Vec<Stop> {
    let n = (cols.len() - 1).max(1) as f32;
    cols.iter()
        .enumerate()
        .map(|(i, &c)| {
            let [_, r, g, b] = c.to_be_bytes();
            Stop { at: i as f32 / n, col: [r, g, b, if c & CLEAR != 0 { 0 } else { 255 }] }
        })
        .collect()
}
