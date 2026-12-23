//! The frames of a drawn animation as files: one picture with the frames side by side, the JSON saying where each is
//! and how long it shows, the engine's SpriteFrames resource over that picture, and a GIF. Paint and Pixel share it.
use super::texgen::animenc;

/// How long a new frame shows, in milliseconds.
pub const MS: u32 = 100;
/// How short and how long a frame may show, in milliseconds.
pub const MS_RANGE: std::ops::RangeInclusive<u32> = 10..=5000;

/// Frames of one size, in the order they play. `ms` has one entry per frame.
pub struct Frames {
    pub w: u32,
    pub h: u32,
    pub pictures: Vec<Vec<u8>>,
    pub ms: Vec<u32>,
}

/// `px` made `s` times bigger, every pixel a hard square.
pub fn upscale(px: &[u8], w: u32, h: u32, s: u32) -> Vec<u8> {
    let mut o = Vec::with_capacity((w * h * s * s * 4) as usize);
    for y in 0..h * s {
        for x in 0..w * s {
            let i = (((y / s) * w + x / s) * 4) as usize;
            o.extend_from_slice(&px[i..i + 4]);
        }
    }
    o
}

impl Frames {
    /// The width of `strip`.
    pub fn strip_w(&self) -> u32 {
        self.w * self.ms.len() as u32
    }
    /// Every frame in one row, `strip_w` by `h`.
    pub fn strip(&self) -> Vec<u8> {
        let (row, wide) = (self.w as usize * 4, self.strip_w() as usize * 4);
        let mut out = vec![0u8; wide * self.h as usize];
        for (f, px) in self.pictures.iter().enumerate() {
            for (y, line) in px.chunks_exact(row).enumerate() {
                let at = y * wide + f * row;
                out[at..at + row].copy_from_slice(line);
            }
        }
        out
    }
    /// Where each frame is in the strip saved `times` bigger, and how long it shows.
    pub fn json(&self, times: u32) -> String {
        let (w, h) = (self.w * times, self.h * times);
        let frames: Vec<serde_json::Value> =
            self.ms.iter().enumerate().map(|(f, ms)| serde_json::json!({ "x": f as u32 * w, "y": 0, "w": w, "h": h, "ms": ms })).collect();
        serde_json::to_string_pretty(&serde_json::json!({ "frames": frames })).unwrap_or_default()
    }
    /// The engine's SpriteFrames resource over the strip saved beside it as `sheet`.
    fn sprite_frames(&self, sheet: &str) -> String {
        let first = self.ms.first().copied().unwrap_or(MS).max(1) as f32;
        let mut tres = format!(
            "[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{{{{RES}}}}{sheet}\" id=\"1\"]\n",
            self.ms.len() + 2
        );
        for i in 0..self.ms.len() {
            tres += &format!(
                "\n[sub_resource type=\"AtlasTexture\" id=\"f{i}\"]\natlas = ExtResource(\"1\")\nregion = Rect2({}, 0, {}, {})\n",
                i as u32 * self.w,
                self.w,
                self.h
            );
        }
        // A frame's duration counts in frames of the animation's speed, which is the first frame's.
        let list: Vec<String> = self
            .ms
            .iter()
            .enumerate()
            .map(|(i, ms)| format!("{{\n\"duration\": {:?},\n\"texture\": SubResource(\"f{i}\")\n}}", *ms as f32 / first))
            .collect();
        tres + &format!(
            "\n[resource]\nanimations = [{{\n\"frames\": [{}],\n\"loop\": true,\n\"name\": &\"default\",\n\"speed\": {:.3}\n}}]\n",
            list.join(", "),
            1000.0 / first
        )
    }
    /// The files the Library gives out: every frame as a PNG and, with more than one, the strip and its SpriteFrames.
    pub fn files(&self, stem: &str) -> Vec<(String, Vec<u8>)> {
        let png = |w: u32, px: &[u8]| crate::imgfmt::png(w, self.h, px, image::ExtendedColorType::Rgba8).ok();
        let mut out: Vec<(String, Vec<u8>)> =
            self.pictures.iter().enumerate().filter_map(|(i, px)| Some((format!("{stem}_{i}.png"), png(self.w, px)?))).collect();
        if self.ms.len() > 1 {
            let sheet = format!("{stem}_sheet.png");
            out.push((format!("{stem}.tres"), self.sprite_frames(&sheet).into_bytes()));
            out.extend(png(self.strip_w(), &self.strip()).map(|b| (sheet, b)));
        }
        out
    }
    /// The animation as a looping GIF, `times` bigger.
    pub fn gif(&self, times: u32) -> anyhow::Result<Vec<u8>> {
        let clip = animenc::Clip {
            w: self.w * times,
            h: self.h * times,
            frames: self.pictures.iter().map(|px| upscale(px, self.w, self.h, times)).collect(),
            delays_ms: self.ms.iter().map(|ms| *ms as f32).collect(),
        };
        animenc::gif_opts(&clip, false)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/sprite_sheet/tests.rs"]
mod tests;
