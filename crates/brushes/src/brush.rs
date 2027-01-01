//! A brush: its settings and its pictures.

use kiln_base::text::file_name;
use kiln_documents::entries::Entries;
use kiln_nodes::id::Id;
use serde_json::{Map, Value};

use crate::round::{round_fall, spike_reach};
use crate::settings::{Follow, Key, ROUND_TIP, TABLE, Values, key};
use crate::tips::{Mask, built_in};

/// The places in `Brush::pictures`.
pub const TIP: usize = 0;
pub const GRAIN: usize = 1;
pub const SECOND_TIP: usize = 2;

/// The pictures of a new brush.
pub(crate) const USUAL: [&str; 3] = ["Round", "Paper", "Splatter"];

/// A brush.
#[derive(Clone, PartialEq, Debug)]
pub struct Brush {
    /// Its own name, which no other brush has. That of a brush of Kiln's never changes.
    pub id: String,
    /// What the user reads.
    pub name: String,
    pub author: String,
    /// The kind of brush it is listed under.
    pub group: String,
    /// One line on what it is for.
    pub note: String,
    /// The pack it comes with (`packs::PACKS`). Empty for the user's own.
    pub pack: String,
    pub values: Values,
    /// Its tip, its texture and its second tip.
    pub pictures: [Picture; 3],
    pub unknown: Unknown,
}

/// What a newer Kiln wrote in the file of a brush and this one does not know. It is saved again.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Unknown {
    /// Fields of `brush.json`, in their places.
    pub fields: Map<String, Value>,
    pub entries: Entries,
}

/// A picture of a brush: one of Kiln's, or the user's.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Picture {
    /// The name of one of Kiln's (`tips::built_in`).
    pub built_in: String,
    /// The user's, as a PNG. Empty for one of Kiln's.
    pub png: Vec<u8>,
    /// The pictures after the first when the tip has several, each a PNG.
    pub later: Vec<Vec<u8>>,
}

impl Picture {
    /// One of Kiln's.
    pub fn of(name: &str) -> Picture {
        Picture { built_in: name.into(), ..Picture::default() }
    }

    /// Every picture of a tip that has several. Empty for a still one.
    pub fn frames(&self) -> Vec<Mask> {
        if self.later.is_empty() {
            return vec![];
        }
        std::iter::once(&self.png).chain(&self.later).filter_map(|png| Mask::from_png(png)).collect()
    }
}

impl Default for Brush {
    fn default() -> Self {
        Brush {
            id: Id::random().to_string(),
            name: "New brush".into(),
            author: String::new(),
            group: String::new(),
            note: String::new(),
            pack: String::new(),
            values: Values::default(),
            pictures: USUAL.map(Picture::of),
            unknown: Unknown::default(),
        }
    }
}

impl Brush {
    /// A number of it (see [`Values::num`]).
    pub fn num(&self, id: Key) -> f32 {
        self.values.num(id)
    }

    /// Whether a switch is on.
    pub fn on(&self, id: Key) -> bool {
        self.values.on(id)
    }

    /// The place in the list of a choice.
    pub fn pick(&self, id: Key) -> usize {
        self.values.pick(id)
    }

    /// What a setting follows.
    pub fn follow(&self, id: Key) -> Follow {
        self.values.follow(id)
    }

    /// Whether it mixes its colour like paint.
    pub fn mixes_like_paint(&self) -> bool {
        self.pick(key::MIXING) == 1
    }

    /// Takes the settings in these sections of the table, and the picture each shows, from another brush. So they stay as they
    /// are when the user picks another brush.
    pub fn take(&mut self, from: &Brush, sections: &[&str]) {
        self.values.take(&from.values, sections);
        for setting in TABLE.iter().filter(|setting| sections.contains(&setting.section)) {
            if let crate::settings::Kind::Picture(place) = setting.kind {
                self.pictures[usize::from(place)] = from.pictures[usize::from(place)].clone();
            }
        }
    }

    /// One of its pictures. A picture of the user's that cannot be read shows as the one of Kiln's.
    pub fn mask(&self, place: usize) -> Mask {
        let Picture { built_in, png, .. } = &self.pictures[place];
        let draw = if place == GRAIN { built_in::grain } else { built_in::tip };
        Mask::from_png(png).unwrap_or_else(|| draw(built_in))
    }

    /// The edge of the tip as points of a square from -1 to 1, before the brush's roundness and angle. Found by walking out from
    /// the middle along rays to the farthest painted point.
    pub fn tip_outline(&self) -> Vec<(f32, f32)> {
        const RAYS: usize = 48;
        const STEPS: usize = 64;
        let tip = self.tip_picture();
        (0..RAYS)
            .map(|ray| {
                let (sin, cos) = (ray as f32 / RAYS as f32 * std::f32::consts::TAU).sin_cos();
                let is_painted = |far: f32| {
                    let (x, y) = (cos * far, sin * far);
                    x.abs() <= 1.0 && y.abs() <= 1.0 && tip.sample(x * 0.5 + 0.5, y * 0.5 + 0.5, false) > 0.5
                };
                // To the corners of the square, which are further than 1.
                let reach = (0..=STEPS * 3 / 2).map(|step| step as f32 / STEPS as f32).filter(|far| is_painted(*far)).fold(0.0, f32::max);
                (cos * reach, sin * reach)
            })
            .collect()
    }

    /// The tip as a picture, also when it is a round one.
    pub fn tip_picture(&self) -> Mask {
        const SIDE: usize = 128;
        const MIDDLE: f32 = SIDE as f32 / 2.0;
        if self.pick(key::TIP_KIND) != ROUND_TIP {
            return self.mask(TIP);
        }
        let hard = self.num(key::HARDNESS) / 100.0;
        let (spikes, is_bell) = (self.num(key::TIP_SPIKES).round(), self.on(key::TIP_BELL));
        let cover = |place: usize| {
            let (x, y) = ((place % SIDE) as f32 + 0.5 - MIDDLE, (place / SIDE) as f32 + 0.5 - MIDDLE);
            let far = (x * x + y * y).sqrt() / MIDDLE / spike_reach(x, y, spikes);
            let cover = if is_bell && hard < 0.99 {
                round_fall(far, hard, true)
            } else if hard >= 0.99 {
                ((1.0 - far) * MIDDLE + 0.5).clamp(0.0, 1.0)
            } else {
                ((1.0 - far) / (1.0 - hard)).clamp(0.0, 1.0).powf(1.4)
            };
            (cover * 255.0) as u8
        };
        Mask { w: SIDE, h: SIDE, a: (0..SIDE * SIDE).map(cover).collect() }
    }

    /// Its name as the name of a file, without an ending.
    pub fn file_stem(&self) -> String {
        file_name(&self.name, "brush")
    }
}
