//! The settings of a brush: [`TABLE`] lists them, [`Values`] holds those of one brush.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use kiln_nodes::fields::Choice;

mod inputs;
mod keys;
mod table;

pub use inputs::*;
pub use keys::{Key, key};
pub use table::{SECTIONS, SHAKE_MOST, TABLE};

/// What a setting can be.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Number {
        least: f32,
        most: f32,
        usual: f32,
        unit: &'static str,
    },
    Switch(bool),
    /// One of a list, and the place of the usual one.
    Choice(&'static [Choice], u8),
    /// What another setting follows: the usual inputs, and the smallest share.
    Follows(u32, f32),
    /// The picture at this place in `Brush::pictures`.
    Picture(u8),
}

/// One setting, as the interface shows it.
pub struct Setting {
    pub id: Key,
    pub section: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub help: &'static str,
}

/// The value of "tip_kind" for a round tip, which is worked out; the other one is a picture.
pub const ROUND_TIP: usize = 1;
/// The first texture mode that changes the colour and does not cut the stroke.
pub const TEX_TINT: usize = 15;
/// Values of "colour_from".
pub const FROM_GRADIENT: usize = 1;
pub const FROM_PATTERN: usize = 2;

/// The setting with this id. A map, because a stroke asks for settings on every stamp.
pub fn find(id: &str) -> Option<&'static Setting> {
    static PLACES: LazyLock<HashMap<&'static str, usize>> =
        LazyLock::new(|| TABLE.iter().enumerate().map(|(place, setting)| (setting.id.0, place)).collect());
    PLACES.get(id).map(|place| &TABLE[*place])
}

impl Kind {
    /// The number it is at the start: a switch is 0 or 1, a choice its place in the list.
    pub fn usual(&self) -> f32 {
        match *self {
            Kind::Number { usual, .. } => usual,
            Kind::Switch(on) => f32::from(u8::from(on)),
            Kind::Choice(_, place) => f32::from(place),
            Kind::Follows(..) | Kind::Picture(_) => 0.0,
        }
    }

    /// What it follows at the start.
    fn usual_follow(&self) -> Follow {
        match *self {
            Kind::Follows(inputs, min) => Follow { inputs, min, ..Follow::default() },
            _ => Follow::default(),
        }
    }
}

/// The settings of one brush. It holds only what was set; the others are as in [`TABLE`].
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Values {
    numbers: BTreeMap<Key, f32>,
    follows: BTreeMap<Key, Follow>,
}

impl Values {
    /// A number; of a switch 0 or 1, of a choice its place in the list.
    pub fn num(&self, id: Key) -> f32 {
        self.numbers.get(&id).copied().unwrap_or_else(|| find(id.0).map_or(0.0, |setting| setting.kind.usual()))
    }

    /// Whether a switch is on.
    pub fn on(&self, id: Key) -> bool {
        self.num(id) >= 0.5
    }

    /// The place in the list of a choice.
    pub fn pick(&self, id: Key) -> usize {
        self.num(id).max(0.0) as usize
    }

    /// What a setting follows.
    pub fn follow(&self, id: Key) -> Follow {
        self.follows.get(&id).copied().unwrap_or_else(|| find(id.0).map_or_else(Follow::default, |setting| setting.kind.usual_follow()))
    }

    /// Changes a number, a switch (0 or 1) or a choice (its place in the list).
    pub fn set(&mut self, id: Key, value: f32) {
        // What is as at the start is not held, so two brushes with the same settings are the same.
        if find(id.0).is_some_and(|setting| (value - setting.kind.usual()).abs() <= SAME) {
            self.numbers.remove(&id);
        } else {
            self.numbers.insert(id, value);
        }
    }

    /// Changes what a setting follows.
    pub fn set_follow(&mut self, id: Key, follow: Follow) {
        if find(id.0).is_some_and(|setting| follow == setting.kind.usual_follow()) {
            self.follows.remove(&id);
        } else {
            self.follows.insert(id, follow);
        }
    }

    /// Whether a setting is not as at the start.
    pub fn is_changed(&self, id: Key) -> bool {
        self.numbers.contains_key(&id) || self.follows.contains_key(&id)
    }

    /// Puts a setting back as at the start.
    pub fn reset(&mut self, id: Key) {
        self.numbers.remove(&id);
        self.follows.remove(&id);
    }

    /// Takes the settings of these sections from another brush, which is how settings stay when the user picks another one.
    pub fn take(&mut self, from: &Values, sections: &[&str]) {
        for setting in TABLE.iter().filter(|setting| sections.contains(&setting.section)) {
            self.reset(setting.id);
            self.numbers.extend(from.numbers.get_key_value(&setting.id).map(|(id, value)| (*id, *value)));
            self.follows.extend(from.follows.get_key_value(&setting.id).map(|(id, follow)| (*id, *follow)));
        }
    }
}

/// Two numbers closer than this are the same one.
const SAME: f32 = 1e-4;
