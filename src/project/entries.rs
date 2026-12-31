//! Helpers for a tab's save entries (`Tab::save_entries` / `load_entries`): one
//! JSON document plus binary files such as PNG pictures. Tabs move to these at their
//! rework instead of each writing the same encoding and error handling.

use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;

/// Builds a tab's save entries.
#[derive(Default)]
pub struct Entries(Vec<(String, Vec<u8>)>);

impl Entries {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `value` as JSON under `name`, e.g. "doc.json".
    pub fn json(&mut self, name: &str, value: &impl Serialize) -> &mut Self {
        match serde_json::to_vec(value) {
            Ok(b) => self.0.push((name.to_string(), b)),
            // A document that cannot be written as JSON is a bug in the tab; saving
            // the rest is better than losing everything.
            Err(e) => failed(name, &e.to_string()),
        }
        self
    }

    /// Adds an RGBA picture as PNG under `name`, e.g. "layer/3.png".
    pub fn png(&mut self, name: &str, w: u32, h: u32, rgba: &[u8]) -> &mut Self {
        match crate::imgfmt::png(w, h, rgba, image::ExtendedColorType::Rgba8) {
            Ok(b) => self.0.push((name.to_string(), b)),
            Err(e) => failed(name, &e.to_string()),
        }
        self
    }

    /// Adds bytes as they are, e.g. a WAV file.
    pub fn bytes(&mut self, name: &str, bytes: Vec<u8>) -> &mut Self {
        self.0.push((name.to_string(), bytes));
        self
    }

    pub fn into_vec(self) -> Vec<(String, Vec<u8>)> {
        self.0
    }
}

pub(crate) fn failed(name: &str, why: &str) {
    crate::modules::notify(
        crate::modules::Level::Error,
        format!(
            "Part of this document could not be saved ({why}); the rest was saved. Save again, or use Save as to keep a copy elsewhere. Part: {name}"
        ),
    );
}

/// Reads a tab's save entries back. A missing entry is `None`; an entry that is
/// there but cannot be read is also `None` and is reported as damage, which the
/// shell shows after opening.
pub struct Loaded<'a>(pub &'a HashMap<String, Vec<u8>>);

impl Loaded<'_> {
    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn json<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let b = self.0.get(name)?;
        let v = crate::project::parse(b);
        if v.is_none() {
            crate::project::note_damage(name);
        }
        v
    }

    /// A PNG (or other picture) entry as (width, height, RGBA pixels).
    pub fn picture(&self, name: &str) -> Option<(u32, u32, Vec<u8>)> {
        let b = self.0.get(name)?;
        let v = crate::imgfmt::decode_rgba(b);
        if v.is_none() {
            crate::project::note_damage(name);
        }
        v
    }

    pub fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.0.get(name).map(|b| b.as_slice())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/project/entries/tests.rs"]
mod tests;
