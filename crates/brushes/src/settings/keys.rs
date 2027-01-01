//! Typed names of the brush settings. Every id in `TABLE` has a constant here (a test checks both ways), so a typo is a
//! compile error and not a setting that silently shows nothing.

use std::ops::Deref;

/// A setting's id, as stored in `.kbrush` files and `TABLE`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Key(pub &'static str);

impl Deref for Key {
    type Target = str;
    fn deref(&self) -> &str {
        self.0
    }
}
impl AsRef<str> for Key {
    fn as_ref(&self) -> &str {
        self.0
    }
}
impl From<Key> for String {
    fn from(k: Key) -> String {
        k.0.to_string()
    }
}
impl PartialEq<&str> for Key {
    fn eq(&self, o: &&str) -> bool {
        self.0 == *o
    }
}
impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// Every setting id.
pub mod key {
    use super::Key;
    pub const ANGLE: Key = Key("angle");
    pub const ANGLE_BY: Key = Key("angle_by");
    pub const ANGLE_FAN: Key = Key("angle_fan");
    pub const ANGLE_LOCK: Key = Key("angle_lock");
    pub const BLEED: Key = Key("bleed");
    pub const BLEND: Key = Key("blend");
    pub const BRISTLES_ON: Key = Key("bristles_on");
    pub const BRISTLE_COUNT: Key = Key("bristle_count");
    pub const BRISTLE_DRY: Key = Key("bristle_dry");
    pub const BRISTLE_UNEVEN: Key = Key("bristle_uneven");
    pub const BRISTLE_SIZE: Key = Key("bristle_size");
    pub const BRISTLE_FADES: Key = Key("bristle_fades");
    pub const BRISTLE_GREYS: Key = Key("bristle_greys");
    pub const BRISTLE_PICKUP: Key = Key("bristle_pickup");
    pub const BRISTLE_PRESS_USES: Key = Key("bristle_press_uses");
    pub const BRISTLE_SOAK: Key = Key("bristle_soak");
    pub const BRIGHTNESS_JITTER: Key = Key("brightness_jitter");
    pub const BUILD_UP: Key = Key("build_up");
    pub const GRADIENT_BY: Key = Key("gradient_by");
    pub const COLOUR_PER_STAMP: Key = Key("colour_per_stamp");
    pub const COLOUR_FROM: Key = Key("colour_from");
    pub const COUNT: Key = Key("count");
    pub const COUNT_JITTER: Key = Key("count_jitter");
    pub const DITHER_DENSITY: Key = Key("dither_density");
    pub const DITHER_PATTERN: Key = Key("dither_pattern");
    pub const DUAL_BLEND: Key = Key("dual_blend");
    pub const DUAL_BOTH: Key = Key("dual_both");
    pub const DUAL_COUNT: Key = Key("dual_count");
    pub const DUAL_FLIP: Key = Key("dual_flip");
    pub const DUAL_ON: Key = Key("dual_on");
    pub const DUAL_SCATTER: Key = Key("dual_scatter");
    pub const DUAL_SIZE: Key = Key("dual_size");
    pub const DUAL_SPACING: Key = Key("dual_spacing");
    pub const DUAL_TIP: Key = Key("dual_tip");
    pub const ROUGH_EDGE: Key = Key("rough_edge");
    pub const FADE_STEPS: Key = Key("fade_steps");
    pub const SECOND_COLOUR_BY: Key = Key("second_colour_by");
    pub const FLIP_X: Key = Key("flip_x");
    pub const FLIP_Y: Key = Key("flip_y");
    pub const FLOW: Key = Key("flow");
    pub const FLOW_BY: Key = Key("flow_by");
    pub const GRAIN: Key = Key("grain");
    pub const GRAIN_BLEND: Key = Key("grain_blend");
    pub const GRAIN_BRIGHTNESS: Key = Key("grain_brightness");
    pub const GRAIN_CONTRAST: Key = Key("grain_contrast");
    pub const GRAIN_CUTOFF: Key = Key("grain_cutoff");
    pub const GRAIN_CUT_HIGH: Key = Key("grain_cut_high");
    pub const GRAIN_CUT_LOW: Key = Key("grain_cut_low");
    pub const GRAIN_DEPTH: Key = Key("grain_depth");
    pub const GRAIN_DEPTH_BY: Key = Key("grain_depth_by");
    pub const GRAIN_INVERT: Key = Key("grain_invert");
    pub const GRAIN_MOVING: Key = Key("grain_moving");
    pub const GRAIN_NEUTRAL: Key = Key("grain_neutral");
    pub const GRAIN_ON: Key = Key("grain_on");
    pub const GRAIN_ROTATION: Key = Key("grain_rotation");
    pub const GRAIN_SCALE: Key = Key("grain_scale");
    pub const GRAIN_SOFT: Key = Key("grain_soft");
    pub const GRAIN_TURN: Key = Key("grain_turn");
    pub const GRANULATE: Key = Key("granulate");
    pub const HARDNESS: Key = Key("hardness");
    pub const HARDNESS_BY: Key = Key("hardness_by");
    pub const HUE_JITTER: Key = Key("hue_jitter");
    pub const IMPASTO: Key = Key("impasto");
    pub const IMPASTO_LIGHT: Key = Key("impasto_light");
    pub const MIXING: Key = Key("mixing");
    pub const MIX_ON: Key = Key("mix_on");
    pub const OPACITY: Key = Key("opacity");
    pub const OPACITY_BY: Key = Key("opacity_by");
    pub const PAINTS: Key = Key("paints");
    pub const PAINT_AMOUNT: Key = Key("paint_amount");
    pub const ROUNDNESS: Key = Key("roundness");
    pub const ROUNDNESS_BY: Key = Key("roundness_by");
    pub const SATURATION_JITTER: Key = Key("saturation_jitter");
    pub const SCATTER: Key = Key("scatter");
    pub const SCATTER_BY: Key = Key("scatter_by");
    pub const SIZE: Key = Key("size");
    pub const SIZE_BY: Key = Key("size_by");
    pub const SMEAR: Key = Key("smear");
    pub const SMEAR_COLOUR: Key = Key("smear_colour");
    pub const SPACING: Key = Key("spacing");
    pub const SPACING_EVEN: Key = Key("spacing_even");
    pub const SPACING_BY: Key = Key("spacing_by");
    pub const SPACING_AUTO: Key = Key("spacing_auto");
    pub const SHARP_SOFTEN: Key = Key("sharp_soften");
    pub const SHARPNESS_BY: Key = Key("sharpness_by");
    pub const SHARPNESS: Key = Key("sharpness");
    pub const PAINT_MODE: Key = Key("paint_mode");
    pub const DARKEN_BY: Key = Key("darken_by");
    pub const DARKEN: Key = Key("darken");
    pub const AIRBRUSH_RATE: Key = Key("airbrush_rate");
    pub const SPECKLE: Key = Key("speckle");
    pub const SPRAY_DENSITY: Key = Key("spray_density");
    pub const SPRAY_DENSITY_BY: Key = Key("spray_density_by");
    pub const SPRAY_SPREAD: Key = Key("spray_spread");
    pub const SPRAY_DIRECTION: Key = Key("spray_direction");
    pub const SPRAY_ON: Key = Key("spray_on");
    pub const PARTICLE_COUNT: Key = Key("particle_count");
    pub const PARTICLE_WEIGHT: Key = Key("particle_weight");
    pub const PARTICLE_SIDEWAYS: Key = Key("particle_sideways");
    pub const PARTICLE_UP_DOWN: Key = Key("particle_up_down");
    pub const PARTICLE_GRAVITY: Key = Key("particle_gravity");
    pub const PARTICLE_MOVES: Key = Key("particle_moves");
    pub const PARTICLE_WIDTH: Key = Key("particle_width");
    pub const SKETCH_REACH: Key = Key("sketch_reach");
    pub const SKETCH_DENSITY: Key = Key("sketch_density");
    pub const SKETCH_WIDTH: Key = Key("sketch_width");
    pub const SKETCH_LINE: Key = Key("sketch_line");
    pub const SKETCH_NEAR_MORE: Key = Key("sketch_near_more");
    pub const SKETCH_NEAR_DARKER: Key = Key("sketch_near_darker");
    pub const SKETCH_RANDOM_COLOUR: Key = Key("sketch_random_colour");
    pub const SKETCH_RANDOM_STRENGTH: Key = Key("sketch_random_strength");
    pub const SPRAY_SIZE: Key = Key("spray_size");
    pub const SPRAY_SIZE_BY: Key = Key("spray_size_by");
    pub const STEADY: Key = Key("steady");
    pub const STEADY_DRAG: Key = Key("steady_drag");
    pub const STEADY_MASS: Key = Key("steady_mass");
    pub const STEADY_MODE: Key = Key("steady_mode");
    pub const STEADY_STRING: Key = Key("steady_string");
    pub const TAPER_END: Key = Key("taper_end");
    pub const TAPER_OPACITY: Key = Key("taper_opacity");
    pub const TAPER_SIZE: Key = Key("taper_size");
    pub const TAPER_START: Key = Key("taper_start");
    pub const TIP: Key = Key("tip");
    pub const TIP_FRAMES: Key = Key("tip_frames");
    pub const TIP_DENSITY: Key = Key("tip_density");
    pub const TIP_BELL: Key = Key("tip_bell");
    pub const TIP_KIND: Key = Key("tip_kind");
    pub const TIP_LIGHTNESS: Key = Key("tip_lightness");
    pub const TIP_MODE: Key = Key("tip_mode");
    pub const TIP_SPIKES: Key = Key("tip_spikes");
    pub const POOL_BLUR: Key = Key("pool_blur");
    pub const POOL_DARK: Key = Key("pool_dark");
    pub const SHAKE: Key = Key("shake");
    pub const SHAKE_WAVE: Key = Key("shake_wave");
    pub const POOL_ON: Key = Key("pool_on");
    pub const POOL_CLEAR: Key = Key("pool_clear");
    pub const POOL_RANGE: Key = Key("pool_range");
    pub const POOL_AT_END: Key = Key("pool_at_end");
    pub const WET_ALL: Key = Key("wet_all");
    pub const WET_BLUR: Key = Key("wet_blur");
    pub const WET_CLEAN: Key = Key("wet_clean");
    pub const WET_DILUTION: Key = Key("wet_dilution");
    pub const WET_DRAG: Key = Key("wet_drag");
    pub const WET_DRY: Key = Key("wet_dry");
    pub const WET_BY: Key = Key("wet_by");
    pub const WET_ENDLESS: Key = Key("wet_endless");
    pub const WET_LOAD: Key = Key("wet_load");
    pub const WET_LOAD_BY: Key = Key("wet_load_by");
    pub const WET_ON: Key = Key("wet_on");
    pub const WET_TIME: Key = Key("wet_time");
    pub const ENGINE: Key = Key("engine");
    pub const SMEAR_MODE: Key = Key("smear_mode");
    pub const SMEAR_RADIUS: Key = Key("smear_radius");
    pub const SMEAR_LIGHTNESS: Key = Key("smear_lightness");
    pub const FILTER_KIND: Key = Key("filter_kind");
    pub const FILTER_AMOUNT: Key = Key("filter_amount");
    pub const DEFORM: Key = Key("deform");
    pub const DEFORM_AMOUNT: Key = Key("deform_amount");
    pub const HATCH_ANGLE: Key = Key("hatch_angle");
    pub const HATCH_GAP: Key = Key("hatch_gap");
    pub const HATCH_THICK: Key = Key("hatch_thick");
    pub const HATCH_CROSS: Key = Key("hatch_cross");
    pub const GRID_CELLS: Key = Key("grid_cells");
    pub const GRID_DOT: Key = Key("grid_dot");
    pub const GRID_JITTER: Key = Key("grid_jitter");
    pub const GRID_RANDOM_STRENGTH: Key = Key("grid_random_strength");
    pub const CURVE_WIDTH: Key = Key("curve_width");
    pub const CURVE_REACH: Key = Key("curve_reach");
    pub const CURVE_HISTORY: Key = Key("curve_history");
    pub const CURVE_OPACITY: Key = Key("curve_opacity");
    pub const NORMAL_FROM: Key = Key("normal_from");
    pub const NORMAL_LEAN: Key = Key("normal_lean");
}
