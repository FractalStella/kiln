//! The brushes that Kiln comes with, in packs. Wiggly is Kiln's own: lines that keep shaking. Each of the others is for people
//! who know a certain painting program, with brushes that act and look like that program's own. Every brush is written here
//! with Kiln's settings, tips and textures; nothing is taken from those programs. `Make` is how a pack writes a brush: a round
//! or picture tip, then only what differs.
//!
//! Every pack mixes colours like light, as those programs do, except the brushes of Comic that are made to mix like paint.

use std::sync::LazyLock;

use crate::brush::{Brush, GRAIN, Picture, SECOND_TIP, TIP};
use crate::settings::{DIR, Follow, Key, PRESS, RAND, SENSORS, SPEED, TILT, key};
use crate::stroke::Paints;

mod art_studio;
mod classic;
mod comic;
mod manga;
mod soft_painting;
mod tools;
mod wiggly;

/// A pack as it is listed.
pub struct Pack {
    /// `Brush::pack` holds it, and it is in the ids of its brushes: `kiln-<id>-<name>`. Never changes.
    pub id: &'static str,
    pub name: &'static str,
    brushes: fn() -> Vec<Make>,
}

/// The packs, in order.
pub const PACKS: [Pack; 6] = [
    Pack { id: "comic", name: "Comic", brushes: comic::brushes },
    Pack { id: "classic", name: "Classic", brushes: classic::brushes },
    Pack { id: "soft-painting", name: "Soft painting", brushes: soft_painting::brushes },
    Pack { id: "manga", name: "Manga", brushes: manga::brushes },
    Pack { id: "art-studio", name: "Art studio", brushes: art_studio::brushes },
    Pack { id: "wiggly", name: "Wiggly", brushes: wiggly::brushes },
];

/// The name of a pack. Empty for a brush of no pack.
pub fn name_of(id: &str) -> &'static str {
    PACKS.iter().find(|pack| pack.id == id).map_or("", |pack| pack.name)
}

/// Every brush that Kiln comes with: the packs, then its own tools.
pub fn all() -> &'static [Brush] {
    static ALL: LazyLock<Vec<Brush>> = LazyLock::new(|| {
        let packs = PACKS.iter().flat_map(|pack| (pack.brushes)().into_iter().map(|brush| brush.done(pack.id)));
        packs.chain(tools::brushes()).collect()
    });
    &ALL
}

/// The brush of Kiln's with this id.
pub fn find(id: &str) -> Option<&'static Brush> {
    all().iter().find(|brush| brush.id == id)
}

/// The brushes that are tools of their own, and so are offered first.
pub const SMUDGE: &str = "kiln-tool-smudge";
pub const BLUR: &str = "kiln-tool-blur";
pub const SPRAY: &str = "kiln-tool-spray";
pub const DITHER: &str = "kiln-tool-dither";
pub const CLONE: &str = "kiln-tool-clone-stamp";
pub const HEAL: &str = "kiln-tool-healing-brush";

/// The id of [`usual`].
pub const USUAL: &str = "kiln-classic-hard-round-size";

/// The brush to start with: a plain round one whose width follows pressure.
pub fn usual() -> &'static Brush {
    find(USUAL).unwrap_or(&all()[0])
}

/// The kinds of brush, in the order they are listed.
pub const GROUPS: [&str; 11] = [SKETCH, INK, PAINT, WET, WATER, CHALK, AIR, MARKER, LEAN, EFFECT, COPY];

/// The groups that brushes are listed under.
const SKETCH: &str = "Sketch";
const INK: &str = "Ink";
const PAINT: &str = "Paint";
const WET: &str = "Wet and blend";
const WATER: &str = "Watercolour";
const CHALK: &str = "Chalk and charcoal";
const AIR: &str = "Airbrush";
const MARKER: &str = "Markers and nibs";
/// Named for the pen and not for a kind of brush, so that the brushes for a pen that leans are found in one place.
const LEAN: &str = "Tilt";
const EFFECT: &str = "Texture and effects";
const COPY: &str = "Pattern and copy";

// Places in the lists of texture modes, second-tip modes and blend modes (`settings::TABLE`).
const TEX_MULTIPLY: f32 = 0.0;
/// Places in the lists of ways to blend (`settings/table.rs`).
const TEX_SUBTRACT: f32 = 1.0;
const DUAL_MULTIPLY: f32 = 0.0;
const BLEND_MULTIPLY: f32 = 2.0;
const BLEND_BURN: f32 = 3.0;
const BLEND_LIGHTEN: f32 = 5.0;
const BLEND_DODGE: f32 = 7.0;
const BLEND_ADD: f32 = 8.0;
const BLEND_OVERLAY: f32 = 9.0;
const BLEND_COLOUR: f32 = 15.0;

