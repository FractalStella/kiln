//! Writes a picture of a stroke of every brush into a folder: `cargo run --release -p kiln_brushes --example samples -- FOLDER`

use std::error::Error;
use std::path::PathBuf;

use kiln_brushes::{packs, sample};

/// Each picture, in pixels, and the widest brush on it.
const SIZE: [u32; 2] = [320, 88];
const WIDEST: f32 = 40.0;
const COLOUR: [u8; 3] = [40, 60, 110];

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("say which folder to write to")?);
    std::fs::create_dir_all(&folder)?;
    for brush in packs::all() {
        let seen = sample(brush, COLOUR, SIZE, WIDEST, None);
        let bytes = seen.read(seen.area()).concat();
        std::fs::write(folder.join(format!("{}.png", brush.id)), kiln_pictures::save::png_small(SIZE[0], SIZE[1], &bytes)?)?;
    }
    println!("{} brushes", packs::all().len());
    Ok(())
}
