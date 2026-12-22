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
    pub const ANGLE_DYN: Key = Key("angle_dyn");
    pub const ANGLE_FAN: Key = Key("angle_fan");
    pub const ANGLE_LOCK: Key = Key("angle_lock");
    pub const ANTIALIAS: Key = Key("antialias");
    pub const BLEED: Key = Key("bleed");
    pub const BLEND: Key = Key("blend");
    pub const BRISTLES_ON: Key = Key("bristles_on");
    pub const BRISTLE_COUNT: Key = Key("bristle_count");
    pub const BRISTLE_DRY: Key = Key("bristle_dry");
    pub const BRISTLE_JIT: Key = Key("bristle_jit");
    pub const BRISTLE_SIZE: Key = Key("bristle_size");
    pub const BRISTLE_FADES: Key = Key("bristle_fades");
    pub const BRISTLE_GREYS: Key = Key("bristle_greys");
    pub const BRISTLE_PICKUP: Key = Key("bristle_pickup");
    pub const BRISTLE_PRESS_INK: Key = Key("bristle_press_ink");
    pub const BRISTLE_SOAK: Key = Key("bristle_soak");
    pub const BRI_JIT: Key = Key("bri_jit");
    pub const BUILD_UP: Key = Key("build_up");
    pub const COLOR_GRAD_DYN: Key = Key("color_grad_dyn");
    pub const COLOR_PER_TIP: Key = Key("color_per_tip");
    pub const COLOR_SRC: Key = Key("color_src");
    pub const COLOR_STRETCH: Key = Key("color_stretch");
    pub const COUNT: Key = Key("count");
    pub const COUNT_JITTER: Key = Key("count_jitter");
    pub const CSP_ADJ_ZOOM: Key = Key("csp_adj_zoom");
    pub const CSP_POST: Key = Key("csp_post");
    pub const CSP_SPEED_ADJ: Key = Key("csp_speed_adj");
    pub const CSP_VECTOR_SNAP: Key = Key("csp_vector_snap");
    pub const DITHER_DENSITY: Key = Key("dither_density");
    pub const DITHER_PAT: Key = Key("dither_pat");
    pub const DUAL_BLEND: Key = Key("dual_blend");
    pub const DUAL_BOTH: Key = Key("dual_both");
    pub const DUAL_COUNT: Key = Key("dual_count");
    pub const DUAL_FLIP: Key = Key("dual_flip");
    pub const DUAL_ON: Key = Key("dual_on");
    pub const DUAL_SCATTER: Key = Key("dual_scatter");
    pub const DUAL_SIZE: Key = Key("dual_size");
    pub const DUAL_SPACING: Key = Key("dual_spacing");
    pub const DUAL_TIP: Key = Key("dual_tip");
    pub const EDGE_ROUGH: Key = Key("edge_rough");
    pub const FADE_STEPS: Key = Key("fade_steps");
    pub const FGBG_DYN: Key = Key("fgbg_dyn");
    pub const FLIP_X: Key = Key("flip_x");
    pub const FLIP_X_JIT: Key = Key("flip_x_jit");
    pub const FLIP_Y: Key = Key("flip_y");
    pub const FLIP_Y_JIT: Key = Key("flip_y_jit");
    pub const FLOW: Key = Key("flow");
    pub const FLOW_DYN: Key = Key("flow_dyn");
    pub const FOLLOW_LINE: Key = Key("follow_line");
    pub const GAP_MODE: Key = Key("gap_mode");
    pub const GRAIN: Key = Key("grain");
    pub const GRAIN_BLEND: Key = Key("grain_blend");
    pub const GRAIN_BRIGHTNESS: Key = Key("grain_brightness");
    pub const GRAIN_CONTRAST: Key = Key("grain_contrast");
    pub const GRAIN_CUTOFF: Key = Key("grain_cutoff");
    pub const GRAIN_CUT_HI: Key = Key("grain_cut_hi");
    pub const GRAIN_CUT_LO: Key = Key("grain_cut_lo");
    pub const GRAIN_DEPTH: Key = Key("grain_depth");
    pub const GRAIN_DEPTH_DYN: Key = Key("grain_depth_dyn");
    pub const GRAIN_EMPH: Key = Key("grain_emph");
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
    pub const HARDNESS_DYN: Key = Key("hardness_dyn");
    pub const HUE_JIT: Key = Key("hue_jit");
    pub const IMPASTO: Key = Key("impasto");
    pub const IMPASTO_LIGHT: Key = Key("impasto_light");
    pub const MIXING: Key = Key("mixing");
    pub const MIX_MODE: Key = Key("mix_mode");
    pub const MIX_ON: Key = Key("mix_on");
    pub const NOISE: Key = Key("noise");
    pub const OPACITY: Key = Key("opacity");
    pub const OPACITY_DYN: Key = Key("opacity_dyn");
    pub const PAINTS: Key = Key("paints");
    pub const PAINT_AMOUNT: Key = Key("paint_amount");
    pub const PAINT_APP: Key = Key("paint_app");
    pub const PAINT_DENSITY: Key = Key("paint_density");
    pub const PC_ATTACK: Key = Key("pc_attack");
    pub const PC_AZIMUTH: Key = Key("pc_azimuth");
    pub const PC_BLUR: Key = Key("pc_blur");
    pub const PC_BLUR_JIT: Key = Key("pc_blur_jit");
    pub const PC_BURNT: Key = Key("pc_burnt");
    pub const PC_BURNT_MODE: Key = Key("pc_burnt_mode");
    pub const PC_CHARGE: Key = Key("pc_charge");
    pub const PC_CLASSIC_TAPER: Key = Key("pc_classic_taper");
    pub const PC_DARK_JIT: Key = Key("pc_dark_jit");
    pub const PC_DILUTION: Key = Key("pc_dilution");
    pub const PC_FALLOFF: Key = Key("pc_falloff");
    pub const PC_GRADE: Key = Key("pc_grade");
    pub const PC_GRAIN_FILTER: Key = Key("pc_grain_filter");
    pub const PC_GRAIN_MOVEMENT: Key = Key("pc_grain_movement");
    pub const PC_GRAIN_OFFSET: Key = Key("pc_grain_offset");
    pub const PC_GRAIN_ZOOM: Key = Key("pc_grain_zoom");
    pub const PC_INVERT_SHAPE: Key = Key("pc_invert_shape");
    pub const PC_JITTER: Key = Key("pc_jitter");
    pub const PC_LUM_BLEND: Key = Key("pc_lum_blend");
    pub const PC_METALLIC: Key = Key("pc_metallic");
    pub const PC_MOTION: Key = Key("pc_motion");
    pub const PC_MOTION_EXPR: Key = Key("pc_motion_expr");
    pub const PC_OP_MAX: Key = Key("pc_op_max");
    pub const PC_OP_MIN: Key = Key("pc_op_min");
    pub const PC_ORIENT_SCREEN: Key = Key("pc_orient_screen");
    pub const PC_PRESS_BLEED: Key = Key("pc_press_bleed");
    pub const PC_PRESS_BRI: Key = Key("pc_press_bri");
    pub const PC_PRESS_HUE: Key = Key("pc_press_hue");
    pub const PC_PRESS_SAT: Key = Key("pc_press_sat");
    pub const PC_PRESS_SEC: Key = Key("pc_press_sec");
    pub const PC_PRESS_SMOOTH: Key = Key("pc_press_smooth");
    pub const PC_PREVIEW_SIZE: Key = Key("pc_preview_size");
    pub const PC_PULL: Key = Key("pc_pull");
    pub const PC_RANDOMIZED: Key = Key("pc_randomized");
    pub const PC_RENDER: Key = Key("pc_render");
    pub const PC_ROTATION: Key = Key("pc_rotation");
    pub const PC_ROUGHNESS: Key = Key("pc_roughness");
    pub const PC_SHAPE_FILTER: Key = Key("pc_shape_filter");
    pub const PC_SIZE_MAX: Key = Key("pc_size_max");
    pub const PC_SIZE_MIN: Key = Key("pc_size_min");
    pub const PC_SMUDGE: Key = Key("pc_smudge");
    pub const PC_STABILIZATION: Key = Key("pc_stabilization");
    pub const PC_STAMP_PREVIEW: Key = Key("pc_stamp_preview");
    pub const PC_STREAMLINE_PRESS: Key = Key("pc_streamline_press");
    pub const PC_STROKE_BRI: Key = Key("pc_stroke_bri");
    pub const PC_STROKE_DARK: Key = Key("pc_stroke_dark");
    pub const PC_STROKE_HUE: Key = Key("pc_stroke_hue");
    pub const PC_STROKE_SAT: Key = Key("pc_stroke_sat");
    pub const PC_STROKE_SEC: Key = Key("pc_stroke_sec");
    pub const PC_TAPER_OPACITY: Key = Key("pc_taper_opacity");
    pub const PC_TAPER_PRESSURE: Key = Key("pc_taper_pressure");
    pub const PC_TAPER_SIZE: Key = Key("pc_taper_size");
    pub const PC_TAPER_TIP: Key = Key("pc_taper_tip");
    pub const PC_TILT_ANGLE: Key = Key("pc_tilt_angle");
    pub const PC_TILT_BLEED: Key = Key("pc_tilt_bleed");
    pub const PC_TILT_BRI: Key = Key("pc_tilt_bri");
    pub const PC_TILT_COMPRESS: Key = Key("pc_tilt_compress");
    pub const PC_TILT_GRAD: Key = Key("pc_tilt_grad");
    pub const PC_TILT_HUE: Key = Key("pc_tilt_hue");
    pub const PC_TILT_SAT: Key = Key("pc_tilt_sat");
    pub const PC_TILT_SEC: Key = Key("pc_tilt_sec");
    pub const PC_TIP_ANIM: Key = Key("pc_tip_anim");
    pub const PC_TOUCH_END: Key = Key("pc_touch_end");
    pub const PC_TOUCH_START: Key = Key("pc_touch_start");
    pub const PC_WET_EDGES: Key = Key("pc_wet_edges");
    pub const PC_WET_JIT: Key = Key("pc_wet_jit");
    pub const POSE_PRESS: Key = Key("pose_press");
    pub const POSE_PRESS_ON: Key = Key("pose_press_on");
    pub const POSE_ROT: Key = Key("pose_rot");
    pub const POSE_ROT_ON: Key = Key("pose_rot_on");
    pub const POSE_TILT_ON: Key = Key("pose_tilt_on");
    pub const POSE_TILT_X: Key = Key("pose_tilt_x");
    pub const POSE_TILT_Y: Key = Key("pose_tilt_y");
    pub const PROJECTION: Key = Key("projection");
    pub const PROTECT_TEX: Key = Key("protect_tex");
    pub const PS_ADJ_ZOOM: Key = Key("ps_adj_zoom");
    pub const PS_CATCHUP: Key = Key("ps_catchup");
    pub const PS_CATCHUP_END: Key = Key("ps_catchup_end");
    pub const PS_MIX: Key = Key("ps_mix");
    pub const PS_MIX_DYN: Key = Key("ps_mix_dyn");
    pub const PS_PULLED: Key = Key("ps_pulled");
    pub const PS_WET: Key = Key("ps_wet");
    pub const PS_WET_DYN: Key = Key("ps_wet_dyn");
    pub const PS_WET_EDGES: Key = Key("ps_wet_edges");
    pub const PURITY: Key = Key("purity");
    pub const ROUNDNESS: Key = Key("roundness");
    pub const ROUNDNESS_DYN: Key = Key("roundness_dyn");
    pub const SAT_JIT: Key = Key("sat_jit");
    pub const SCATTER: Key = Key("scatter");
    pub const SCATTER_BOTH: Key = Key("scatter_both");
    pub const SCATTER_DYN: Key = Key("scatter_dyn");
    pub const SIZE: Key = Key("size");
    pub const SIZE_DYN: Key = Key("size_dyn");
    pub const SMEAR: Key = Key("smear");
    pub const SMEAR_COLOUR: Key = Key("smear_colour");
    pub const SPACING: Key = Key("spacing");
    pub const SPACING_ISO: Key = Key("spacing_iso");
    pub const SPACING_DYN: Key = Key("spacing_dyn");
    pub const SPACING_AUTO: Key = Key("spacing_auto");
    pub const SHARP_SOFTEN: Key = Key("sharp_soften");
    pub const SHARPNESS_DYN: Key = Key("sharpness_dyn");
    pub const SHARPNESS: Key = Key("sharpness");
    pub const PAINT_MODE: Key = Key("paint_mode");
    pub const DARKEN_DYN: Key = Key("darken_dyn");
    pub const DARKEN: Key = Key("darken");
    pub const AIRBRUSH_RATE: Key = Key("airbrush_rate");
    pub const SPECKLE: Key = Key("speckle");
    pub const SPRAY_DENSITY: Key = Key("spray_density");
    pub const SPRAY_DENSITY_DYN: Key = Key("spray_density_dyn");
    pub const SPRAY_DEV: Key = Key("spray_dev");
    pub const SPRAY_DIR: Key = Key("spray_dir");
    pub const SPRAY_ON: Key = Key("spray_on");
    pub const PARTICLE_COUNT: Key = Key("particle_count");
    pub const PARTICLE_WEIGHT: Key = Key("particle_weight");
    pub const PARTICLE_DX: Key = Key("particle_dx");
    pub const PARTICLE_DY: Key = Key("particle_dy");
    pub const PARTICLE_GRAVITY: Key = Key("particle_gravity");
    pub const PARTICLE_ITER: Key = Key("particle_iter");
    pub const PARTICLE_WIDTH: Key = Key("particle_width");
    pub const SKETCH_REACH: Key = Key("sketch_reach");
    pub const SKETCH_DENSITY: Key = Key("sketch_density");
    pub const SKETCH_WIDTH: Key = Key("sketch_width");
    pub const SKETCH_LINE: Key = Key("sketch_line");
    pub const SKETCH_NEAR_MORE: Key = Key("sketch_near_more");
    pub const SKETCH_NEAR_DARK: Key = Key("sketch_near_dark");
    pub const SKETCH_RAND_COLOUR: Key = Key("sketch_rand_colour");
    pub const SKETCH_RAND_OPACITY: Key = Key("sketch_rand_opacity");
    pub const SPRAY_SIZE: Key = Key("spray_size");
    pub const SPRAY_SIZE_DYN: Key = Key("spray_size_dyn");
    pub const STABILIZE: Key = Key("stabilize");
    pub const STAB_DRAG: Key = Key("stab_drag");
    pub const STAB_MASS: Key = Key("stab_mass");
    pub const STAB_MODE: Key = Key("stab_mode");
    pub const STAB_RADIUS: Key = Key("stab_radius");
    pub const TAPER_DENSITY: Key = Key("taper_density");
    pub const TAPER_END: Key = Key("taper_end");
    pub const TAPER_MODE: Key = Key("taper_mode");
    pub const TAPER_OPACITY: Key = Key("taper_opacity");
    pub const TAPER_SIZE: Key = Key("taper_size");
    pub const TAPER_SPEED: Key = Key("taper_speed");
    pub const TAPER_START: Key = Key("taper_start");
    pub const THICK_DIR: Key = Key("thick_dir");
    pub const TILT_SCALE: Key = Key("tilt_scale");
    pub const TIP: Key = Key("tip");
    pub const TIP_ANIM: Key = Key("tip_anim");
    pub const TIP_DENSITY: Key = Key("tip_density");
    pub const TIP_GAUSS: Key = Key("tip_gauss");
    pub const TIP_KIND: Key = Key("tip_kind");
    pub const TIP_LIGHTNESS: Key = Key("tip_lightness");
    pub const TIP_MODE: Key = Key("tip_mode");
    pub const TIP_SPIKES: Key = Key("tip_spikes");
    pub const WC_BLUR: Key = Key("wc_blur");
    pub const WC_DARK: Key = Key("wc_dark");
    pub const WC_ON: Key = Key("wc_on");
    pub const WC_OPACITY: Key = Key("wc_opacity");
    pub const WC_RANGE: Key = Key("wc_range");
    pub const WC_RELEASE: Key = Key("wc_release");
    pub const WET_ALL: Key = Key("wet_all");
    pub const WET_BLUR: Key = Key("wet_blur");
    pub const WET_CLEAN: Key = Key("wet_clean");
    pub const WET_DILUTION: Key = Key("wet_dilution");
    pub const WET_DRAG: Key = Key("wet_drag");
    pub const WET_DRY: Key = Key("wet_dry");
    pub const WET_DYN: Key = Key("wet_dyn");
    pub const WET_ENDLESS: Key = Key("wet_endless");
    pub const WET_LOAD: Key = Key("wet_load");
    pub const WET_LOAD_DYN: Key = Key("wet_load_dyn");
    pub const WET_ON: Key = Key("wet_on");
    pub const WET_TIME: Key = Key("wet_time");
    pub const ENGINE: Key = Key("engine");
    pub const SMEAR_MODE: Key = Key("smear_mode");
    pub const SMEAR_RADIUS: Key = Key("smear_radius");
    pub const SMEAR_LIGHT: Key = Key("smear_light");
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
    pub const GRID_RAND_OP: Key = Key("grid_rand_op");
    pub const CURVE_WIDTH: Key = Key("curve_width");
    pub const CURVE_REACH: Key = Key("curve_reach");
    pub const CURVE_HISTORY: Key = Key("curve_history");
    pub const CURVE_OPACITY: Key = Key("curve_opacity");
    pub const NORMAL_SRC: Key = Key("normal_src");
    pub const NORMAL_FLAT: Key = Key("normal_flat");
}