/// How a setting follows the pen: what drives it, its lowest value, its curve, and whether it runs the other way.
const fn dy(inputs: u32, min: f32, curve: f32, reverse: bool) -> Follow {
    Follow { inputs, min, curve, jitter: 0.5, reverse, mix: 0, own: [0.0; SENSORS] }
}
/// Rises with pressure from `min`; a curve above 1 stays low longer under a light touch.
const fn press(min: f32, curve: f32) -> Follow {
    dy(PRESS, min, curve, false)
}
/// Falls with pressure, down to `min`: most under a light touch.
const fn light(min: f32, curve: f32) -> Follow {
    dy(PRESS, min, curve, true)
}
/// Rises as the pen leans over.
const fn lean(min: f32, curve: f32) -> Follow {
    dy(TILT, min, curve, false)
}
/// Falls as the pen speeds up, down to `min`.
const fn slow(min: f32, curve: f32) -> Follow {
    dy(SPEED, min, curve, false)
}
/// Each stamp differs by up to `jitter`.
const fn random(jitter: f32) -> Follow {
    Follow { jitter, ..dy(RAND, 0.0, 1.0, false) }
}
/// Pressure from `min`, and each stamp differs by up to `jitter` from that.
const fn press_random(min: f32, curve: f32, jitter: f32) -> Follow {
    Follow { jitter, ..dy(PRESS | RAND, min, curve, false) }
}
/// Pressure from `min`, thinned a little by a quick hand.
const fn press_speed(min: f32, curve: f32) -> Follow {
    let mut d = dy(PRESS | SPEED, min, curve, false);
    // Speed on a flatter curve of its own, so the width does not flutter with every change of pace.
    d.own[SPEED.trailing_zeros() as usize] = 0.35;
    d
}

/// The share of its size that a brush has under the lightest touch.
const NARROWEST: f32 = 0.2;

/// A brush being written.
struct Make(Brush);

/// A round brush `size` pixels wide with a `hardness` % hard edge. Pressure changes nothing until the brush says so.
fn round(name: &str, group: &str, size: f32, hardness: f32) -> Make {
    let mut b = Brush { name: name.into(), group: group.into(), author: "Kiln".into(), ..Brush::default() };
    for id in [key::SIZE_BY, key::OPACITY_BY, key::FLOW_BY] {
        b.values.set_follow(id, dy(0, 0.2, 1.0, false));
    }
    Make(b).set(key::TIP_KIND, 1.0).set(key::SIZE, size).set(key::HARDNESS, hardness).set(key::SPACING, 8.0).set(key::STEADY, 15.0)
}

