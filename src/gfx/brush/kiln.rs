//! Kiln's built-in brushes, and `Soft`: Paint's own brush settings from before the shared library. Paint's
//! presets are still written as `Soft` (shorter than the settings table), old `.kpaint` files and the old
//! `paint_brushes.json` hold it, and each one becomes a library brush drawn the Kiln Paint way.

use super::model::Brush;
use super::settings::{DIR, Dyn, Key, PRESS, RAND, SPEED, TILT};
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
        ROUND
    }
}

const ROUND: Soft = Soft {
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

/// How far pressure shrinks the size and the strength, as Paint always did (0.2 + 0.8 × pressure, and 0.15 + 0.85).
pub const PRESSURE_SIZE_MIN: f32 = 0.2;
pub const PRESSURE_OPACITY_MIN: f32 = 0.15;
pub const PRESSURE_FLOW_MIN: f32 = 0.15;

/// A 0..1 fraction as a percent, rounded to 0.01 so 0.3 reads back as exactly 30, not 30.000002.
fn pct(f: f32) -> f32 {
    (f * 10000.0).round() / 100.0
}

impl Soft {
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

// Every built-in brush mixes its colours digitally, as Krita's do (owner, 2026-12-21: "match it to Krita");
// pigment mixing stays a setting of each brush.

/// One built-in brush: the round brush it starts from (`soft`), its tip and grain pictures ("" for the round tip or
/// no grain), then settings and dynamics on top. A grain is switched on with its depth and scale in `set`.
struct Def {
    name: &'static str,
    group: &'static str,
    note: &'static str,
    soft: Soft,
    tip: &'static str,
    grain: &'static str,
    set: &'static [(Key, f32)],
    dyns: &'static [(Key, Dyn)],
}
const BASE: Def = Def { name: "", group: "", note: "", soft: ROUND, tip: "", grain: "", set: &[], dyns: &[] };

/// A dynamic: what drives it, its lowest value, its curve, and whether it runs the other way.
const fn dy(src: u32, min: f32, curve: f32, reverse: bool) -> Dyn {
    Dyn { src, min, curve, jitter: 0.5, reverse, mix: 0, own: [0.0; super::settings::SENSORS] }
}
/// A random dynamic: each stamp changes by up to `jitter` (an angle by up to that part of a turn).
const fn rnd(jitter: f32) -> Dyn {
    Dyn { src: RAND, min: 0.0, curve: 1.0, jitter, reverse: false, mix: 0, own: [0.0; super::settings::SENSORS] }
}
/// Pressure sets the value and a quick hand thins it a little: speed has its own, much flatter curve, so the width
/// does not flutter with every change of pace.
const fn press_speed(min: f32, curve: f32, speed_curve: f32) -> Dyn {
    let mut d = dy(PRESS | SPEED, min, curve, false);
    d.own[SPEED.trailing_zeros() as usize] = speed_curve;
    d
}
/// Pressure sets the value and each stamp varies by up to `jitter` around it.
const fn press_rnd(min: f32, jitter: f32) -> Dyn {
    let mut d = dy(PRESS | RAND, min, 1.0, false);
    d.jitter = jitter;
    d
}
/// The tip turns with the stroke.
const FOLLOW: (Key, Dyn) = (key::ANGLE_DYN, dy(DIR, 0.0, 1.0, false));
/// A grain that shows most under a light touch and fills in under a hard press, as on real paper.
const PRESS_TOOTH: (Key, Dyn) = (key::GRAIN_DEPTH_DYN, dy(PRESS, 0.35, 1.0, true));

/// How dark a pencil's lead draws: hardly anything under a light touch, so tone is built up in passes.
const LEAD: Dyn = dy(PRESS, 0.12, 1.2, false);
/// Each stamp of a picture tip is turned at random, or its specks line up into streaks along the stroke.
const TURNED: (Key, Dyn) = (key::ANGLE_DYN, rnd(1.0));

/// Kiln's default brush set (2026-12-21): kinds of brush a full painting program offers, each using what makes it
/// look like its real tool: bristle tips that streak and run dry, rough and speckled edges, paper tooth that a light
/// touch catches, colour that varies from hair to hair, and wet paint.
const DEFS: &[Def] = &[
    // Sketch
    Def {
        name: "Quick round",
        group: "Sketch",
        note: "A fast, soft round brush for quick sketches: small spacing, pressure still sets the size",
        soft: Soft { size: 10.0, hardness: 0.6, opacity: 1.0, flow: 1.0, spacing: 0.15, steady: 0.1, ..ROUND },
        ..BASE
    },
    Def {
        name: "Hard pencil",
        group: "Sketch",
        note: "Light, thin lines with the tooth of the paper",
        soft: Soft { size: 3.0, hardness: 0.9, opacity: 0.85, flow: 0.7, steady: 0.15, pressure_opacity: true, ..ROUND },
        grain: "Paper",
        set: &[(key::GRAIN_DEPTH, 55.0), (key::GRAIN_SCALE, 70.0), (key::GRAIN_BLEND, 1.0), (key::SPECKLE, 20.0)],
        dyns: &[(key::OPACITY_DYN, LEAD), (key::SIZE_DYN, dy(PRESS, 0.7, 1.0, false)), PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Soft pencil",
        group: "Sketch",
        note: "Dark, grainy sketching that fills in as you press",
        soft: Soft { size: 7.0, hardness: 0.7, opacity: 1.0, flow: 0.6, steady: 0.15, pressure_opacity: true, ..ROUND },
        tip: "Graphite",
        grain: "Paper",
        set: &[(key::GRAIN_DEPTH, 80.0), (key::GRAIN_SCALE, 90.0), (key::GRAIN_BLEND, 1.0), (key::SPECKLE, 10.0)],
        dyns: &[(key::OPACITY_DYN, LEAD), (key::SIZE_DYN, dy(PRESS, 0.6, 1.0, false)), TURNED, PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Tilt pencil",
        group: "Tilt",
        note: "Thin upright, wide shading when tilted",
        soft: Soft { size: 18.0, hardness: 0.55, opacity: 0.9, flow: 0.5, steady: 0.15, ..ROUND },
        grain: "Paper",
        set: &[(key::GRAIN_DEPTH, 75.0), (key::GRAIN_BLEND, 1.0), (key::SPECKLE, 20.0)],
        dyns: &[
            (key::SIZE_DYN, dy(TILT, 0.2, 1.0, false)),
            (key::OPACITY_DYN, LEAD),
            (key::FLOW_DYN, dy(TILT, 0.45, 1.0, false)),
            PRESS_TOOTH,
        ],
        ..BASE
    },
    Def {
        name: "Coloured pencil",
        group: "Sketch",
        note: "Waxy colour that skips over the paper and shifts a little in shade",
        soft: Soft { size: 6.0, hardness: 0.8, opacity: 0.9, flow: 0.6, steady: 0.15, pressure_opacity: true, ..ROUND },
        tip: "Graphite",
        grain: "Rough",
        set: &[
            (key::GRAIN_DEPTH, 70.0),
            (key::GRAIN_SCALE, 60.0),
            (key::GRAIN_BLEND, 1.0),
            (key::SPECKLE, 25.0),
            (key::HUE_JIT, 2.0),
            (key::BRI_JIT, 5.0),
        ],
        dyns: &[(key::OPACITY_DYN, LEAD), (key::SIZE_DYN, dy(PRESS, 0.65, 1.0, false)), TURNED, PRESS_TOOTH],
        ..BASE
    },
    // Ink
    Def {
        name: "Hard round",
        group: "Ink",
        note: "Plain round brush with a crisp edge",
        soft: Soft { size: 12.0, hardness: 1.0, ..ROUND },
        ..BASE
    },
    Def {
        name: "Ink pen",
        group: "Ink",
        note: "Line art that swells with pressure and tapers at both ends",
        soft: Soft { size: 8.0, hardness: 1.0, spacing: 0.05, steady: 0.5, ..ROUND },
        set: &[(key::TAPER_SIZE, 1.0), (key::TAPER_START, 12.0), (key::TAPER_END, 18.0)],
        dyns: &[(key::SIZE_DYN, dy(PRESS, 0.08, 1.5, false))],
        ..BASE
    },
    Def {
        name: "Fine liner",
        group: "Ink",
        note: "Thin line that keeps its width",
        soft: Soft { size: 3.0, hardness: 1.0, spacing: 0.05, steady: 0.4, pressure_size: false, ..ROUND },
        ..BASE
    },
    Def {
        name: "Brush pen",
        group: "Ink",
        note: "A springy brush tip: bold when pressed, thinner when quick",
        soft: Soft { size: 16.0, hardness: 0.95, spacing: 0.05, steady: 0.45, ..ROUND },
        set: &[(key::TAPER_SIZE, 1.0), (key::TAPER_START, 20.0), (key::TAPER_END, 30.0)],
        dyns: &[(key::SIZE_DYN, press_speed(0.1, 1.4, 0.35))],
        ..BASE
    },
    Def {
        name: "Rough ink",
        group: "Ink",
        note: "Ink on toothy paper: a ragged, broken edge",
        soft: Soft { size: 12.0, hardness: 1.0, spacing: 0.14, steady: 0.35, ..ROUND },
        set: &[(key::EDGE_ROUGH, 70.0), (key::SPECKLE, 6.0)],
        dyns: &[(key::SIZE_DYN, dy(PRESS, 0.3, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Sumi brush",
        group: "Ink",
        note: "A soft hair brush whose hairs split and run dry as the stroke goes on",
        soft: Soft { size: 26.0, hardness: 0.9, steady: 0.3, ..ROUND },
        set: &[
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 70.0),
            (key::BRISTLE_SIZE, 9.0),
            (key::BRISTLE_DRY, 40.0),
            (key::BRISTLE_JIT, 70.0),
        ],
        dyns: &[(key::SIZE_DYN, dy(PRESS, 0.15, 1.2, false)), FOLLOW],
        ..BASE
    },
    // Paint
    Def {
        name: "Round bristle",
        group: "Paint",
        note: "A loaded round brush: hairs that streak, skip over the canvas when light and fill in when pressed",
        soft: Soft { size: 30.0, hardness: 0.85, flow: 0.8, steady: 0.2, ..ROUND },
        grain: "Canvas",
        set: &[
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 80.0),
            (key::BRISTLE_SIZE, 10.0),
            (key::BRISTLE_DRY, 25.0),
            (key::BRISTLE_JIT, 50.0),
            (key::BRI_JIT, 3.0),
            (key::GRAIN_DEPTH, 80.0),
            (key::GRAIN_CONTRAST, 30.0),
            (key::GRAIN_BLEND, 1.0),
        ],
        dyns: &[
            (key::SIZE_DYN, dy(PRESS, 0.35, 1.0, false)),
            (key::FLOW_DYN, dy(PRESS, 0.3, 0.7, false)),
            (key::GRAIN_DEPTH_DYN, dy(PRESS, 0.1, 1.0, true)),
            FOLLOW,
        ],
        ..BASE
    },
    Def {
        name: "Flat brush",
        group: "Paint",
        note: "Wide, flat bristles: broad strokes one way, thin the other",
        soft: Soft { size: 32.0, hardness: 0.85, flow: 0.8, roundness: 0.3, angle: 90.0, steady: 0.2, pressure_size: false, ..ROUND },
        set: &[
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 70.0),
            (key::BRISTLE_SIZE, 8.0),
            (key::BRISTLE_DRY, 30.0),
            (key::BRISTLE_JIT, 45.0),
            (key::BRI_JIT, 3.0),
        ],
        dyns: &[FOLLOW],
        ..BASE
    },
    Def {
        name: "Dry brush",
        group: "Paint",
        note: "Little paint on stiff bristles: broken streaks that skip over the canvas",
        soft: Soft { size: 36.0, hardness: 0.9, flow: 0.9, steady: 0.2, pressure_size: false, ..ROUND },
        grain: "Coarse canvas",
        set: &[
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 45.0),
            (key::BRISTLE_SIZE, 7.0),
            (key::BRISTLE_DRY, 60.0),
            (key::BRISTLE_JIT, 85.0),
            (key::GRAIN_DEPTH, 55.0),
            (key::GRAIN_SCALE, 80.0),
            (key::GRAIN_BLEND, 1.0),
        ],
        dyns: &[FOLLOW, PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Paint brush",
        group: "Paint",
        note: "Opaque, matte paint with a soft, slightly ragged edge",
        soft: Soft { size: 26.0, hardness: 0.5, flow: 0.8, steady: 0.2, pressure_flow: true, ..ROUND },
        grain: "Canvas",
        // The soft shoulder is what the canvas bites into: a crisp edge gave the weave nothing to break up, and a rough
        // edge that changes every stamp is filled in by the next one. The middle still covers in one stroke.
        set: &[(key::EDGE_ROUGH, 25.0), (key::GRAIN_DEPTH, 45.0), (key::GRAIN_SCALE, 120.0), (key::GRAIN_BLEND, 1.0)],
        dyns: &[(key::SIZE_DYN, dy(PRESS, 0.35, 1.0, false)), PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Acrylic brush",
        group: "Paint",
        note: "Quick-drying flat brush: opaque streaky strokes that barely blend",
        soft: Soft { size: 28.0, hardness: 0.85, flow: 0.8, roundness: 0.5, angle: 90.0, steady: 0.2, ..ROUND },
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 100.0),
            (key::WET_DRAG, 85.0),
            (key::WET_ENDLESS, 1.0),
            (key::GRAIN_DEPTH, 25.0),
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 50.0),
            (key::BRISTLE_SIZE, 12.0),
            (key::BRISTLE_JIT, 40.0),
        ],
        grain: "Gesso",
        dyns: &[FOLLOW],
        ..BASE
    },
    Def {
        name: "Oil brush",
        group: "Paint",
        note: "Thick, flat bristles that blend into wet paint",
        // Hard and flat with many fine hairs, so the stroke is a solid band of paint with streaks in it; the pooled
        // edge gives it the darker rim of thick paint, as Krita's thick paint brushes have.
        soft: Soft { size: 28.0, hardness: 0.95, flow: 0.8, roundness: 0.4, angle: 90.0, steady: 0.25, ..ROUND },
        grain: "Coarse canvas",
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 100.0),
            (key::WET_DRAG, 92.0),
            (key::WET_ENDLESS, 1.0),
            (key::IMPASTO, 40.0),
            (key::GRAIN_DEPTH, 50.0),
            (key::GRAIN_SCALE, 100.0),
            (key::EDGE_ROUGH, 20.0),
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 120.0),
            (key::BRISTLE_SIZE, 8.0),
            (key::BRISTLE_JIT, 30.0),
            (key::WC_ON, 1.0),
            (key::WC_DARK, 60.0),
            (key::WC_OPACITY, 0.0),
            (key::WC_RANGE, 2.0),
            (key::WC_BLUR, 0.0),
        ],
        dyns: &[FOLLOW, (key::WET_LOAD_DYN, dy(PRESS, 0.25, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Palette knife",
        group: "Paint",
        note: "A flat blade that lays a slab of paint and drags it in one wide stroke",
        soft: Soft { size: 36.0, hardness: 1.0, roundness: 0.12, angle: 0.0, spacing: 0.04, steady: 0.3, pressure_size: false, ..ROUND },
        grain: "Rough",
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 100.0),
            (key::WET_DRAG, 80.0),
            (key::IMPASTO, 70.0),
            (key::EDGE_ROUGH, 20.0),
            (key::GRAIN_DEPTH, 30.0),
        ],
        ..BASE
    },
    // Wet and blend
    Def {
        name: "Wet round",
        group: "Wet and blend",
        note: "Carries its colour and drags a little of what it passes over",
        soft: Soft { size: 24.0, hardness: 0.9, flow: 0.6, spacing: 0.06, steady: 0.2, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 60.0), (key::WET_DRAG, 97.0), (key::WET_ENDLESS, 1.0)],
        ..BASE
    },
    Def {
        name: "Blending brush",
        group: "Wet and blend",
        note: "Press hard for solid colour, ease off to blend",
        // Pressure swaps paint for pickup and leaves the width alone, so a light touch blends as wide an area.
        soft: Soft { size: 30.0, hardness: 0.2, flow: 0.8, spacing: 0.06, steady: 0.2, pressure_size: false, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 70.0), (key::WET_DRAG, 60.0)],
        // A light touch gives no paint and takes up the most canvas; a full press gives all its paint and takes up
        // next to nothing.
        dyns: &[(key::WET_LOAD_DYN, dy(PRESS, 0.0, 1.5, false)), (key::WET_DYN, dy(PRESS, 0.03, 1.0, true))],
        ..BASE
    },
    Def {
        name: "Mixer brush",
        group: "Wet and blend",
        note: "Bristles that streak the colours together",
        // Upright and flat, not turning with the stroke: wide across a sideways stroke, narrow up and down.
        soft: Soft { size: 32.0, hardness: 0.8, flow: 0.85, roundness: 0.65, angle: 90.0, steady: 0.2, ..ROUND },
        // Many hairs give a solid body of paint; they are a little uneven, so the ends and the rough edge fray, like Krita's wet bristles.
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 100.0),
            (key::WET_DRAG, 97.0),
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 200.0),
            (key::BRISTLE_SIZE, 5.0),
            (key::BRISTLE_JIT, 35.0),
            (key::EDGE_ROUGH, 60.0),
        ],
        dyns: &[(key::WET_LOAD_DYN, dy(PRESS, 0.2, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Streaky bristles",
        group: "Wet and blend",
        note: "Hairs that drag the colours they pass into streaks and grey out as they run dry",
        soft: Soft { size: 36.0, hardness: 0.8, flow: 1.0, roundness: 0.5, angle: 90.0, steady: 0.2, ..ROUND },
        set: &[
            (key::BRISTLES_ON, 1.0),
            (key::BRISTLE_COUNT, 60.0),
            (key::BRISTLE_SIZE, 12.0),
            (key::BRISTLE_JIT, 60.0),
            (key::BRISTLE_DRY, 45.0),
            (key::BRISTLE_PICKUP, 35.0),
            (key::BRISTLE_GREYS, 1.0),
            (key::BRISTLE_PRESS_INK, 40.0),
        ],
        dyns: &[FOLLOW],
        ..BASE
    },
    Def {
        name: "Blender",
        group: "Wet and blend",
        note: "Empty brush that blends the colours it passes: the harder you press, the more",
        // Reads one point, so it drags clean colours instead of greying them; thin, so the picture shows through.
        soft: Soft { size: 34.0, hardness: 0.0, flow: 0.35, spacing: 0.05, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 0.0), (key::WET_DRAG, 90.0)],
        // Pressure sets how much one stroke can blend (its opacity). On the flow alone the many close stamps added up to
        // nearly the full blend under any touch.
        dyns: &[(key::OPACITY_DYN, dy(PRESS, 0.15, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Smudge",
        group: "Wet and blend",
        note: "Pushes the paint along, like a finger",
        // Moves the pixels themselves (no paint of its own), so the colours stay full and streak like Krita's smear.
        soft: Soft { size: 22.0, hardness: 0.7, flow: 0.7, spacing: 0.05, steady: 0.1, pressure_size: false, ..ROUND },
        tip: "Worn round",
        set: &[(key::SMEAR, 97.0)],
        dyns: &[(key::FLOW_DYN, dy(PRESS, 0.3, 1.0, false)), TURNED],
        ..BASE
    },
    Def {
        name: "Blur",
        group: "Wet and blend",
        note: "Softens what the brush passes over, pulling it a little along the stroke",
        soft: Soft { size: 32.0, hardness: 0.2, spacing: 0.05, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::SMEAR, 45.0), (key::WET_BLUR, 60.0)],
        dyns: &[(key::FLOW_DYN, dy(PRESS, 0.3, 1.0, false))],
        ..BASE
    },
    // Watercolour
    Def {
        name: "Watercolour",
        group: "Watercolour",
        note: "See-through washes with darker edges",
        soft: Soft { size: 40.0, hardness: 0.9, opacity: 0.95, flow: 0.4, spacing: 0.22, steady: 0.15, pressure_flow: true, ..ROUND },
        tip: "Ink blob",
        grain: "Watercolour paper",
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 80.0),
            (key::WET_DRAG, 40.0),
            (key::WET_DILUTION, 25.0),
            (key::BLEED, 30.0),
            (key::GRANULATE, 35.0),
            (key::EDGE_ROUGH, 75.0),
            (key::SCATTER, 45.0),
            (key::WC_ON, 1.0),
            (key::WC_DARK, 60.0),
            (key::GRAIN_DEPTH, 40.0),
        ],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), (key::SIZE_DYN, press_rnd(0.35, 0.3)), (key::WET_LOAD_DYN, dy(PRESS, 0.3, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Watercolour blend",
        group: "Watercolour",
        note: "See-through wash: press to lay colour, ease off to blend",
        soft: Soft { size: 28.0, hardness: 0.4, opacity: 0.5, flow: 0.5, spacing: 0.05, steady: 0.15, ..ROUND },
        grain: "Watercolour paper",
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 80.0),
            (key::WET_DRAG, 65.0),
            (key::WET_DILUTION, 35.0),
            (key::WET_ENDLESS, 1.0),
            (key::WC_ON, 1.0),
            (key::GRAIN_DEPTH, 45.0),
        ],
        dyns: &[(key::WET_LOAD_DYN, dy(PRESS, 0.1, 1.3, false)), (key::WET_DYN, dy(PRESS, 0.3, 1.0, true))],
        ..BASE
    },
    Def {
        name: "Wet wash",
        group: "Watercolour",
        note: "A big, very wet wash with cloudy, ragged edges that bleeds into the paper",
        soft: Soft { size: 70.0, hardness: 0.4, opacity: 0.8, flow: 0.35, spacing: 0.2, steady: 0.1, pressure_size: false, ..ROUND },
        tip: "Cloud",
        grain: "Watercolour paper",
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 75.0),
            (key::WET_DRAG, 60.0),
            (key::WET_DILUTION, 30.0),
            (key::BLEED, 60.0),
            (key::GRANULATE, 25.0),
            (key::EDGE_ROUGH, 60.0),
            (key::SCATTER, 80.0),
            (key::GRAIN_DEPTH, 35.0),
        ],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), (key::SIZE_DYN, press_rnd(0.5, 0.35)), (key::FLOW_DYN, dy(PRESS, 0.3, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Dry watercolour",
        group: "Watercolour",
        note: "Grainy colour that settles in the paper",
        soft: Soft { size: 34.0, hardness: 0.35, opacity: 1.0, flow: 0.18, spacing: 0.06, steady: 0.15, pressure_flow: true, ..ROUND },
        grain: "Watercolour paper",
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 80.0),
            (key::WET_DRAG, 20.0),
            (key::WET_DILUTION, 20.0),
            (key::GRANULATE, 60.0),
            (key::EDGE_ROUGH, 35.0),
            (key::SPECKLE, 30.0),
            (key::GRAIN_DEPTH, 70.0),
            (key::GRAIN_BLEND, 1.0),
        ],
        dyns: &[PRESS_TOOTH],
        ..BASE
    },
    // Chalk and charcoal
    Def {
        name: "Charcoal",
        group: "Chalk and charcoal",
        note: "Smudgy, grainy black that catches the tooth of the paper",
        soft: Soft { size: 30.0, hardness: 0.8, opacity: 0.9, flow: 0.8, spacing: 0.1, steady: 0.1, pressure_opacity: true, ..ROUND },
        tip: "Charcoal",
        grain: "Charcoal paper",
        set: &[(key::GRAIN_DEPTH, 65.0), (key::GRAIN_BLEND, 1.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Charcoal stick",
        group: "Chalk and charcoal",
        note: "Broad, broken strokes from the side of the stick",
        soft: Soft {
            size: 40.0,
            hardness: 0.8,
            opacity: 0.95,
            flow: 0.8,
            spacing: 0.08,
            steady: 0.1,
            pressure_size: false,
            pressure_opacity: true,
            ..ROUND
        },
        tip: "Chalk stick",
        grain: "Charcoal paper",
        set: &[(key::GRAIN_DEPTH, 60.0), (key::GRAIN_BLEND, 1.0), (key::GRAIN_SCALE, 120.0)],
        dyns: &[FOLLOW, PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Pastel",
        group: "Chalk and charcoal",
        note: "Soft, broken colour that sits on the grain of the paper",
        soft: Soft { size: 30.0, hardness: 0.7, opacity: 0.9, flow: 0.6, spacing: 0.1, steady: 0.1, pressure_opacity: true, ..ROUND },
        tip: "Pastel",
        grain: "Rough",
        set: &[(key::GRAIN_DEPTH, 75.0), (key::GRAIN_BLEND, 1.0), (key::HUE_JIT, 2.0), (key::BRI_JIT, 6.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Chalk",
        group: "Chalk and charcoal",
        note: "Dusty chalk on a rough board: crumbly edges and specks of bare ground",
        soft: Soft { size: 26.0, hardness: 0.8, opacity: 0.95, flow: 0.85, spacing: 0.1, steady: 0.1, pressure_opacity: true, ..ROUND },
        tip: "Chalk stick",
        grain: "Rough",
        set: &[(key::GRAIN_DEPTH, 55.0), (key::GRAIN_BLEND, 1.0), (key::SPECKLE, 15.0), (key::GRAIN_SCALE, 70.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), PRESS_TOOTH],
        ..BASE
    },
    Def {
        name: "Oil pastel",
        group: "Chalk and charcoal",
        note: "Thick, waxy colour with a rough edge",
        soft: Soft { size: 24.0, hardness: 0.85, flow: 0.8, spacing: 0.06, steady: 0.15, ..ROUND },
        grain: "Canvas",
        set: &[
            (key::EDGE_ROUGH, 40.0),
            (key::GRAIN_DEPTH, 55.0),
            (key::GRAIN_BLEND, 1.0),
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 100.0),
            (key::WET_DRAG, 20.0),
            (key::WET_ENDLESS, 1.0),
            (key::BRI_JIT, 4.0),
        ],
        dyns: &[PRESS_TOOTH],
        ..BASE
    },
    // Airbrush
    Def {
        name: "Airbrush",
        group: "Airbrush",
        note: "Builds colour up slowly with a very soft edge",
        soft: Soft { size: 80.0, hardness: 0.0, flow: 0.1, spacing: 0.06, steady: 0.1, pressure_size: false, pressure_flow: true, ..ROUND },
        ..BASE
    },
    Def {
        name: "Soft round",
        group: "Airbrush",
        note: "Round brush that fades out to its edge",
        soft: Soft { size: 40.0, hardness: 0.0, flow: 0.5, steady: 0.1, ..ROUND },
        ..BASE
    },
    Def {
        name: "Grainy airbrush",
        group: "Airbrush",
        note: "A soft spray of fine specks for gritty shading",
        soft: Soft {
            size: 70.0,
            hardness: 0.0,
            flow: 0.25,
            spacing: 0.08,
            steady: 0.1,
            pressure_size: false,
            pressure_flow: true,
            ..ROUND
        },
        set: &[(key::SPECKLE, 75.0)],
        ..BASE
    },
    Def {
        name: "Spray",
        group: "Airbrush",
        note: "Small dabs sprayed around the tip: the old Spray tool",
        soft: Soft { size: 40.0, hardness: 1.0, flow: 1.0, spacing: 0.25, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::SPRAY_ON, 1.0), (key::SPRAY_SIZE, 8.0), (key::SPRAY_DENSITY, 12.0), (key::SPRAY_DEV, 50.0)],
        ..BASE
    },
    Def {
        name: "Particle swarm",
        group: "Texture and effects",
        note: "A swarm of fine trails that chase the pen and curl round it",
        soft: Soft { size: 30.0, hardness: 1.0, flow: 1.0, steady: 0.0, pressure_size: false, ..ROUND },
        set: &[
            (key::ENGINE, crate::gfx::brush::engines::PARTICLES as f32),
            (key::PARTICLE_COUNT, 40.0),
            (key::PARTICLE_WEIGHT, 25.0),
            (key::PARTICLE_ITER, 8.0),
        ],
        ..BASE
    },
    Def {
        name: "Sketch lines",
        group: "Sketch",
        note: "Go over a shape again and fine joining lines hatch it in",
        soft: Soft { size: 40.0, hardness: 1.0, opacity: 0.8, flow: 0.35, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::ENGINE, crate::gfx::brush::engines::SKETCH as f32), (key::SKETCH_DENSITY, 40.0)],
        dyns: &[(key::FLOW_DYN, dy(PRESS, 0.2, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Splatter",
        group: "Airbrush",
        note: "Flicked paint: drops of every size thrown about the line",
        soft: Soft { size: 50.0, hardness: 1.0, flow: 1.0, spacing: 0.6, steady: 0.0, pressure_size: false, ..ROUND },
        tip: "Splatter",
        set: &[(key::SCATTER, 70.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), (key::SIZE_DYN, rnd(0.7))],
        ..BASE
    },
    // Markers and nibs
    Def {
        name: "Marker",
        group: "Markers and nibs",
        note: "Flat see-through colour that does not build up in one stroke",
        soft: Soft { size: 18.0, hardness: 0.9, opacity: 0.55, spacing: 0.06, steady: 0.2, pressure_size: false, ..ROUND },
        grain: "Noise",
        set: &[(key::GRAIN_DEPTH, 12.0), (key::GRAIN_SCALE, 60.0)],
        ..BASE
    },
    Def {
        name: "Chisel marker",
        group: "Markers and nibs",
        note: "A broad flat tip, see-through like a marker",
        soft: Soft { size: 24.0, hardness: 0.95, opacity: 0.6, roundness: 0.4, angle: 0.0, spacing: 0.05, pressure_size: false, ..ROUND },
        grain: "Noise",
        set: &[(key::GRAIN_DEPTH, 12.0), (key::GRAIN_SCALE, 60.0)],
        ..BASE
    },
    Def {
        name: "Calligraphy pen",
        group: "Markers and nibs",
        note: "A thin flat nib at 45°: thick and thin lines from the stroke's direction",
        soft: Soft { size: 16.0, hardness: 1.0, roundness: 0.18, angle: 45.0, spacing: 0.04, steady: 0.35, pressure_size: false, ..ROUND },
        ..BASE
    },
    Def {
        name: "Ribbon pen",
        group: "Markers and nibs",
        note: "Flat nib that turns with the line: an even ribbon",
        soft: Soft { size: 18.0, hardness: 1.0, roundness: 0.15, angle: 90.0, spacing: 0.04, steady: 0.35, ..ROUND },
        dyns: &[FOLLOW, (key::SIZE_DYN, dy(PRESS, 0.5, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Tilt nib",
        group: "Tilt",
        note: "Flat nib that turns with the pen's lean",
        soft: Soft { size: 18.0, hardness: 1.0, roundness: 0.2, angle: 0.0, spacing: 0.04, steady: 0.35, pressure_size: false, ..ROUND },
        dyns: &[(key::ANGLE_DYN, dy(TILT, 0.0, 1.0, false)), (key::SIZE_DYN, dy(PRESS, 0.6, 1.0, false))],
        ..BASE
    },
    Def {
        name: "Tilt shader",
        group: "Tilt",
        note: "Soft blending tip that stretches with the lean",
        soft: Soft {
            size: 60.0,
            hardness: 0.1,
            flow: 0.15,
            roundness: 0.55,
            angle: 0.0,
            spacing: 0.06,
            steady: 0.1,
            pressure_size: false,
            ..ROUND
        },
        dyns: &[
            (key::SIZE_DYN, dy(TILT, 0.35, 1.0, false)),
            (key::ANGLE_DYN, dy(TILT, 0.0, 1.0, false)),
            (key::FLOW_DYN, dy(PRESS, PRESSURE_FLOW_MIN, 1.0, false)),
        ],
        ..BASE
    },
    // Texture and effects
    Def {
        name: "Sponge",
        group: "Texture and effects",
        note: "Dabs a porous, mottled texture",
        soft: Soft { size: 40.0, hardness: 0.9, flow: 0.9, spacing: 0.35, steady: 0.0, pressure_size: false, ..ROUND },
        tip: "Sponge",
        grain: "Noise",
        set: &[(key::GRAIN_DEPTH, 40.0), (key::SCATTER, 30.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0))],
        ..BASE
    },
    Def {
        name: "Stipple",
        group: "Texture and effects",
        note: "Many small dots for shading by texture",
        soft: Soft { size: 30.0, hardness: 1.0, flow: 1.0, spacing: 0.3, steady: 0.0, pressure_size: false, ..ROUND },
        tip: "Stipple",
        set: &[(key::SCATTER, 40.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0))],
        ..BASE
    },
    Def {
        name: "Foliage",
        group: "Texture and effects",
        note: "Clusters of leaves in shades of the colour, for trees and bushes",
        soft: Soft { size: 60.0, hardness: 1.0, flow: 1.0, spacing: 0.45, steady: 0.0, pressure_size: false, ..ROUND },
        tip: "Foliage",
        set: &[(key::SCATTER, 60.0), (key::HUE_JIT, 4.0), (key::SAT_JIT, 8.0), (key::BRI_JIT, 14.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), (key::SIZE_DYN, rnd(0.5))],
        ..BASE
    },
    Def {
        name: "Grass",
        group: "Texture and effects",
        note: "Tufts of grass blades, each a slightly different shade",
        soft: Soft { size: 60.0, hardness: 1.0, flow: 1.0, spacing: 0.45, steady: 0.0, pressure_size: false, ..ROUND },
        tip: "Grass",
        set: &[(key::SCATTER, 25.0), (key::HUE_JIT, 4.0), (key::BRI_JIT, 12.0)],
        dyns: &[(key::SIZE_DYN, rnd(0.4))],
        ..BASE
    },
    Def {
        name: "Cloud",
        group: "Texture and effects",
        note: "Soft, lumpy billows for clouds, smoke and foam",
        soft: Soft {
            size: 90.0,
            hardness: 0.5,
            flow: 0.35,
            spacing: 0.25,
            steady: 0.1,
            pressure_size: false,
            pressure_opacity: true,
            ..ROUND
        },
        tip: "Cloud",
        set: &[(key::SCATTER, 25.0)],
        dyns: &[(key::ANGLE_DYN, rnd(1.0)), (key::SIZE_DYN, rnd(0.4))],
        ..BASE
    },
    Def {
        name: "Rake",
        group: "Texture and effects",
        note: "Several fine lines at once, for hair, fur and wood grain",
        soft: Soft { size: 30.0, hardness: 1.0, spacing: 0.03, steady: 0.3, pressure_size: false, ..ROUND },
        tip: "Rake",
        dyns: &[(key::ANGLE_DYN, dy(DIR, 0.0, 1.0, false)), (key::OPACITY_DYN, dy(PRESS, 0.3, 1.0, false))],
        set: &[(key::ANGLE, 90.0)],
        ..BASE
    },
    Def {
        name: "Hatching",
        group: "Texture and effects",
        note: "Shades with diagonal lines in the paper: press harder to fill them in",
        soft: Soft { size: 40.0, hardness: 0.5, flow: 0.5, steady: 0.1, pressure_size: false, pressure_opacity: true, ..ROUND },
        grain: "Hatching",
        set: &[(key::GRAIN_DEPTH, 100.0), (key::GRAIN_BLEND, 1.0)],
        dyns: &[(key::GRAIN_DEPTH_DYN, dy(PRESS, 0.4, 1.5, true))],
        ..BASE
    },
    // Pattern and copy
    Def {
        name: "Dither",
        group: "Pattern and copy",
        note: "Mixes the brush and second colour in a pattern",
        soft: Soft { size: 12.0, hardness: 1.0, flow: 1.0, spacing: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::PAINTS, 1.0)],
        ..BASE
    },
    Def {
        name: "Clone stamp",
        group: "Pattern and copy",
        note: "Paints a copy of another part: Ctrl+click sets the source",
        soft: Soft { size: 24.0, hardness: 0.5, flow: 1.0, spacing: 0.08, ..ROUND },
        set: &[(key::PAINTS, 2.0)],
        ..BASE
    },
    Def {
        name: "Healing brush",
        group: "Pattern and copy",
        note: "Copies texture, matches colour; Ctrl+click sets the source",
        soft: Soft { size: 24.0, hardness: 0.5, flow: 1.0, spacing: 0.08, ..ROUND },
        set: &[(key::PAINTS, 3.0)],
        ..BASE
    },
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

/// A built-in brush's id: fixed, so Paint knows it again in a saved canvas and its preview is drawn once.
fn builtin_uuid(name: &str) -> String {
    format!("kiln-builtin-{}", name.to_lowercase().replace(' ', "-"))
}

impl Def {
    fn brush(&self) -> Brush {
        let mut b = self.soft.brush(self.name);
        let v = &mut b.vals;
        if !self.tip.is_empty() {
            b.pics[0].builtin = self.tip.into();
            v.set(key::TIP_KIND, 0.0);
        }
        if !self.grain.is_empty() {
            b.pics[1].builtin = self.grain.into();
            v.set(key::GRAIN_ON, 1.0);
        }
        for &(id, x) in self.set {
            v.set(id, x);
        }
        for &(id, d) in self.dyns {
            v.d.insert(id.0.into(), d);
        }
        b.group = self.group.into();
        b.note = self.note.into();
        b.uuid = builtin_uuid(self.name);
        b.author = "Kiln".into();
        b
    }
}

/// Every built-in brush, in `GROUPS` order.
pub fn builtins() -> &'static [Brush] {
    static ALL: std::sync::OnceLock<Vec<Brush>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| DEFS.iter().map(Def::brush).collect())
}

/// The built-in brush Paint starts with.
pub fn default_brush() -> Brush {
    builtins().iter().find(|b| b.name == "Hard round").cloned().unwrap_or_else(|| ROUND.brush("Hard round"))
}

/// A brush Paint saved before the shared library: a name and its `Soft` settings.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct OldSaved {
    pub name: String,
    pub brush: Soft,
}
