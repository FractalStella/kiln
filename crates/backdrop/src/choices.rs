//! What the user chose for the backdrop. It is in `settings/backdrop.json`.
use crate::pattern::Pattern;
use crate::pictures::is_adult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The wallpaper of one place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Pick {
    /// The same as everywhere.
    #[default]
    Same,
    Nothing,
    /// This picture, by its id.
    Picture(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    /// Whether wallpapers show at all.
    pub on: bool,
    /// The id of the picture that shows everywhere. None: no picture.
    pub picture: Option<String>,
    /// How clear pictures are, from 0 to 1.
    pub strength: f32,
    /// Each module gets one of `pool` by chance instead of `picture`.
    pub random: bool,
    pub pool: Vec<String>,
    /// What is chosen for one place: the id of a module, or [`crate::HOME`].
    pub places: BTreeMap<String, Pick>,
    /// Whether the adult pictures are offered and shown.
    pub adult: bool,
    /// Whether Home has a pattern.
    pub has_pattern: bool,
    pub pattern: Pattern,
    /// How clear the pattern is; 1 is as it was drawn.
    pub pattern_strength: f32,
    /// Whether sparks rise on Home.
    pub sparks: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Choices {
            on: true,
            picture: None,
            strength: 0.3,
            random: false,
            pool: vec![],
            places: BTreeMap::new(),
            adult: false,
            has_pattern: true,
            pattern: Pattern::default(),
            pattern_strength: 1.0,
            sparks: true,
        }
    }
}

impl Choices {
    /// Whether a picture may show. Turned off, the adult ones are as if they were not chosen.
    pub fn allows(&self, id: &str) -> bool {
        self.adult || !is_adult(id)
    }

    /// What was chosen for a place. `is_plain`: it has no wallpaper until the user chooses one there.
    pub fn at(&self, place: &str, is_plain: bool) -> Pick {
        match self.places.get(place) {
            Some(Pick::Picture(id)) if !self.allows(id) => Pick::Same,
            Some(pick) => pick.clone(),
            None if is_plain => Pick::Nothing,
            None => Pick::Same,
        }
    }

    /// The picture that shows everywhere, when it may.
    pub fn everywhere(&self) -> Option<&str> {
        self.picture.as_deref().filter(|id| self.allows(id))
    }

    /// Takes a picture that is gone out of every choice.
    pub fn forget(&mut self, id: &str) {
        self.pool.retain(|one| one != id);
        self.places.retain(|_, pick| *pick != Pick::Picture(id.to_owned()));
        self.picture.take_if(|picture| picture == id);
    }
}
