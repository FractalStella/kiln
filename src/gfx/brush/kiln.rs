//! Kiln's built-in brushes, and `Soft`: Paint's own brush settings from before the shared library. Paint's
//! presets are still written as `Soft` (shorter than the settings table), old `.kpaint` files and the old
//! `paint_brushes.json` hold it, and each one becomes a library brush drawn the Kiln Paint way.

use super::model::Brush;
use super::packs;
use super::settings::{Dyn, PRESS};
use crate::gfx::brush::settings::key;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Soft {
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub flow: f32,
    pub spacing: f32,
    pub steady: f32,
    pub pressure_size: bool,
    pub pressure_opacity: bool,
    /// Pressure thins the paint each stamp lays down: light pressure mixes and builds up, firm pressure covers.
    pub pressure_flow: bool,
    /// The tip's width across its angle as a part of its size: 1 is round, lower is a flat, calligraphy tip.
    pub roundness: f32,
    /// The flat tip's angle in degrees.
    pub angle: f32,
}
impl Default for Soft {
    fn default() -> Self {
        Soft::ROUND
    }
}

/// How far pressure shrinks the size and the strength, as Paint always did (0.2 + 0.8 × pressure, and 0.15 + 0.85).
pub const PRESSURE_SIZE_MIN: f32 = 0.2;
pub const PRESSURE_OPACITY_MIN: f32 = 0.15;
pub const PRESSURE_FLOW_MIN: f32 = 0.15;

/// A 0..1 fraction as a percent, rounded to 0.01 so 0.3 reads back as exactly 30, not 30.000002.
fn pct(f: f32) -> f32 {
    (f * 10000.0).round() / 100.0
}

impl Soft {
    /// The round brush the others are written as changes to.
    pub const ROUND: Soft = Soft {
        size: 12.0,
        hardness: 0.85,
        opacity: 1.0,
        flow: 1.0,
        spacing: 0.08,
        steady: 0.3,
        pressure_size: true,
        pressure_opacity: false,
        pressure_flow: false,
        roundness: 1.0,
        angle: 45.0,
    };

    /// The same brush as a library brush, drawn the Kiln Paint way with a round tip.
    pub fn brush(&self, name: &str) -> Brush {
        let mut b = Brush { name: name.into(), ..Brush::default() };
        let v = &mut b.vals;
        v.set(key::SIZE, self.size);
        v.set(key::HARDNESS, pct(self.hardness));
        v.set(key::OPACITY, pct(self.opacity));
        v.set(key::FLOW, pct(self.flow).max(1.0));
        v.set(key::SPACING, pct(self.spacing).max(1.0));
        v.set(key::STABILIZE, pct(self.steady));
        v.set(key::ROUNDNESS, pct(self.roundness).max(1.0));
        v.set(key::ANGLE, self.angle);
        v.set(key::TIP_KIND, 1.0);
        let press = |on: bool, min: f32| Dyn { src: if on { PRESS } else { 0 }, min, curve: 1.0, ..Dyn::default() };
        v.d.insert("size_dyn".into(), press(self.pressure_size, PRESSURE_SIZE_MIN));
        v.d.insert("opacity_dyn".into(), press(self.pressure_opacity, PRESSURE_OPACITY_MIN));
        v.d.insert("flow_dyn".into(), press(self.pressure_flow, PRESSURE_FLOW_MIN));
        b
    }
}

/// Groups in Paint's Brushes panel, in order. "Tilt" is named for the pen input, not a kind of brush (QA-0145), so
/// the brushes made for a pen that leans are found in one place.
pub const GROUPS: [&str; 11] = [
    "Sketch",
    "Ink",
    "Paint",
    "Wet and blend",
    "Watercolour",
    "Chalk and charcoal",
    "Airbrush",
    "Markers and nibs",
    "Tilt",
    "Texture and effects",
    "Pattern and copy",
];

/// The ids of the Smudge, Blur and Spray brushes, which Paint pins to its tool column.
pub const SMUDGE: &str = "kiln-builtin-smudge";
pub const BLUR: &str = "kiln-builtin-blur";
pub const SPRAY: &str = "kiln-builtin-spray";
/// The Dither, Clone stamp and Healing brush: engine brushes whose "Paints with" setting lays a pattern or a copy of
/// the picture instead of the brush colour. Picking one switches Paint to its tool, which sets the copy's source.
pub const DITHER: &str = "kiln-builtin-dither";
pub const CLONE: &str = "kiln-builtin-clone-stamp";
pub const HEAL: &str = "kiln-builtin-healing-brush";

/// Every built-in brush: the packs, then Kiln's own tools.
pub fn builtins() -> &'static [Brush] {
    static ALL: std::sync::OnceLock<Vec<Brush>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| packs::all().into_iter().chain(packs::first::all().filter(is_tool)).collect())
}

/// The brushes Kiln offered before the packs. They are no longer listed, but a canvas, a pinned slot, a favourite or
/// Quick access that names one still finds it here.
pub fn retired() -> &'static [Brush] {
    static ALL: std::sync::OnceLock<Vec<Brush>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| packs::first::all().filter(|b| !is_tool(b)).collect())
}

/// The built-in brush `uuid`, a retired one too.
pub fn find(uuid: &str) -> Option<&'static Brush> {
    builtins().iter().chain(retired()).find(|b| b.uuid == uuid)
}

/// Whether `uuid` is one of the brushes from before the packs.
pub fn is_retired(uuid: &str) -> bool {
    retired().iter().any(|b| b.uuid == uuid)
}

fn is_tool(b: &Brush) -> bool {
    [SMUDGE, BLUR, SPRAY, DITHER, CLONE, HEAL].contains(&b.uuid.as_str())
}

/// The brush Paint starts with: a plain round one whose width follows pressure.
pub const DEFAULT: &str = "kiln-photoshop-hard-round-size";

pub fn default_brush() -> Brush {
    find(DEFAULT).cloned().expect("the Photoshop pack has the default brush")
}

/// A brush Paint saved before the shared library: a name and its `Soft` settings.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct OldSaved {
    pub name: String,
    pub brush: Soft,
}
