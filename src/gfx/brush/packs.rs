//! The brush packs Kiln comes with. Wiggly is Kiln's own: lines that keep shaking (QA-0295). Each of the others is for a
//! painting program people know, with brushes that act and look like that
//! program's own defaults (owner, 2026-12-28). Every brush is written here with Kiln's settings, tips and grains; nothing
//! is taken from those programs. `Make` is how a pack writes a brush: a round or picture tip, then only what differs.
//!
//! Every pack mixes colours digitally, as those programs do, except the Clip Studio brushes that its version 2 mixes
//! perceptually: they use Kiln's Pigment mixing.
use super::model::Brush;
use super::settings::{DIR, Dyn, Key, PRESS, RAND, SPEED, TILT, key};

mod clip_studio;
pub mod first;
mod krita;
mod medibang;
mod photoshop;
mod sai;
mod wiggly;

/// A pack as the Brushes panel lists it.
pub struct Pack {
    /// The program its brushes are like, or what they do. `Brush::pack` holds it, and it starts their ids: `kiln-<id>-<name>`.
    pub id: &'static str,
    /// What the interface calls it: never another program's name (docs/design.md).
    pub name: &'static str,
    brushes: fn() -> Vec<Make>,
}

pub const PACKS: &[Pack] = &[
    Pack { id: "clip-studio", name: "Comic", brushes: clip_studio::brushes },
    Pack { id: "photoshop", name: "Classic", brushes: photoshop::brushes },
    Pack { id: "sai", name: "Soft painting", brushes: sai::brushes },
    Pack { id: "medibang", name: "Manga", brushes: medibang::brushes },
    Pack { id: "krita", name: "Art studio", brushes: krita::brushes },
    Pack { id: "wiggly", name: "Wiggly", brushes: wiggly::brushes },
];

/// What the interface calls pack `id`; empty for a brush of no pack.
pub fn name_of(id: &str) -> &'static str {
    PACKS.iter().find(|p| p.id == id).map_or("", |p| p.name)
}

/// Every brush of every pack, in order.
pub fn all() -> Vec<Brush> {
    PACKS.iter().flat_map(|p| (p.brushes)().into_iter().map(|m| m.done(p))).collect()
}

// The kinds of brush, as `kiln::GROUPS` lists them.
const SKETCH: &str = "Sketch";
const INK: &str = "Ink";
const PAINT: &str = "Paint";
const WET: &str = "Wet and blend";
const WATER: &str = "Watercolour";
const CHALK: &str = "Chalk and charcoal";
const AIR: &str = "Airbrush";
const MARKER: &str = "Markers and nibs";
const LEAN: &str = "Tilt";
const EFFECT: &str = "Texture and effects";

// Texture modes (`settings::TEX_BLENDS`), second-tip modes and blend modes (`settings::BLENDS`) by name.
const TEX_MULTIPLY: f32 = 0.0;
const TEX_SUBTRACT: f32 = 1.0;
const DUAL_MULTIPLY: f32 = 0.0;
const BLEND_MULTIPLY: f32 = 2.0;
const BLEND_BURN: f32 = 3.0;
const BLEND_LIGHTEN: f32 = 5.0;
const BLEND_DODGE: f32 = 7.0;
const BLEND_ADD: f32 = 8.0;
const BLEND_OVERLAY: f32 = 9.0;
const BLEND_COLOUR: f32 = 15.0;

/// A dynamic: what drives it, its lowest value, its curve, and whether it runs the other way.
const fn dy(src: u32, min: f32, curve: f32, reverse: bool) -> Dyn {
    Dyn { src, min, curve, jitter: 0.5, reverse, mix: 0, own: [0.0; super::settings::SENSORS] }
}
/// Rises with pressure from `min`; a curve above 1 stays low longer under a light touch.
const fn press(min: f32, curve: f32) -> Dyn {
    dy(PRESS, min, curve, false)
}
/// Falls with pressure, down to `min`: most under a light touch.
const fn light(min: f32, curve: f32) -> Dyn {
    dy(PRESS, min, curve, true)
}
/// Rises as the pen leans over.
const fn lean(min: f32, curve: f32) -> Dyn {
    dy(TILT, min, curve, false)
}
/// Falls as the pen speeds up, down to `min`.
const fn slow(min: f32, curve: f32) -> Dyn {
    dy(SPEED, min, curve, false)
}
/// Each stamp differs by up to `jitter`.
const fn random(jitter: f32) -> Dyn {
    Dyn { jitter, ..dy(RAND, 0.0, 1.0, false) }
}
/// Pressure from `min`, and each stamp differs by up to `jitter` from that.
const fn press_random(min: f32, curve: f32, jitter: f32) -> Dyn {
    Dyn { jitter, ..dy(PRESS | RAND, min, curve, false) }
}
/// Pressure from `min`, thinned a little by a quick hand.
const fn press_speed(min: f32, curve: f32) -> Dyn {
    let mut d = dy(PRESS | SPEED, min, curve, false);
    // Speed on a flatter curve of its own, so the width does not flutter with every change of pace.
    d.own[SPEED.trailing_zeros() as usize] = 0.35;
    d
}