/// A brush that stamps the picture `tip`, `size` pixels wide.
fn stamp(name: &str, group: &str, tip: &str, size: f32) -> Make {
    round(name, group, size, 100.0).tip(tip)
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
    /// Changes a setting.
    fn set(mut self, id: Key, v: f32) -> Make {
        self.0.values.set(id, v);
        self
    }
    /// Turns a switch on.
    fn on(self, id: Key) -> Make {
        self.set(id, 1.0)
    }
    /// Turns a switch off.
    fn off(self, id: Key) -> Make {
        self.set(id, 0.0)
    }
    /// Lets a setting follow something.
    fn by(mut self, id: Key, d: Follow) -> Make {
        self.0.values.set_follow(id, d);
        self
    }
    /// Stamps a picture instead of a round tip.
    fn tip(mut self, tip: &str) -> Make {
        self.0.pictures[TIP] = Picture::of(tip);
        self.set(key::TIP_KIND, 0.0)
    }
    /// What the brush is for, in one line.
    fn note(mut self, note: &str) -> Make {
        self.0.note = note.into();
        self
    }
    /// Pressure sets the size.
    fn sized(self, min: f32, curve: f32) -> Make {
        self.by(key::SIZE_BY, press(min, curve))
    }
    /// An airbrush: a light press sprays narrower,.
    fn narrows(self) -> Make {
        self.sized(NARROWEST, 1.0)
    }
    /// Pressure sets how much the whole stroke covers.
    fn fades(self, min: f32, curve: f32) -> Make {
        self.by(key::OPACITY_BY, press(min, curve))
    }
    /// Pressure sets how much each stamp lays, so paint builds up.
    fn thins(self, min: f32, curve: f32) -> Make {
        self.by(key::FLOW_BY, press(min, curve))
    }
    /// The space between stamps, in percent of the size.
    fn spacing(self, v: f32) -> Make {
        self.set(key::SPACING, v)
    }
    /// How much each stamp lays, in percent.
    fn flow(self, v: f32) -> Make {
        self.set(key::FLOW, v)
    }
    /// The most the stroke covers, in percent.
    fn opacity(self, v: f32) -> Make {
        self.set(key::OPACITY, v)
    }
    /// How strongly a shaky line is steadied.
    fn steady(self, v: f32) -> Make {
        self.set(key::STEADY, v)
    }
    /// A tip squashed to `roundness` % and turned to `angle` degrees.
    fn flat(self, roundness: f32, angle: f32) -> Make {
        self.set(key::ROUNDNESS, roundness).set(key::ANGLE, angle)
    }
    /// The tip turns with the line.
    fn follow(self) -> Make {
        self.by(key::ANGLE_BY, dy(DIR, 0.0, 1.0, false))
    }
    /// Every stamp is turned at random, so a picture tip never repeats itself along the line.
    fn turned(self) -> Make {
        self.by(key::ANGLE_BY, random(1.0))
    }
    /// A paper or cloth texture, `depth` % strong and `scale` % big.
    fn grain(mut self, name: &str, depth: f32, scale: f32, mode: f32) -> Make {
        self.0.pictures[GRAIN] = Picture::of(name);
        self.on(key::GRAIN_ON).set(key::GRAIN_DEPTH, depth).set(key::GRAIN_SCALE, scale).set(key::GRAIN_BLEND, mode)
    }
    /// The texture shows most under a light touch and fills in under a hard one, down to `min` of its depth.
    fn tooth(self, min: f32, curve: f32) -> Make {
        self.by(key::GRAIN_DEPTH_BY, light(min, curve))
    }
    /// A second tip cuts into the first.
    fn dual(mut self, tip: &str, size: f32, spacing: f32, scatter: f32, mode: f32) -> Make {
        self.0.pictures[SECOND_TIP] = Picture::of(tip);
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
        self.by(key::WET_LOAD_BY, press(min, curve)).by(key::WET_BY, light(0.03, 1.0))
    }
    /// A bundle of `count` hairs, each `width` % of the tip wide.
    fn hairs(self, count: f32, width: f32, uneven: f32) -> Make {
        self.on(key::BRISTLES_ON).set(key::BRISTLE_COUNT, count).set(key::BRISTLE_SIZE, width).set(key::BRISTLE_UNEVEN, uneven)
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
        self.on(key::POOL_ON).set(key::POOL_RANGE, range).set(key::POOL_CLEAR, clear).set(key::POOL_DARK, dark).set(key::POOL_BLUR, 0.0)
    }
    /// How far the stamps are thrown from the line.
    fn scatter(self, v: f32) -> Make {
        self.set(key::SCATTER, v)
    }
    /// The line keeps shaking, `amount` pixels far in waves of `size` pixels.
    fn wiggles(self, amount: f32, size: f32) -> Make {
        self.set(key::SHAKE, amount).set(key::SHAKE_WAVE, size)
    }
    /// Colour that varies from stamp to stamp.
    fn varied(self, hue: f32, sat: f32, bri: f32) -> Make {
        self.set(key::HUE_JITTER, hue).set(key::SATURATION_JITTER, sat).set(key::BRIGHTNESS_JITTER, bri)
    }
    /// Drags the picture along instead of laying paint.
    fn smears(self, amount: f32, soften: f32) -> Make {
        self.set(key::SMEAR, amount).set(key::WET_BLUR, soften)
    }
    /// What it lays instead of its colour.
    fn paints(self, what: Paints) -> Make {
        self.set(key::PAINTS, f32::from(what as u8))
    }
    /// Lays a filter instead of paint (its place in the list of `settings::TABLE`).
    fn filters(self, kind: f32, amount: f32) -> Make {
        self.paints(Paints::Filter).set(key::FILTER_KIND, kind).set(key::FILTER_AMOUNT, amount)
    }
    /// Pushes the picture about (see `deform.rs`).
    fn deforms(self, how: usize, amount: f32) -> Make {
        self.set(key::DEFORM, how as f32).set(key::DEFORM_AMOUNT, amount)
    }
    /// Which engine draws it (`engines.rs`).
    fn engine(self, which: usize) -> Make {
        self.set(key::ENGINE, which as f32)
    }
    /// Each stamp is a spray of `count` particles, each `size` % of the brush.
    fn sprays(self, count: f32, size: f32, spread: f32) -> Make {
        self.on(key::SPRAY_ON).set(key::SPRAY_DENSITY, count).set(key::SPRAY_SIZE, size).set(key::SPRAY_SPREAD, spread)
    }

    /// The brush, as one of this pack.
    fn done(self, pack: &str) -> Brush {
        Brush { id: format!("kiln-{pack}-{}", self.0.name.to_lowercase().replace([' ', '/'], "-")), pack: pack.into(), ..self.0 }
    }
}
