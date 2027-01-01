//! Times a long stroke on a large canvas, frame by frame: `cargo run --release -p kiln_brushes --example speed`

use std::time::{Duration, Instant};

use kiln_brushes::settings::{Key, ROUND_TIP, key};
use kiln_brushes::{Brush, Damp, Group, Pen, Setup, Stroke, packs};
use kiln_layers::{Area, Pixels};

/// How many pixels the canvas has across and down.
const CANVAS: u32 = 4096;
/// How long the stroke is: two seconds at 60 frames, with four points of the pen in each.
const FRAMES: usize = 120;
const POINTS: usize = 4;

/// A round brush with these settings.
fn round(size: f32, changes: &[(Key, f32)]) -> Brush {
    let mut brush = Brush::default();
    let plain = [(key::TIP_KIND, ROUND_TIP as f32), (key::SIZE, size), (key::HARDNESS, 30.0)];
    plain.iter().chain(changes).for_each(|(id, value)| brush.values.set(*id, *value));
    brush
}

fn main() {
    let usual = packs::find(packs::USUAL).expect("Kiln has its usual brush");
    let brushes = [
        ("usual brush", usual.clone()),
        ("soft, 40 pixels", round(40.0, &[])),
        ("soft, 400 pixels", round(400.0, &[])),
        ("soft, 1,200 pixels", round(1200.0, &[])),
        ("mixes like paint, 400 pixels", round(400.0, &[(key::MIXING, 1.0), (key::OPACITY, 60.0)])),
        ("wet, 200 pixels", round(200.0, &[(key::WET_ON, 1.0), (key::WET_LOAD, 50.0)])),
        ("smudge, 200 pixels", round(200.0, &[(key::SMEAR, 90.0)])),
        ("bristles, 200 pixels", round(200.0, &[(key::BRISTLES_ON, 1.0)])),
    ];
    for (name, brush) in brushes {
        let mut pixels = Pixels::new([CANVAS; 2]);
        // Something to mix with in the left half.
        let half = Area::new(0, 0, CANVAS as i32 / 2, CANVAS as i32);
        pixels.write(half, &vec![[40, 90, 200, 255]; (half.w * half.h) as usize]);
        // As when Kiln keeps the picture of before for undo.
        let before = pixels.clone();
        let setup = Setup { colour: [230, 180, 30], ..Setup::default() };
        let mut stroke = Stroke::new(&brush, setup, &Group::seeded(1));
        let mut times: Vec<Duration> = (0..FRAMES)
            .map(|frame| {
                let start = Instant::now();
                for point in 0..POINTS {
                    let step = frame * POINTS + point;
                    let along = step as f32 / (FRAMES * POINTS) as f32;
                    let at = (700.0 + along * 2600.0, 2000.0 + (along * 12.0).sin() * 900.0);
                    stroke.follow(&mut pixels, &Pen::mouse(at, step as f64 / 240.0), true);
                }
                stroke.show(&mut pixels);
                start.elapsed()
            })
            .collect();
        let start = Instant::now();
        stroke.finish(&mut pixels, &mut Damp::default(), 2.0);
        let end = start.elapsed();
        times.sort();
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let usual = ms(times.iter().sum::<Duration>()) / FRAMES as f64;
        println!(
            "{name}: {usual:.1} ms a frame, {:.1} at most, {:.1} when the pen lifts, {} MB to undo",
            ms(times[FRAMES - 1]),
            ms(end),
            pixels.bytes_beside(Some(&before)) >> 20
        );
    }
}
