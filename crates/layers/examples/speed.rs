//! Times one long stroke of a large soft brush, with the pixels in squares and with all of them in one block:
//! `cargo run --release -p kiln_layers --example speed`

use std::time::Instant;

use kiln_base::blend::{Blend, BlendSpace, mix};
use kiln_layers::{Area, Pixel, Pixels};

/// How many pixels the canvas has across and down.
const CANVAS: u32 = 4096;
/// How many times the brush touches the canvas.
const DABS: usize = 200;

/// How much of the brush is at a place, 0 to 1: full in the middle and soft at the edge.
fn cover([x, y]: [i32; 2], middle: [f32; 2], radius: f32) -> f32 {
    let far = (x as f32 + 0.5 - middle[0]).hypot(y as f32 + 0.5 - middle[1]);
    (1.0 - far / radius).clamp(0.0, 1.0)
}

/// Lays the brush over one row of pixels.
fn row(pixels: &mut [Pixel], [x, y]: [i32; 2], middle: [f32; 2], radius: f32) {
    let space = BlendSpace::Linear;
    for (pixel, x) in pixels.iter_mut().zip(x..) {
        let much = cover([x, y], middle, radius) * 0.2;
        if much > 0.0 {
            *pixel = space.encode_pixel(mix(space.decode_pixel(*pixel), [0.8, 0.1, 0.05, 1.0], much, Blend::Normal, [x, y]));
        }
    }
}

fn main() {
    let size = [CANVAS; 2];
    for brush in [40, 400, 1200] {
        let radius = brush as f32 / 2.0;
        let dabs: Vec<([f32; 2], Area)> = (0..DABS)
            .map(|k| {
                let along = k as f32 / DABS as f32;
                let middle = [700.0 + along * 2600.0, 2000.0 + (along * 12.0).sin() * 900.0];
                let first = middle.map(|v| (v - radius).floor() as i32);
                (middle, Area::new(first[0], first[1], brush + 1, brush + 1))
            })
            .collect();

        let mut block = vec![[0u8; 4]; (CANVAS * CANVAS) as usize];
        // What an undo step keeps. In one block, a copy of the part under the stroke.
        let start = Instant::now();
        let under = dabs.iter().fold(Area::default(), |all, (_, area)| all.join(area)).meet(&Area::whole(size));
        let kept: Vec<Pixel> = (under.y..under.y + under.h)
            .flat_map(|y| block[y as usize * CANVAS as usize + under.x as usize..][..under.w as usize].to_vec())
            .collect();
        for (middle, area) in &dabs {
            use rayon::prelude::*;
            let area = area.meet(&Area::whole(size));
            let rows = block[area.y as usize * CANVAS as usize..].par_chunks_mut(CANVAS as usize).take(area.h as usize);
            rows.zip(area.y..area.y + area.h).with_min_len(64).for_each(|(line, y)| {
                row(&mut line[area.x as usize..][..area.w as usize], [area.x, y], *middle, radius);
            });
        }
        let in_block = start.elapsed();

        let mut squares = Pixels::new(size);
        let start = Instant::now();
        let before = squares.clone();
        for (middle, area) in &dabs {
            squares.change(*area, |part, square| part.rows().for_each(|(at, place)| row(&mut square[place], at, *middle, radius)));
        }
        let in_squares = start.elapsed();

        // The same with a copy of the last picture kept for the graphics card after each touch: each square is then copied
        // once more.
        let mut shown = Pixels::new(size);
        let mut card = shown.clone();
        let start = Instant::now();
        for (middle, area) in &dabs {
            shown.change(*area, |part, square| part.rows().for_each(|(at, place)| row(&mut square[place], at, *middle, radius)));
            std::hint::black_box(shown.changed_since(&card).len());
            card = shown.clone();
        }
        let as_shown = start.elapsed();

        let is_same = squares.read(Area::whole(size)) == block && shown == squares;
        let ms = |time: std::time::Duration| time.as_secs_f64() * 1000.0;
        println!(
            "brush of {brush}: one block {:.0} ms, squares {:.0} ms, squares and shown each time {:.0} ms, same picture: {is_same}, undo {} and {} MB",
            ms(in_block),
            ms(in_squares),
            ms(as_shown),
            (kept.len() * 4) >> 20,
            squares.bytes_beside(Some(&before)) >> 20,
        );
    }
}
