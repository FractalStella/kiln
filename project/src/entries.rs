//! What a document is made of: named pieces of data, such as `doc.json` and `layer/3.png`.

use std::collections::BTreeMap;

use kiln_pictures::{open::decode_rgba, save::png};
use serde::{Serialize, de::DeserializeOwned};

/// The entries of a document. A module fills them to save, and reads them after opening.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entries(pub BTreeMap<String, Vec<u8>>);

impl Entries {
    /// Adds data as JSON.
    pub fn add_json(&mut self, name: &str, value: &impl Serialize) -> serde_json::Result<()> {
        self.add(name, serde_json::to_vec(value)?);
        Ok(())
    }

    /// Adds a picture: its width, height, and red, green, blue and opacity of each pixel.
    pub fn add_picture(&mut self, name: &str, w: u32, h: u32, rgba: &[u8]) -> image::ImageResult<()> {
        self.add(name, png(w, h, rgba, image::ExtendedColorType::Rgba8)?);
        Ok(())
    }

    /// Adds bytes as they are, such as a sound.
    pub fn add(&mut self, name: &str, bytes: Vec<u8>) {
        self.0.insert(name.into(), bytes);
    }

    /// Reads data that is JSON. None when there is no such entry, an error when it is damaged.
    pub fn json<T: DeserializeOwned>(&self, name: &str) -> serde_json::Result<Option<T>> {
        self.bytes(name).map(serde_json::from_slice).transpose()
    }

    /// Reads a picture: its width, height and pixels. None when it is not there or cannot be read.
    pub fn picture(&self, name: &str) -> Option<(u32, u32, Vec<u8>)> {
        decode_rgba(self.bytes(name)?)
    }

    /// The bytes of an entry, if it is there.
    pub fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.0.get(name).map(Vec::as_slice)
    }
}
