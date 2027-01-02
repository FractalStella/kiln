//! What is left of the nodes for sprites: the list that is saved beside a sheet. The rest is in `crates/filters/src/sheet.rs`.
use crate::gfx::sprite_sheet::MS;

/// Where a sprite is on its sheet, in pixels.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub name: String,
    pub at: [u32; 2],
    pub size: [u32; 2],
    /// What was trimmed off on the left and at the top, and how large the sprite was before. Places of one size are
    /// not trimmed.
    pub off: [u32; 2],
    pub whole: [u32; 2],
    /// From the upper left corner of what is on the sheet.
    pub pivot: [f32; 2],
}

/// What is written beside a sheet.
#[derive(Clone, PartialEq, Debug)]
pub struct Places(pub Vec<Place>);

/// What it says of a sprite besides where it is.
pub const SPRITE_KEYS: [&str; 7] = ["name", "trimmed_left", "trimmed_top", "whole_w", "whole_h", "pivot_x", "pivot_y"];

impl Places {
    /// The list for a sheet saved `times` bigger. Its first words are those of an animated canvas's sheet
    /// (`sprite_sheet::Frames::json`), so what reads that reads this.
    pub fn json(&self, times: u32) -> String {
        let t = times as f32;
        let one = |p: &Place| {
            serde_json::json!({
                "name": p.name,
                "x": p.at[0] * times, "y": p.at[1] * times, "w": p.size[0] * times, "h": p.size[1] * times, "ms": MS,
                "trimmed_left": p.off[0] * times, "trimmed_top": p.off[1] * times,
                "whole_w": p.whole[0] * times, "whole_h": p.whole[1] * times,
                "pivot_x": p.pivot[0] * t, "pivot_y": p.pivot[1] * t,
            })
        };
        let frames: Vec<serde_json::Value> = self.0.iter().map(one).collect();
        serde_json::to_string_pretty(&serde_json::json!({ "frames": frames })).unwrap_or_default()
    }
}
