//! A painting as files: the flat colour, and beside it the layers as Paint saves them and a picture for each map of
//! a layer.
use super::{Map, Painting};
use crate::gfx::picture::{
    buf::PixBuf,
    layers::{Stack, png_of},
};
use crate::imgfmt::decode_rgba;

const FLAT: &str = "flat.png";
const LAYERS: &str = "layers.json";
fn layer_file(n: usize) -> String {
    format!("layer_{n}.png")
}
/// By the layer's place: its number can change when a file is read.
fn map_file(map: Map, layer: usize) -> String {
    format!("{}_{layer}.png", map.name().to_lowercase())
}

impl Painting {
    /// Its files, by name. `png` makes the picture of a layer; whoever keeps those need not make one again that has not
    /// changed.
    pub fn save(&self, png: &mut dyn FnMut(&PixBuf) -> Result<Vec<u8>, String>) -> Result<Vec<(String, Vec<u8>)>, String> {
        let (w, h) = self.size();
        let mut out = vec![(FLAT.to_string(), png_of(&PixBuf::new(w, h, self.stack.flat(&self.live)))?)];
        if let Some((meta, pictures)) = self.stack.save_with(&self.live, png)? {
            out.push((LAYERS.into(), serde_json::to_vec(&meta).map_err(|e| e.to_string())?));
            out.extend(pictures.into_iter().enumerate().map(|(n, file)| (layer_file(n), file)));
        }
        for (k, layer) in self.stack.list.iter().enumerate() {
            for map in Map::ALL {
                if let Some(buf) = self.maps.get(&(map, layer.uid)) {
                    out.push((map_file(map, k), png(buf)?));
                }
            }
        }
        Ok(out)
    }
    /// None when there is no flat picture to read. Layers that no longer make that picture are left out.
    pub fn load<'a>(file: impl Fn(&str) -> Option<&'a [u8]>) -> Option<Painting> {
        let (w, h, flat) = decode_rgba(file(FLAT)?).filter(|(w, h, _)| *w > 0 && *h > 0)?;
        let (w, h) = (w as i32, h as i32);
        let layers = file(LAYERS).and_then(|meta| {
            let pictures: Vec<Vec<u8>> = (0..).map_while(|n| Some(file(&layer_file(n))?.to_vec())).collect();
            Stack::load(&serde_json::from_slice(meta).ok()?, &pictures, &flat, w, h)
        });
        let (stack, live) = layers.unwrap_or_else(|| (Stack::default(), PixBuf::new(w, h, flat)));
        let mut out = Painting::new(stack, live);
        for k in 0..out.stack.list.len() {
            for map in Map::ALL {
                let read = file(&map_file(map, k)).and_then(decode_rgba);
                if let Some((mw, mh, px)) = read.filter(|(mw, mh, _)| (*mw as i32, *mh as i32) == (w, h)) {
                    out.put_picture(map, out.stack.list[k].uid, PixBuf::new(mw as i32, mh as i32, px));
                }
            }
        }
        out.stack.track(true);
        Some(out)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/maps/saving_tests.rs"]
mod tests;
