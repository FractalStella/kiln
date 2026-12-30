//! Sparks that rise from the bottom of Home.
use crate::{LATE, TICK, chance};
use egui::{Rect, Shape, Ui, pos2};
use kiln_look::colours::{ACCENT, DECORATION, faded};

/// The most at a time.
const MOST: usize = 18;
/// How likely a frame starts a new one.
const OFTEN: f32 = 0.08;

#[derive(Debug)]
struct Spark {
    /// Where it started, from the left (0) to the right (1).
    x: f32,
    born: f64,
    /// Points in a second.
    rise: f32,
    /// How long it glows, in seconds.
    life: f32,
    /// Where in its swing it starts.
    sway: f32,
}

#[derive(Debug, Default)]
pub struct Sparks(Vec<Spark>);

impl Sparks {
    /// Draws them in `rect`. After a late frame no new one starts.
    pub fn show(&mut self, ui: &Ui, rect: Rect) {
        let (now, late, is_in_front) = ui.input(|i| (i.time, i.unstable_dt > LATE, i.focused));
        let any = || (chance::roll() >> 40) as f32 / (1 << 24) as f32;
        self.0.retain(|spark| ((now - spark.born) as f32) < spark.life);
        if is_in_front && !late && self.0.len() < MOST && any() < OFTEN {
            let spark =
                Spark { x: any(), born: now, rise: 18.0 + any() * 30.0, life: 4.0 + any() * 5.0, sway: any() * std::f32::consts::TAU };
            self.0.push(spark);
        }
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        for spark in &self.0 {
            let age = (now - spark.born) as f32;
            let glow = 1.0 - age / spark.life;
            let x = rect.left() + spark.x * rect.width() + (age * 1.3 + spark.sway).sin() * 7.0;
            let at = pos2(x, rect.bottom() - age * spark.rise);
            painter.add(Shape::circle_filled(at, 3.5, faded(ACCENT, (34.0 * glow) as u8)));
            painter.add(Shape::circle_filled(at, 1.4, faded(DECORATION, (200.0 * glow) as u8)));
        }
        if is_in_front {
            ui.ctx().request_repaint_after(TICK);
        }
    }
}