/// A pack brush being written.
struct Make(Brush);

/// A round brush `size` pixels wide with a `hardness` % hard edge. Pressure changes nothing until the brush says so.
fn round(name: &str, group: &str, size: f32, hardness: f32) -> Make {
    let mut b = Brush { name: name.into(), group: group.into(), author: "Kiln".into(), ..Brush::default() };
    for d in ["size_dyn", "opacity_dyn", "flow_dyn"] {
        b.vals.d.insert(d.into(), dy(0, 0.2, 1.0, false));
    }
    Make(b).set(key::TIP_KIND, 1.0).set(key::SIZE, size).set(key::HARDNESS, hardness).set(key::SPACING, 8.0).set(key::STABILIZE, 15.0)
}

/// A brush that stamps the picture `tip`, `size` pixels wide.
fn stamp(name: &str, group: &str, tip: &str, size: f32) -> Make {
    let mut m = round(name, group, size, 100.0).set(key::TIP_KIND, 0.0);
    m.0.pics[0].builtin = tip.into();
    m
}

/// One hard pixel, for pixel art.
fn pixel(name: &str, group: &str) -> Make {
    round(name, group, 1.0, 100.0).spacing(10.0).set(key::SHARPNESS, 20.0).steady(0.0)
}

/// Softens the picture, hardly moving it.
fn blur(name: &str, size: f32) -> Make {
    round(name, WET, size, 20.0).spacing(5.0).smears(30.0, 85.0).thins(0.1, 1.0)
}

/// Drags the picture along like a finger.
fn smudge(name: &str, size: f32) -> Make {
    round(name, WET, size, 62.0).spacing(5.0).smears(95.0, 10.0).thins(0.15, 1.0)
}

