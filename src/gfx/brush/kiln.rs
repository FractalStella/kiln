//! Kiln's built-in brushes, and `Soft`: Paint's own brush settings from before the shared library. Paint's
//! presets are still written as `Soft` (shorter than the settings table), old `.kpaint` files and the old
//! `paint_brushes.json` hold it, and each one becomes a library brush drawn the Kiln Paint way.

use super::model::{self, Brush};
use super::settings::{DIR, Dyn, Key, PRESS, SPEED, TILT};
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

/// Groups in Paint's Brushes panel, in order; the Brushes module's own starting brushes come last.
pub const GROUPS: [&str; 9] =
    ["Ink", "Pencil", "Paint", "Airbrush and markers", "Calligraphy", "Tilt", "Wet", "Textured", "Pattern and copy"];

struct Preset {
    name: &'static str,
    note: &'static str,
    group: &'static str,
    brush: Soft,
}
const fn preset(name: &'static str, note: &'static str, group: &'static str, brush: Soft) -> Preset {
    Preset { name, note, group, brush }
}

const PRESETS: [Preset; 15] = [
    preset("Hard round", "Plain round brush with a crisp edge", "Ink", Soft { size: 12.0, hardness: 1.0, ..ROUND }),
    preset("Ink pen", "Crisp, smooth edge for line art", "Ink", Soft { size: 6.0, hardness: 0.95, spacing: 0.05, steady: 0.45, ..ROUND }),
    preset(
        "Speed ink",
        "Line art that thins out as the hand speeds up, for quick, lively strokes",
        "Ink",
        Soft { size: 8.0, hardness: 1.0, spacing: 0.05, steady: 0.5, ..ROUND },
    ),
    preset(
        "Fine liner",
        "Thin line that keeps its width",
        "Ink",
        Soft { size: 3.0, hardness: 1.0, spacing: 0.05, steady: 0.4, pressure_size: false, ..ROUND },
    ),
    preset(
        "Soft pencil",
        "Sketching with the tooth of the paper; darkens as you go over it",
        "Pencil",
        Soft { size: 4.0, hardness: 0.6, opacity: 0.85, flow: 0.35, steady: 0.15, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Hard pencil",
        "Light, thin sketch lines",
        "Pencil",
        Soft { size: 2.0, hardness: 0.9, opacity: 0.6, flow: 0.5, steady: 0.1, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Paint brush",
        "Round brush with a gentle edge",
        "Paint",
        Soft { size: 28.0, hardness: 0.7, flow: 0.6, steady: 0.2, pressure_flow: true, ..ROUND },
    ),
    preset(
        "Soft round",
        "Round brush that fades out to its edge",
        "Paint",
        Soft { size: 40.0, hardness: 0.0, flow: 0.5, steady: 0.1, ..ROUND },
    ),
    preset(
        "Flat brush",
        "Wide, flat bristles: broad strokes one way, thin the other",
        "Paint",
        Soft { size: 30.0, hardness: 0.8, flow: 0.7, roundness: 0.35, angle: 30.0, steady: 0.2, ..ROUND },
    ),
    preset(
        "Twist bristle",
        "Bristles that turn with the line, and further the faster it goes",
        "Paint",
        Soft { size: 30.0, hardness: 0.8, flow: 0.6, roundness: 0.6, angle: 0.0, steady: 0.2, pressure_flow: true, ..ROUND },
    ),
    preset(
        "Airbrush",
        "Builds colour up slowly with a very soft edge",
        "Airbrush and markers",
        Soft { size: 80.0, hardness: 0.0, flow: 0.08, spacing: 0.06, steady: 0.1, pressure_size: false, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Marker",
        "Flat see-through colour that does not build up in one stroke",
        "Airbrush and markers",
        Soft { size: 18.0, hardness: 0.9, opacity: 0.55, spacing: 0.06, steady: 0.2, pressure_size: false, ..ROUND },
    ),
    preset(
        "Calligraphy pen",
        "A thin flat nib at 45°: thick and thin lines from the stroke's direction",
        "Calligraphy",
        Soft { size: 16.0, hardness: 1.0, roundness: 0.18, angle: 45.0, spacing: 0.04, steady: 0.35, pressure_size: false, ..ROUND },
    ),
    preset(
        "Ribbon pen",
        "A flat nib that turns with the line, so it draws a ribbon of even width",
        "Calligraphy",
        Soft { size: 18.0, hardness: 1.0, roundness: 0.15, angle: 90.0, spacing: 0.04, steady: 0.35, ..ROUND },
    ),
    preset(
        "Chisel marker",
        "A broad flat tip, see-through like a marker",
        "Calligraphy",
        Soft { size: 24.0, hardness: 0.95, opacity: 0.6, roundness: 0.4, angle: 0.0, spacing: 0.05, pressure_size: false, ..ROUND },
    ),
];

/// Sample brushes for a pen that tilts (QA-0145): each a `Soft` brush with tilt added to some of its dynamics as
/// (dynamic, sources, lowest). Upright they draw like their plain kin, so a mouse still gets a usable brush.
type TiltPreset = (&'static str, &'static str, Soft, &'static [(&'static str, u8, f32)]);
const TILT_PRESETS: [TiltPreset; 3] = [
    (
        "Tilt pencil",
        "Thin lines upright; lean the pen over to shade wide and dark with the side of the lead",
        Soft { size: 18.0, hardness: 0.55, opacity: 0.9, flow: 0.35, steady: 0.15, ..ROUND },
        &[("size_dyn", TILT, 0.2), ("opacity_dyn", PRESS, PRESSURE_OPACITY_MIN), ("flow_dyn", TILT, 0.45)],
    ),
    (
        "Tilt nib",
        "A flat nib that turns to the way the pen leans, like a real calligraphy pen",
        Soft { size: 18.0, hardness: 1.0, roundness: 0.2, angle: 0.0, spacing: 0.04, steady: 0.35, pressure_size: false, ..ROUND },
        &[("angle_dyn", TILT, 0.0), ("size_dyn", PRESS, 0.6)],
    ),
    (
        "Tilt shader",
        "A soft, flattened tip for blending: it grows and stretches the way the pen leans",
        Soft {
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
        &[("size_dyn", TILT, 0.35), ("angle_dyn", TILT, 0.0), ("flow_dyn", PRESS, PRESSURE_FLOW_MIN)],
    ),
];

/// A dynamic for `DYNAMICS`: what drives it, its lowest value, its curve, and whether it runs the other way.
const fn dy(src: u8, min: f32, curve: f32, reverse: bool) -> Dyn {
    Dyn { src, min, curve, jitter: 0.5, reverse }
}

/// Dynamics a built-in brush has on top of the pressure ones its `Soft` settings give, by name (QA-0267): the
/// tip turning with the line or the hand's speed, and the blending brushes, where a light touch lays no fresh paint
/// and picks up the most (Wetness reversed) while a hard press lays the brush colour.
const DYNAMICS: &[(&str, &[(Key, Dyn)])] = &[
    ("Speed ink", &[(key::SIZE_DYN, dy(PRESS | SPEED, 0.25, 1.0, false))]),
    ("Twist bristle", &[(key::ANGLE_DYN, dy(DIR | SPEED, 0.4, 1.0, false))]),
    ("Ribbon pen", &[(key::ANGLE_DYN, dy(DIR, 0.0, 1.0, false)), (key::SIZE_DYN, dy(PRESS, 0.5, 1.0, false))]),
    ("Blending brush", &[(key::WET_LOAD_DYN, dy(PRESS, 0.0, 1.6, false)), (key::WET_DYN, dy(PRESS, 0.1, 1.0, true))]),
    ("Watercolour blend", &[(key::WET_LOAD_DYN, dy(PRESS, 0.1, 1.3, false)), (key::WET_DYN, dy(PRESS, 0.3, 1.0, true))]),
    ("Mixer brush", &[(key::ANGLE_DYN, dy(DIR, 0.0, 1.0, false)), (key::WET_LOAD_DYN, dy(PRESS, 0.2, 1.0, false))]),
    // Existing paints, tuned so a light touch blends what is on the canvas instead of only laying thinner paint.
    ("Oil brush", &[(key::WET_LOAD_DYN, dy(PRESS, 0.25, 1.0, false))]),
    ("Watercolour", &[(key::WET_LOAD_DYN, dy(PRESS, 0.3, 1.0, false))]),
];

/// Textures for the Soft presets, so none of them is a plain round stamp where a real tool has tooth: name, tip (or
/// "" for the round tip), grain (or ""), grain depth in percent, and grain scale in percent.
const TEXTURES: &[(&str, &str, &str, f32, f32)] = &[
    ("Soft pencil", "Pencil", "Paper", 55.0, 100.0),
    ("Hard pencil", "Pencil", "Paper", 70.0, 80.0),
    ("Paint brush", "Dry bristle", "Canvas", 25.0, 120.0),
    ("Flat brush", "Dry bristle", "Canvas", 35.0, 120.0),
    ("Marker", "", "Noise", 12.0, 60.0),
    ("Chisel marker", "", "Noise", 12.0, 60.0),
    ("Tilt pencil", "Pencil", "Paper", 60.0, 100.0),
    ("Oil brush", "Dry bristle", "Canvas", 30.0, 140.0),
    ("Acrylic brush", "Dry bristle", "Linen", 25.0, 120.0),
    ("Gouache", "", "Paper", 20.0, 100.0),
    ("Watercolour", "", "Watercolour paper", 60.0, 100.0),
    ("Palette knife", "", "Rough", 30.0, 100.0),
    ("Twist bristle", "Dry bristle", "Canvas", 30.0, 120.0),
    ("Mixer brush", "Dry bristle", "Canvas", 25.0, 120.0),
    ("Watercolour blend", "", "Watercolour paper", 45.0, 100.0),
];

/// Extra textured brushes (group Textured): name, note, tip, grain, grain depth in percent, and the Soft settings.
const TEXTURED: [(&str, &str, &str, &str, f32, Soft); 5] = [
    (
        "Charcoal",
        "Smudgy, grainy black that catches the tooth of the paper",
        "Charcoal",
        "Charcoal paper",
        85.0,
        Soft { size: 34.0, hardness: 0.8, opacity: 0.9, flow: 0.55, spacing: 0.12, steady: 0.1, pressure_opacity: true, ..ROUND },
    ),
    (
        "Pastel",
        "Soft, broken colour that sits on the grain of the paper",
        "Pastel",
        "Rough",
        75.0,
        Soft { size: 30.0, hardness: 0.7, opacity: 0.9, flow: 0.6, spacing: 0.12, steady: 0.1, pressure_opacity: true, ..ROUND },
    ),
    (
        "Dry brush",
        "Streaky bristles that skip over the canvas",
        "Dry bristle",
        "Canvas",
        70.0,
        Soft { size: 36.0, hardness: 0.9, flow: 0.8, spacing: 0.06, steady: 0.2, ..ROUND },
    ),
    (
        "Sponge",
        "Dabs a porous, mottled texture",
        "Sponge",
        "Noise",
        40.0,
        Soft { size: 40.0, hardness: 0.9, flow: 0.9, spacing: 0.35, steady: 0.0, pressure_size: false, ..ROUND },
    ),
    (
        "Stipple",
        "Many small dots for shading by texture",
        "Stipple",
        "Stipple",
        60.0,
        Soft { size: 30.0, hardness: 1.0, flow: 1.0, spacing: 0.3, steady: 0.0, pressure_size: false, ..ROUND },
    ),
];

/// Painting brushes outside the Paint group that mix like paint (card 166); pencils, inks and markers stay Digital.
const PIGMENT: [&str; 2] = ["Airbrush", "Tilt shader"];

/// Wet brushes (QA-0165) and the realistic paint brushes (QA-0146): name, group, note, settings of the wet model, and
/// the round brush they start from. Smudge and Blur carry no paint of their own; Wet round carries its colour and
/// drags what it passes over. Paint-group entries mix like pigment by default (QA-0166).
struct Wet {
    name: &'static str,
    group: &'static str,
    note: &'static str,
    soft: Soft,
    set: &'static [(Key, f32)],
}
const WET: [Wet; 12] = [
    Wet {
        name: "Wet round",
        group: "Wet",
        note: "Carries its colour and drags what it passes over; runs out of paint",
        soft: Soft { size: 24.0, hardness: 0.7, flow: 0.6, spacing: 0.06, steady: 0.2, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 80.0), (key::WET_DRAG, 60.0), (key::MIXING, 1.0)],
    },
    Wet {
        name: "Oil brush",
        group: "Paint",
        note: "Thick, flat bristles: the paint drags and blends into what is wet under it",
        soft: Soft { size: 32.0, hardness: 0.75, flow: 0.5, roundness: 0.5, angle: 35.0, steady: 0.25, pressure_flow: true, ..ROUND },
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 90.0),
            (key::WET_DRAG, 50.0),
            (key::WET_DILUTION, 10.0),
            (key::IMPASTO, 45.0),
            (key::MIXING, 1.0),
        ],
    },
    Wet {
        name: "Blending brush",
        group: "Paint",
        note: "Press hard for solid colour, ease off to blend it into what is under it",
        soft: Soft { size: 26.0, hardness: 0.75, flow: 0.8, spacing: 0.06, steady: 0.2, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 100.0), (key::WET_DRAG, 55.0), (key::WET_ENDLESS, 1.0), (key::MIXING, 1.0)],
    },
    Wet {
        name: "Mixer brush",
        group: "Paint",
        note: "Flat bristles that turn with the line and mix their paint with the canvas; a light touch mixes more",
        soft: Soft { size: 34.0, hardness: 0.8, flow: 0.7, roundness: 0.45, angle: 90.0, steady: 0.2, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 70.0), (key::WET_DRAG, 50.0), (key::WET_DILUTION, 10.0), (key::MIXING, 1.0)],
    },
    Wet {
        name: "Acrylic brush",
        group: "Paint",
        note: "Flat, quick-drying paint: opaque strokes that barely blend",
        soft: Soft { size: 26.0, hardness: 0.85, flow: 0.8, roundness: 0.6, angle: 40.0, steady: 0.2, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 100.0), (key::WET_DRAG, 15.0), (key::MIXING, 1.0)],
    },
    Wet {
        name: "Gouache",
        group: "Paint",
        note: "Opaque matte paint: each stroke covers what is under it and does not drag",
        soft: Soft { size: 22.0, hardness: 0.9, flow: 0.9, steady: 0.25, pressure_flow: true, ..ROUND },
        set: &[],
    },
    Wet {
        name: "Watercolour",
        group: "Wet",
        note: "Thin, see-through wash that spreads and mixes into the paper around it",
        soft: Soft { size: 40.0, hardness: 0.25, opacity: 0.6, flow: 0.35, spacing: 0.05, steady: 0.15, pressure_flow: true, ..ROUND },
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 70.0),
            (key::WET_DRAG, 70.0),
            (key::WET_DILUTION, 60.0),
            (key::BLEED, 40.0),
            (key::GRANULATE, 35.0),
            (key::MIXING, 1.0),
        ],
    },
    Wet {
        name: "Watercolour blend",
        group: "Wet",
        note: "See-through wash with pooled edges: press to lay colour, ease off to blend it out",
        soft: Soft { size: 36.0, hardness: 0.4, opacity: 0.75, flow: 0.5, spacing: 0.05, steady: 0.15, ..ROUND },
        set: &[
            (key::WET_ON, 1.0),
            (key::WET_LOAD, 80.0),
            (key::WET_DRAG, 65.0),
            (key::WET_DILUTION, 35.0),
            (key::WET_ENDLESS, 1.0),
            (key::WC_ON, 1.0),
            (key::MIXING, 1.0),
        ],
    },
    Wet {
        name: "Blender",
        group: "Wet",
        note: "Soft, empty brush that blends the paint on the canvas, like a blending brush in real oils",
        soft: Soft { size: 30.0, hardness: 0.4, opacity: 0.6, flow: 0.5, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 0.0), (key::WET_DRAG, 70.0), (key::WET_BLUR, 30.0), (key::MIXING, 1.0)],
    },
    Wet {
        name: "Palette knife",
        group: "Wet",
        note: "A flat blade that lays a slab of paint and drags it in one wide stroke",
        soft: Soft { size: 36.0, hardness: 1.0, roundness: 0.12, angle: 0.0, spacing: 0.04, steady: 0.3, pressure_size: false, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 100.0), (key::WET_DRAG, 80.0), (key::IMPASTO, 70.0), (key::MIXING, 1.0)],
    },
    Wet {
        name: "Smudge",
        group: "Wet",
        note: "Drags colour along the stroke, like a finger in wet paint",
        soft: Soft { size: 24.0, hardness: 0.3, opacity: 0.5, flow: 0.6, spacing: 0.06, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 0.0), (key::WET_DRAG, 65.0)],
    },
    Wet {
        name: "Blur",
        group: "Wet",
        note: "Softens what the brush passes over",
        soft: Soft { size: 24.0, hardness: 0.3, opacity: 0.6, flow: 0.6, spacing: 0.06, steady: 0.1, pressure_size: false, ..ROUND },
        set: &[(key::WET_ON, 1.0), (key::WET_LOAD, 0.0), (key::WET_DRAG, 0.0), (key::WET_BLUR, 100.0)],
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

/// The pattern and copy brushes: name, note, "Paints with" value and tip. A copy brush's preview is a plain
/// stroke, since it has no picture to copy there.
const PIPELINES: [(&str, &str, f32, Soft); 3] = [
    (
        "Dither",
        "Mixes the brush and second colour in a pattern",
        1.0,
        Soft { size: 12.0, hardness: 1.0, flow: 1.0, spacing: 0.1, pressure_size: false, ..ROUND },
    ),
    (
        "Clone stamp",
        "Paints a copy of another part: Ctrl+click sets the source",
        2.0,
        Soft { size: 24.0, hardness: 0.5, flow: 1.0, spacing: 0.08, ..ROUND },
    ),
    (
        "Healing brush",
        "Copies texture and matches the colour around it: Ctrl+click sets the source",
        3.0,
        Soft { size: 24.0, hardness: 0.5, flow: 1.0, spacing: 0.08, ..ROUND },
    ),
];

/// Paint's old Spray tool as a brush: each stamp scatters small dabs around the tip (the engine's spray setting).
fn spray_brush() -> Brush {
    let soft = Soft { size: 40.0, hardness: 1.0, flow: 1.0, spacing: 0.25, steady: 0.1, pressure_size: false, ..ROUND };
    let mut b = soft.brush("Spray");
    for (id, v) in [(key::SPRAY_ON, 1.0), (key::SPRAY_SIZE, 8.0), (key::SPRAY_DENSITY, 12.0), (key::SPRAY_DEV, 50.0)] {
        b.vals.set(id, v);
    }
    b.group = "Airbrush and markers".into();
    b.note = "Small dabs sprayed around the tip: the old Spray tool".into();
    b
}

/// A built-in brush's id: fixed, so Paint knows it again in a saved canvas and its preview is drawn once.
fn builtin_uuid(name: &str) -> String {
    format!("kiln-builtin-{}", name.to_lowercase().replace(' ', "-"))
}

/// Every built-in brush: Paint's, the tilt samples, then the Brushes module's starting brushes under "Textured".
pub fn builtins() -> &'static [Brush] {
    static ALL: std::sync::OnceLock<Vec<Brush>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let paint = PRESETS.iter().map(|p| {
            let mut b = p.brush.brush(p.name);
            b.group = p.group.into();
            b.note = p.note.into();
            b
        });
        let tilt = TILT_PRESETS.iter().map(|(name, note, soft, dyns)| {
            let mut b = soft.brush(name);
            for &(id, src, min) in dyns.iter() {
                b.vals.d.insert(id.into(), Dyn { src, min, curve: 1.0, ..Dyn::default() });
            }
            b.group = "Tilt".into();
            b.note = (*note).into();
            b
        });
        let more = model::PRESETS.iter().map(|&n| {
            let mut b = model::preset(n);
            b.group = "Textured".into();
            b.note = "A starting brush from the Brushes module".into();
            b
        });
        let wet = WET.iter().map(|w| {
            let mut b = w.soft.brush(w.name);
            for &(id, v) in w.set {
                b.vals.set(id, v);
            }
            b.group = w.group.into();
            b.note = w.note.into();
            b
        });
        let grainy = TEXTURED.iter().map(|&(name, note, tip, grain, depth, soft)| {
            let mut b = soft.brush(name);
            b.group = "Textured".into();
            b.note = note.into();
            b.pics[0].builtin = tip.into();
            b.pics[1].builtin = grain.into();
            b.vals.set(key::TIP_KIND, 0.0);
            b.vals.set(key::GRAIN_ON, 1.0);
            b.vals.set(key::GRAIN_DEPTH, depth);
            b
        });
        paint
            .chain(tilt)
            .chain(wet)
            .chain(std::iter::once(spray_brush()))
            .chain(PIPELINES.iter().map(|&(name, note, paints, soft)| {
                let mut b = soft.brush(name);
                b.vals.set(key::PAINTS, paints);
                b.group = "Pattern and copy".into();
                b.note = note.into();
                b
            }))
            .chain(grainy)
            .chain(more)
            .map(|mut b| {
                if let Some(&(_, tip, grain, depth, scale)) = TEXTURES.iter().find(|t| t.0 == b.name) {
                    if !tip.is_empty() {
                        b.pics[0].builtin = tip.into();
                        b.vals.set(key::TIP_KIND, 0.0);
                    }
                    if !grain.is_empty() {
                        b.pics[1].builtin = grain.into();
                        b.vals.set(key::GRAIN_ON, 1.0);
                        b.vals.set(key::GRAIN_DEPTH, depth);
                        b.vals.set(key::GRAIN_SCALE, scale);
                    }
                }
                if let Some((_, dyns)) = DYNAMICS.iter().find(|d| d.0 == b.name) {
                    for &(id, d) in dyns.iter() {
                        b.vals.d.insert(id.0.into(), d);
                    }
                }
                if b.group == "Paint" || PIGMENT.contains(&b.name.as_str()) {
                    b.vals.set(key::MIXING, 1.0);
                }
                b.uuid = builtin_uuid(&b.name);
                b.author = "Kiln".into();
                b
            })
            .collect()
    })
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
