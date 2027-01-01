//! A short stroke that shows what a brush does, for lists of brushes.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use kiln_layers::{Area, Pixels};

use crate::blurred::carries_no_paint;
use crate::brush::Brush;
use crate::damp::Damp;
use crate::filter::Filters;
use crate::settings::key;
use crate::stroke::{FAST_HAND, Group, Paints, Pen, Setup, Stroke};

/// How many points the pen gives.
const STEPS: usize = 48;
/// The colours that a brush without paint of its own is drawn across.
const STRIPES: [[u8; 4]; 2] = [[236, 120, 70, 255], [70, 130, 210, 255]];

/// A stroke in the form of an S on a clear picture, in one colour, with the brush at its own size up to `widest`. It presses,
/// leans and hurries most in the middle, so a brush that follows those shows it.
pub fn sample(brush: &Brush, colour: [u8; 3], size: [u32; 2], widest: f32, filters: Option<&'static Filters>) -> Pixels {
    let mut brush = brush.clone();
    brush.values.set(key::SIZE, brush.num(key::SIZE).min(widest));
    brush.values.set(key::STEADY, 0.0);
    let mut picture = Pixels::new(size);
    if carries_no_paint(&brush) || Paints::of(&brush) == Paints::Filter {
        let [w, h] = size.map(|v| v as i32);
        for band in 0..4 {
            let (top, end) = (band * h / 4, (band + 1) * h / 4);
            let area = Area::new(0, top, w, end - top);
            picture.write(area, &vec![STRIPES[band as usize % 2]; (w * (end - top)) as usize]);
        }
    }
    let ([w, h], margin) = (size.map(|v| v as f32), widest / 2.0);
    let pen = |step: usize| {
        let t = step as f32 / STEPS as f32;
        let at = (margin + t * (w - 2.0 * margin), h / 2.0 + (t * TAU).sin() * (h / 2.0 - margin / 2.0).max(1.0));
        let most = (t * PI).sin().max(0.2);
        let time = f64::from(t);
        Pen { pressure: most, tilt: most, direction: FRAC_PI_4 * 3.0, speed: FAST_HAND * most, ..Pen::mouse(at, time) }
    };
    // Always the same chance, so that the same brush never looks another way.
    let mut stroke = Stroke::new(&brush, Setup { colour, second: colour, filters, ..Setup::default() }, &Group::seeded(0));
    (0..=STEPS).for_each(|step| stroke.follow(&mut picture, &pen(step), false));
    stroke.finish(&mut picture, &mut Damp::default(), 0.0);
    picture
}
