//! Palettes that come with Paint, and those in files of other programs.

/// Each by its name, with its colours as red, green and blue in one number.
const READY: [(&str, &[u32]); 4] = [
    (
        "PS1 16",
        &[
            0x000000, 0x1c1c1c, 0x3b3b3b, 0x5e5e5e, 0x8a8a8a, 0xc4c4c4, 0xffffff, 0x5a2d12, 0x8c4a1e, 0xc47a3a, 0xe8b86a, 0x2e4a1e,
            0x5a8a2e, 0x2a3a6a, 0x4a6ac4, 0xc42e2e,
        ],
    ),
    (
        "DB32",
        &[
            0x000000, 0x222034, 0x45283c, 0x663931, 0x8f563b, 0xdf7126, 0xd9a066, 0xeec39a, 0xfbf236, 0x99e550, 0x6abe30, 0x37946e,
            0x4b692f, 0x524b24, 0x323c39, 0x3f3f74, 0x306082, 0x5b6ee1, 0x639bff, 0x5fcde4, 0xcbdbfc, 0xffffff, 0x9badb7, 0x847e87,
            0x696a6a, 0x595652, 0x76428a, 0xac3232, 0xd95763, 0xd77bba, 0x8f974a, 0x8a6f30,
        ],
    ),
    (
        "Greyscale",
        &[
            0x000000, 0x111111, 0x222222, 0x333333, 0x444444, 0x555555, 0x666666, 0x777777, 0x888888, 0x999999, 0xaaaaaa, 0xbbbbbb,
            0xcccccc, 0xdddddd, 0xeeeeee, 0xffffff,
        ],
    ),
    (
        "Earthy dungeon",
        &[
            0x0d0b09, 0x241c15, 0x3b2d20, 0x5a4631, 0x7d6547, 0xa58c66, 0xc9b78c, 0x3a3d36, 0x5c6256, 0x80876f, 0x4b2a22, 0x7e3b2c,
            0xb25a3d, 0x2c3a2a, 0x46633a, 0xa8a090,
        ],
    ),
];

/// The palettes that come with Paint, by name.
pub fn ready() -> impl Iterator<Item = (&'static str, Vec<[u8; 3]>)> {
    let colour = |own: &u32| {
        let [_, r, g, b] = own.to_be_bytes();
        [r, g, b]
    };
    READY.into_iter().map(move |(name, list)| (name, list.iter().map(colour).collect()))
}

/// The colours in a palette file, in their order: a GIMP palette, a JASC or Paint.NET one, or a list with one colour on each line.
pub fn read(text: &str) -> Vec<[u8; 3]> {
    text.lines().filter_map(|line| colour_in(line.trim())).collect()
}

/// A colour on each line, without the "#". Most programs read that.
pub fn write(colours: &[[u8; 3]]) -> String {
    colours.iter().map(|[r, g, b]| format!("{r:02x}{g:02x}{b:02x}\n")).collect()
}

fn colour_in(line: &str) -> Option<[u8; 3]> {
    let words: Vec<&str> = line.split_whitespace().take(3).collect();
    if let [r, g, b] = words[..]
        && let (Ok(r), Ok(g), Ok(b)) = (r.parse(), g.parse(), b.parse())
    {
        return Some([r, g, b]);
    }
    // In a comment there can be words that look like a colour.
    if [";", "//", "# "].iter().any(|start| line.starts_with(start)) {
        return None;
    }
    let word = words.first()?.trim_start_matches('#');
    if !word.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    // Paint.NET writes the opacity first.
    let hex = match word.len() {
        6 => word,
        8 => &word[2..],
        _ => return None,
    };
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}
