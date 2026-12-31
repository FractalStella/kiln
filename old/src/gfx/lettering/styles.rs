//! Looks for whole blocks of words, set with one click: Kiln's own, and what the user keeps.
use super::{Block, Depth, Effects, Fill, Glow, Ink, Look, Ring, Shadow};
use crate::ui::gradient::Stop;
use serde::{Deserialize, Serialize};

/// Everything about a block's letters but the words and their size.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub name: String,
    pub look: Look,
    pub effects: Effects,
    /// Whether the font comes with it. Kiln's own keep the font the words have.
    pub font: bool,
}

const BLACK: Ink = [0, 0, 0, 255];
const WHITE: Ink = [255; 4];

fn ring(ink: Ink, width: f32) -> Ring {
    Ring { ink, width }
}

fn shadow(ink: Ink, x: f32, y: f32, blur: f32) -> Option<Shadow> {
    Some(Shadow { ink, at: [x, y], blur })
}

fn down(stops: &[(f32, [u8; 3])]) -> Fill {
    let stops = stops.iter().map(|(at, [r, g, b])| Stop { at: *at, col: [*r, *g, *b, 255] }).collect();
    Fill::Gradient { stops, angle: 90.0 }
}

/// A letter's ink with extra weight and room between letters.
fn look(ink: Ink, bold: bool, thick: f32, track: f32) -> Look {
    Look { ink, bold, thick, track, ..Look::default() }
}

/// Kiln's own styles.
pub fn ready() -> Vec<Style> {
    let none = Effects::default;
    let caps = |l: Look| Look { caps: true, ..l };
    let all: [(&str, Look, Effects); 16] = [
        ("Plain", look(BLACK, false, 0.0, 0.0), none()),
        ("Dialogue", caps(look(BLACK, true, 0.0, 10.0)), none()),
        ("Whisper", Look { italic: true, ..look([90, 90, 98, 255], false, 0.0, 60.0) }, none()),
        ("Outline", look(WHITE, true, 0.0, 20.0), Effects { rings: vec![ring(BLACK, 6.0)], ..none() }),
        (
            "Sticker",
            look([255, 92, 122, 255], true, 2.0, 40.0),
            Effects { rings: vec![ring(WHITE, 7.0)], shadow: shadow([0, 0, 0, 110], 2.0, 5.0, 8.0), ..none() },
        ),
        (
            "Comic",
            caps(Look { italic: true, ..look([255, 214, 10, 255], true, 3.0, 30.0) }),
            Effects { rings: vec![ring(BLACK, 5.0), ring(WHITE, 3.0), ring(BLACK, 2.0)], shadow: shadow(BLACK, 8.0, 9.0, 0.0), ..none() },
        ),
        (
            "Pop art",
            caps(look([255, 77, 64, 255], true, 3.0, 30.0)),
            Effects {
                fill: Fill::Dots { ink: [255, 214, 10, 255], cell: 7.0 },
                rings: vec![ring(BLACK, 5.0)],
                depth: Some(Depth { ink: BLACK, angle: 45.0, length: 12.0 }),
                ..none()
            },
        ),
        ("Impact", caps(look(BLACK, true, 6.0, -10.0)), Effects { rings: vec![ring(WHITE, 6.0), ring(BLACK, 1.5)], shake: 25.0, ..none() }),
        (
            "Shout",
            caps(look([226, 24, 24, 255], true, 5.0, 0.0)),
            Effects { rings: vec![ring(WHITE, 5.0), ring([226, 24, 24, 255], 2.0)], shake: 55.0, rough: 18.0, ..none() },
        ),
        ("Hollow", look(BLACK, true, 0.0, 40.0), Effects { fill: Fill::Hollow, rings: vec![ring(BLACK, 3.0)], ..none() }),
        (
            "Neon",
            look([255, 240, 252, 255], false, 0.0, 60.0),
            Effects { rings: vec![ring([255, 60, 200, 255], 2.5)], glow: Some(Glow { ink: [255, 40, 190, 230], size: 30.0 }), ..none() },
        ),
        (
            "Gold",
            look(BLACK, true, 1.0, 20.0),
            Effects {
                fill: down(&[(0.0, [255, 246, 190]), (0.45, [240, 178, 40]), (0.52, [150, 88, 8]), (1.0, [255, 222, 120])]),
                rings: vec![ring([92, 48, 4, 255], 3.0)],
                shade: shadow([255, 255, 255, 150], 1.5, 2.0, 1.0),
                shadow: shadow([0, 0, 0, 140], 3.0, 5.0, 6.0),
                ..none()
            },
        ),
        (
            "Chrome",
            look(BLACK, true, 1.0, 30.0),
            Effects {
                fill: down(&[
                    (0.0, [226, 240, 255]),
                    (0.48, [96, 142, 196]),
                    (0.5, [24, 40, 66]),
                    (0.75, [150, 176, 206]),
                    (1.0, [255, 255, 255]),
                ]),
                rings: vec![ring([12, 22, 40, 255], 3.5), ring([214, 226, 240, 255], 1.5)],
                ..none()
            },
        ),
        (
            "Game title",
            caps(look(BLACK, true, 3.0, 20.0)),
            Effects {
                fill: down(&[(0.0, [255, 250, 160]), (0.5, [255, 168, 32]), (1.0, [232, 72, 24])]),
                rings: vec![ring([72, 20, 60, 255], 5.0), ring(WHITE, 3.0)],
                depth: Some(Depth { ink: [72, 20, 60, 255], angle: 90.0, length: 14.0 }),
                shadow: shadow([0, 0, 0, 120], 0.0, 8.0, 12.0),
                ..none()
            },
        ),
        (
            "Ice",
            look(BLACK, true, 1.0, 20.0),
            Effects {
                fill: down(&[(0.0, [255, 255, 255]), (0.5, [160, 224, 255]), (1.0, [48, 132, 220])]),
                rings: vec![ring([16, 60, 130, 255], 4.0)],
                shade: shadow([255, 255, 255, 200], 0.0, 3.0, 2.0),
                rough: 8.0,
                ..none()
            },
        ),
        (
            "Horror",
            look([150, 6, 10, 255], true, 1.0, 10.0),
            Effects {
                rings: vec![ring(BLACK, 2.5)],
                glow: Some(Glow { ink: [90, 0, 0, 200], size: 22.0 }),
                shake: 30.0,
                rough: 60.0,
                ..none()
            },
        ),
    ];
    all.into_iter().map(|(name, look, effects)| Style { name: name.into(), look, effects, font: false }).collect()
}

impl Style {
    /// What `b` looks like now, to keep under `name`.
    pub fn of(b: &Block, name: &str) -> Style {
        Style { name: name.into(), look: b.look().clone(), effects: b.effects.clone(), font: true }
    }
    /// Gives `b` this look. Its words keep their sizes, and their font unless the style brings one.
    pub fn put(&self, b: &mut Block) {
        b.effects = self.effects.clone();
        b.restyle(0..0, |s| {
            let font = if self.font { self.look.font.clone() } else { std::mem::take(&mut s.look.font) };
            s.look = Look { font, size: s.look.size, ..self.look.clone() };
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/styles/tests.rs"]
mod tests;
