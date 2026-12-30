//! Wallpapers by chance: which one each place has got.
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};

/// The pictures that were drawn, until Kiln closes.
#[derive(Debug, Default)]
pub struct Drawn {
    places: HashMap<String, String>,
    last: Option<String>,
}

impl Drawn {
    /// The picture of a place: the one it has, or another one of `pool` than was drawn last. `roll` is any number.
    pub fn at(&mut self, place: &str, pool: &[String], roll: u64) -> Option<String> {
        if let Some(has) = self.places.get(place).filter(|has| pool.contains(has)) {
            return Some(has.clone());
        }
        let others: Vec<_> = pool.iter().filter(|id| Some(*id) != self.last.as_ref()).collect();
        let from = if others.is_empty() { pool.iter().collect() } else { others };
        let new = (*from.get(roll.checked_rem(from.len() as u64)? as usize)?).clone();
        self.places.insert(place.into(), new.clone());
        self.last = Some(new.clone());
        Some(new)
    }

    /// The place gets a new one next time.
    pub fn forget(&mut self, place: &str) {
        self.places.remove(place);
    }

    /// Every place gets a new one, and `place` another one than it has.
    pub fn again(&mut self, place: &str) {
        self.last = self.places.remove(place).or(self.last.take());
        self.places.clear();
    }
}

/// Any number. The standard library makes one for its tables, so no crate is needed.
pub fn roll() -> u64 {
    RandomState::new().build_hasher().finish()
}
