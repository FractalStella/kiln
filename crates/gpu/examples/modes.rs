//! Mixes two pictures with every blend mode, once on the graphics card and once on the processor, to look at them next to
//! each other: `cargo run -p kiln_gpu --example modes -- FOLDER` writes a picture of each pair. It also prints how far apart
//! the two are.

#[path = "../tests/common/mod.rs"]
mod common;

use std::error::Error;
use std::path::PathBuf;

use common::{PLAIN, card, draw, over};
use kiln_base::blend::{Blend, BlendSpace};
use kiln_gpu::{Look, Mixer, Picture};
use kiln_pictures::save::png_small;

/// How many pixels a picture has across and down.
const SIDE: u32 = 160;

/// A picture of colours, each made from its place (0 to 1), on the card and here.
fn picture(f: impl Fn(f32, f32) -> [f32; 4]) -> (Picture, Vec<[u8; 4]>) {
    let place = |n: u32| (n % SIDE, n / SIDE);
    let pixels: Vec<[u8; 4]> = (0..SIDE * SIDE)
        .map(|n| {
            let (x, y) = place(n);
            f(x as f32 / SIDE as f32, y as f32 / SIDE as f32).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect();
    let sent = Picture::colour(card(), [SIDE; 2]);
    sent.write(card(), [0, 0], [SIDE; 2], pixels.as_flattened());
    (sent, pixels)
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("give the folder to write the pictures to")?);
    let space = BlendSpace::Linear;
    let (under_sent, under) = picture(|x, y| [x, 0.35 + 0.4 * y, 1.0 - x, 1.0]);
    let (top_sent, top) = picture(|x, y| {
        let far = ((x - 0.5).powi(2) + (y - 0.5).powi(2)).sqrt();
        [1.0 - y * 0.6, 0.75 - 0.5 * x, 0.25 + 0.3 * y, (0.45 - far) * 8.0]
    });
    let mut mixer = Mixer::new(card());
    for (blend, key, _) in Blend::ALL {
        mixer.mix([SIDE; 2], space, &[draw(&under_sent, PLAIN), draw(&top_sent, Look { blend, ..PLAIN })], None);
        let by_card = mixer.shown().ok_or("nothing was mixed")?.read(card())?;
        let by_processor: Vec<u8> = (0..under.len())
            .flat_map(|n| {
                let at = [(n as u32 % SIDE) as i32, (n as u32 / SIDE) as i32];
                space.encode_pixel(over(space, under[n], top[n], 1.0, blend, at))
            })
            .collect();
        let apart = by_card.iter().zip(&by_processor).map(|(a, b)| a.abs_diff(*b));
        let (most, far) = (apart.clone().max().unwrap_or(0), apart.filter(|v| *v > 2).count());
        println!("{key}: at most {most} of 255 apart, {far} values more than 2 apart");
        for (name, pixels) in [("card", &by_card), ("processor", &by_processor)] {
            let png = png_small(SIDE, SIDE, pixels)?;
            std::fs::write(folder.join(format!("{key}-{name}.png")), png)?;
        }
    }
    Ok(())
}