impl Make {
    fn set(mut self, id: Key, v: f32) -> Make {
        self.0.vals.set(id, v);
        self
    }
    fn on(self, id: Key) -> Make {
        self.set(id, 1.0)
    }
    fn off(self, id: Key) -> Make {
        self.set(id, 0.0)
    }
    fn by(mut self, id: Key, d: Dyn) -> Make {
        self.0.vals.d.insert(id.0.into(), d);
        self
    }
    /// What the brush is for, in one line.
    fn note(mut self, note: &str) -> Make {
        self.0.note = note.into();
        self
    }
    /// Pressure sets the size.
    fn sized(self, min: f32, curve: f32) -> Make {
        self.by(key::SIZE_DYN, press(min, curve))
    }
    /// An airbrush: a light press sprays narrower, as the Kiln pack's brushes do (QA-0292).
    fn narrows(self) -> Make {
        self.sized(super::kiln::PRESSURE_SIZE_MIN, 1.0)
    }
    /// Pressure sets how much the whole stroke covers.
    fn fades(self, min: f32, curve: f32) -> Make {
        self.by(key::OPACITY_DYN, press(min, curve))
    }
    /// Pressure sets how much each stamp lays, so paint builds up.
    fn thins(self, min: f32, curve: f32) -> Make {
        self.by(key::FLOW_DYN, press(min, curve))
    }
    fn spacing(self, v: f32) -> Make {
        self.set(key::SPACING, v)
    }
    fn flow(self, v: f32) -> Make {
        self.set(key::FLOW, v)
    }
    fn opacity(self, v: f32) -> Make {
        self.set(key::OPACITY, v)
    }
    fn steady(self, v: f32) -> Make {
        self.set(key::STABILIZE, v)
    }
    /// A tip squashed to `roundness` % and turned to `angle` degrees.
    fn flat(self, roundness: f32, angle: f32) -> Make {
        self.set(key::ROUNDNESS, roundness).set(key::ANGLE, angle)
    }
    /// The tip turns with the line.
    fn follow(self) -> Make {
        self.by(key::ANGLE_DYN, dy(DIR, 0.0, 1.0, false))
    }
    /// Every stamp is turned at random, so a picture tip never repeats itself along the line.
    fn turned(self) -> Make {
        self.by(key::ANGLE_DYN, random(1.0))
    }
    /// A paper or cloth texture, `depth` % strong and `scale` % big.
    fn grain(mut self, name: &str, depth: f32, scale: f32, mode: f32) -> Make {
        self.0.pics[1].builtin = name.into();
        self.on(key::GRAIN_ON).set(key::GRAIN_DEPTH, depth).set(key::GRAIN_SCALE, scale).set(key::GRAIN_BLEND, mode)
    }
    /// The texture shows most under a light touch and fills in under a hard one, down to `min` of its depth.
    fn tooth(self, min: f32, curve: f32) -> Make {
        self.by(key::GRAIN_DEPTH_DYN, light(min, curve))
    }
    /// A second tip cuts into the first.
    fn dual(mut self, tip: &str, size: f32, spacing: f32, scatter: f32, mode: f32) -> Make {
        self.0.pics[2].builtin = tip.into();
        self.on(key::DUAL_ON)
            .set(key::DUAL_SIZE, size)
            .set(key::DUAL_SPACING, spacing)
            .set(key::DUAL_SCATTER, scatter)
            .set(key::DUAL_BLEND, mode)
    }
    /// Wet paint that never runs out: `load` % of the brush's own paint, keeping what it carries for `drag` %.
    fn wet(self, load: f32, drag: f32) -> Make {
        self.on(key::WET_ON).on(key::WET_ENDLESS).set(key::WET_LOAD, load).set(key::WET_DRAG, drag)
    }
    /// A hard press lays the brush colour, a light touch only blends (from `min` of the paint).
    fn blends_light(self, min: f32, curve: f32) -> Make {
        self.by(key::WET_LOAD_DYN, press(min, curve)).by(key::WET_DYN, light(0.03, 1.0))
    }
    /// A bundle of `count` hairs, each `width` % of the tip wide.
    fn hairs(self, count: f32, width: f32, uneven: f32) -> Make {
        self.on(key::BRISTLES_ON).set(key::BRISTLE_COUNT, count).set(key::BRISTLE_SIZE, width).set(key::BRISTLE_JIT, uneven)
    }
    /// Mixes like paint rather than like light.
    fn pigment(self) -> Make {
        self.set(key::MIXING, 1.0)
    }
    /// The hairs run out of paint along the stroke.
    fn dries(self, v: f32) -> Make {
        self.set(key::BRISTLE_DRY, v)
    }
    /// A pooled watercolour edge `range` pixels wide that clears the middle by `clear` % and darkens by `dark` %.
    fn pooled(self, range: f32, clear: f32, dark: f32) -> Make {
        self.on(key::WC_ON).set(key::WC_RANGE, range).set(key::WC_OPACITY, clear).set(key::WC_DARK, dark).set(key::WC_BLUR, 0.0)
    }
    fn scatter(self, v: f32) -> Make {
        self.set(key::SCATTER, v)
    }
    /// The line keeps shaking, `amount` pixels far in waves of `size` pixels.
    fn wiggles(self, amount: f32, size: f32) -> Make {
        self.set(key::WIGGLE, amount).set(key::WIGGLE_SIZE, size)
    }
    /// Colour that varies from stamp to stamp.
    fn varied(self, hue: f32, sat: f32, bri: f32) -> Make {
        self.set(key::HUE_JIT, hue).set(key::SAT_JIT, sat).set(key::BRI_JIT, bri)
    }
    /// Drags the picture along instead of laying paint.
    fn smears(self, amount: f32, soften: f32) -> Make {
        self.set(key::SMEAR, amount).set(key::WET_BLUR, soften)
    }
    /// Lays a filter instead of paint (`engines::FILTER_NAMES`).
    fn filters(self, kind: f32, amount: f32) -> Make {
        self.set(key::PAINTS, super::engines::PAINTS_FILTER as f32).set(key::FILTER_KIND, kind).set(key::FILTER_AMOUNT, amount)
    }
    /// Pushes the picture about (`engines::DEFORMS`).
    fn deforms(self, how: usize, amount: f32) -> Make {
        self.set(key::DEFORM, how as f32).set(key::DEFORM_AMOUNT, amount)
    }
    fn engine(self, which: usize) -> Make {
        self.set(key::ENGINE, which as f32)
    }
    /// Each stamp is a spray of `count` particles, each `size` % of the brush.
    fn sprays(self, count: f32, size: f32, spread: f32) -> Make {
        self.on(key::SPRAY_ON).set(key::SPRAY_DENSITY, count).set(key::SPRAY_SIZE, size).set(key::SPRAY_DEV, spread)
    }

    fn done(self, pack: &Pack) -> Brush {
        let mut b = self.0;
        b.pack = pack.id.into();
        b.uuid = format!("kiln-{}-{}", pack.id, b.name.to_lowercase().replace([' ', '/'], "-"));
        b
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/packs/tests.rs"]
mod tests;