/// Every id that has a constant, for the test that compares them with `TABLE`.
pub const ALL: &[Key] = &[
    key::ANGLE,
    key::ANGLE_DYN,
    key::ANGLE_FAN,
    key::ANGLE_LOCK,
    key::ANTIALIAS,
    key::BLEED,
    key::BLEND,
    key::BRISTLES_ON,
    key::BRISTLE_COUNT,
    key::BRISTLE_DRY,
    key::BRISTLE_JIT,
    key::BRISTLE_SIZE,
    key::BRISTLE_FADES,
    key::BRISTLE_GREYS,
    key::BRISTLE_PICKUP,
    key::BRISTLE_PRESS_INK,
    key::BRISTLE_SOAK,
    key::BRI_JIT,
    key::BUILD_UP,
    key::COLOR_GRAD_DYN,
    key::COLOR_PER_TIP,
    key::COLOR_SRC,
    key::COLOR_STRETCH,
    key::COUNT,
    key::COUNT_JITTER,
    key::CSP_ADJ_ZOOM,
    key::CSP_POST,
    key::CSP_SPEED_ADJ,
    key::CSP_VECTOR_SNAP,
    key::DITHER_DENSITY,
    key::DITHER_PAT,
    key::DUAL_BLEND,
    key::DUAL_BOTH,
    key::DUAL_COUNT,
    key::DUAL_FLIP,
    key::DUAL_ON,
    key::DUAL_SCATTER,
    key::DUAL_SIZE,
    key::DUAL_SPACING,
    key::DUAL_TIP,
    key::EDGE_ROUGH,
    key::FADE_STEPS,
    key::FGBG_DYN,
    key::FLIP_X,
    key::FLIP_X_JIT,
    key::FLIP_Y,
    key::FLIP_Y_JIT,
    key::FLOW,
    key::FLOW_DYN,
    key::FOLLOW_LINE,
    key::GAP_MODE,
    key::GRAIN,
    key::GRAIN_BLEND,
    key::GRAIN_BRIGHTNESS,
    key::GRAIN_CONTRAST,
    key::GRAIN_CUTOFF,
    key::GRAIN_CUT_HI,
    key::GRAIN_CUT_LO,
    key::GRAIN_DEPTH,
    key::GRAIN_DEPTH_DYN,
    key::GRAIN_EMPH,
    key::GRAIN_INVERT,
    key::GRAIN_MOVING,
    key::GRAIN_NEUTRAL,
    key::GRAIN_ON,
    key::GRAIN_ROTATION,
    key::GRAIN_SCALE,
    key::GRAIN_SOFT,
    key::GRAIN_TURN,
    key::GRANULATE,
    key::HARDNESS,
    key::HARDNESS_DYN,
    key::HUE_JIT,
    key::IMPASTO,
    key::IMPASTO_LIGHT,
    key::MIXING,
    key::MIX_MODE,
    key::MIX_ON,
    key::NOISE,
    key::OPACITY,
    key::OPACITY_DYN,
    key::PAINTS,
    key::PAINT_AMOUNT,
    key::PAINT_APP,
    key::PAINT_DENSITY,
    key::PC_ATTACK,
    key::PC_AZIMUTH,
    key::PC_BLUR,
    key::PC_BLUR_JIT,
    key::PC_BURNT,
    key::PC_BURNT_MODE,
    key::PC_CHARGE,
    key::PC_CLASSIC_TAPER,
    key::PC_DARK_JIT,
    key::PC_DILUTION,
    key::PC_FALLOFF,
    key::PC_GRADE,
    key::PC_GRAIN_FILTER,
    key::PC_GRAIN_MOVEMENT,
    key::PC_GRAIN_OFFSET,
    key::PC_GRAIN_ZOOM,
    key::PC_INVERT_SHAPE,
    key::PC_JITTER,
    key::PC_LUM_BLEND,
    key::PC_METALLIC,
    key::PC_MOTION,
    key::PC_MOTION_EXPR,
    key::PC_OP_MAX,
    key::PC_OP_MIN,
    key::PC_ORIENT_SCREEN,
    key::PC_PRESS_BLEED,
    key::PC_PRESS_BRI,
    key::PC_PRESS_HUE,
    key::PC_PRESS_SAT,
    key::PC_PRESS_SEC,
    key::PC_PRESS_SMOOTH,
    key::PC_PREVIEW_SIZE,
    key::PC_PULL,
    key::PC_RANDOMIZED,
    key::PC_RENDER,
    key::PC_ROTATION,
    key::PC_ROUGHNESS,
    key::PC_SHAPE_FILTER,
    key::PC_SIZE_MAX,
    key::PC_SIZE_MIN,
    key::PC_SMUDGE,
    key::PC_STABILIZATION,
    key::PC_STAMP_PREVIEW,
    key::PC_STREAMLINE_PRESS,
    key::PC_STROKE_BRI,
    key::PC_STROKE_DARK,
    key::PC_STROKE_HUE,
    key::PC_STROKE_SAT,
    key::PC_STROKE_SEC,
    key::PC_TAPER_OPACITY,
    key::PC_TAPER_PRESSURE,
    key::PC_TAPER_SIZE,
    key::PC_TAPER_TIP,
    key::PC_TILT_ANGLE,
    key::PC_TILT_BLEED,
    key::PC_TILT_BRI,
    key::PC_TILT_COMPRESS,
    key::PC_TILT_GRAD,
    key::PC_TILT_HUE,
    key::PC_TILT_SAT,
    key::PC_TILT_SEC,
    key::PC_TIP_ANIM,
    key::PC_TOUCH_END,
    key::PC_TOUCH_START,
    key::PC_WET_EDGES,
    key::PC_WET_JIT,
    key::POSE_PRESS,
    key::POSE_PRESS_ON,
    key::POSE_ROT,
    key::POSE_ROT_ON,
    key::POSE_TILT_ON,
    key::POSE_TILT_X,
    key::POSE_TILT_Y,
    key::PROJECTION,
    key::PROTECT_TEX,
    key::PS_ADJ_ZOOM,
    key::PS_CATCHUP,
    key::PS_CATCHUP_END,
    key::PS_MIX,
    key::PS_MIX_DYN,
    key::PS_PULLED,
    key::PS_WET,
    key::PS_WET_DYN,
    key::PS_WET_EDGES,
    key::PURITY,
    key::ROUNDNESS,
    key::ROUNDNESS_DYN,
    key::SAT_JIT,
    key::SCATTER,
    key::SCATTER_BOTH,
    key::SCATTER_DYN,
    key::SIZE,
    key::SIZE_DYN,
    key::SMEAR,
    key::SMEAR_COLOUR,
    key::SPACING,
    key::SPACING_ISO,
    key::SPACING_DYN,
    key::SPACING_AUTO,
    key::SHARP_SOFTEN,
    key::SHARPNESS_DYN,
    key::SHARPNESS,
    key::PAINT_MODE,
    key::DARKEN_DYN,
    key::DARKEN,
    key::AIRBRUSH_RATE,
    key::SPECKLE,
    key::SPRAY_DENSITY,
    key::SPRAY_DENSITY_DYN,
    key::SPRAY_DEV,
    key::SPRAY_DIR,
    key::SPRAY_ON,
    key::PARTICLE_COUNT,
    key::PARTICLE_WEIGHT,
    key::PARTICLE_DX,
    key::PARTICLE_DY,
    key::PARTICLE_GRAVITY,
    key::PARTICLE_ITER,
    key::PARTICLE_WIDTH,
    key::SKETCH_REACH,
    key::SKETCH_DENSITY,
    key::SKETCH_WIDTH,
    key::SKETCH_LINE,
    key::SKETCH_NEAR_MORE,
    key::SKETCH_NEAR_DARK,
    key::SKETCH_RAND_COLOUR,
    key::SKETCH_RAND_OPACITY,
    key::SPRAY_SIZE,
    key::SPRAY_SIZE_DYN,
    key::STABILIZE,
    key::STAB_DRAG,
    key::STAB_MASS,
    key::STAB_MODE,
    key::STAB_RADIUS,
    key::TAPER_DENSITY,
    key::TAPER_END,
    key::TAPER_MODE,
    key::TAPER_OPACITY,
    key::TAPER_SIZE,
    key::TAPER_SPEED,
    key::TAPER_START,
    key::THICK_DIR,
    key::TILT_SCALE,
    key::TIP,
    key::TIP_ANIM,
    key::TIP_DENSITY,
    key::TIP_GAUSS,
    key::TIP_KIND,
    key::TIP_LIGHTNESS,
    key::TIP_MODE,
    key::TIP_SPIKES,
    key::WC_BLUR,
    key::WC_DARK,
    key::WC_ON,
    key::WC_OPACITY,
    key::WC_RANGE,
    key::WC_RELEASE,
    key::WET_ALL,
    key::WET_BLUR,
    key::WET_CLEAN,
    key::WET_DILUTION,
    key::WET_DRAG,
    key::WET_DRY,
    key::WET_DYN,
    key::WET_ENDLESS,
    key::WET_LOAD,
    key::WET_LOAD_DYN,
    key::WET_ON,
    key::WET_TIME,
    key::ENGINE,
    key::SMEAR_MODE,
    key::SMEAR_RADIUS,
    key::SMEAR_LIGHT,
    key::FILTER_KIND,
    key::FILTER_AMOUNT,
    key::DEFORM,
    key::DEFORM_AMOUNT,
    key::HATCH_ANGLE,
    key::HATCH_GAP,
    key::HATCH_THICK,
    key::HATCH_CROSS,
    key::GRID_CELLS,
    key::GRID_DOT,
    key::GRID_JITTER,
    key::GRID_RAND_OP,
    key::CURVE_WIDTH,
    key::CURVE_REACH,
    key::CURVE_HISTORY,
    key::CURVE_OPACITY,
    key::NORMAL_SRC,
    key::NORMAL_FLAT,
];
