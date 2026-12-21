// Shader definitions made in the Shaders tab: effect stacks (ShaderDef), the WGSL Kiln draws with, the Godot
// shader it exports, and the list currently published to other modules (Model, Rig 2D, Assets, screen effects).
#[allow(dead_code)]
pub mod godot;
pub mod wgsl;
pub use godot::{GodotValue, generate_godot_shader, godot_uniforms};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
pub use wgsl::{Alpha as WgslAlpha, build_wgsl};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShaderDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub params: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(default)]
    pub custom: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Float { min: f64, max: f64, step: f64 },
    Int { min: i32, max: i32 },
    Bool,
    Choice(&'static [&'static str]),
    Vec2 { min: f64, max: f64 },
    Color,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    Always,
    Lit,
    Cutout,
    Blended,
}
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub def: Value,
    pub when: When,
}
pub struct Effect {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub always: bool,
    pub desc: &'static str,
    pub params: Vec<Param>,
}

fn p(key: &'static str, label: &'static str, kind: Kind, def: Value) -> Param {
    Param { key, label, kind, def, when: When::Always }
}
fn pw(mut q: Param, w: When) -> Param {
    q.when = w;
    q
}
fn f(key: &'static str, label: &'static str, min: f64, max: f64, step: f64, def: f64) -> Param {
    p(key, label, Kind::Float { min, max, step }, json!(def))
}
fn e(key: &'static str, label: &'static str, group: &'static str, desc: &'static str, params: Vec<Param>) -> Effect {
    Effect { key, label, group, always: false, desc, params }
}

pub fn effects() -> &'static [Effect] {
    static E: OnceLock<Vec<Effect>> = OnceLock::new();
    E.get_or_init(|| {
        vec![
            Effect {
                key: "base",
                label: "Surface",
                group: "Base",
                always: true,
                desc: "Render modes: lighting, transparency, culling, fog.",
                params: vec![
                    p("unshaded", "Unshaded", Kind::Bool, json!(true)),
                    pw(p("vertexLighting", "Vertex lighting", Kind::Bool, json!(false)), When::Lit),
                    pw(p("specularOff", "No specular", Kind::Bool, json!(true)), When::Lit),
                    pw(f("roughness", "Rough", 0.0, 1.0, 0.01, 0.9), When::Lit),
                    p("vertexColor", "Vertex color", Kind::Bool, json!(true)),
                    p("alpha", "Alpha", Kind::Choice(&["opaque", "cutout", "blend", "add"]), json!("opaque")),
                    pw(f("cutoff", "Cutoff", 0.0, 1.0, 0.01, 0.5), When::Cutout),
                    pw(f("opacity", "Opacity", 0.0, 1.0, 0.01, 0.7), When::Blended),
                    p("cull", "Cull", Kind::Choice(&["back", "none"]), json!("back")),
                    p("fog", "Receive fog", Kind::Bool, json!(true)),
                ],
            },
            e(
                "psx_snap",
                "Vertex Snap",
                "Vertex",
                "PSX GTE wobble: snaps clip-space vertices to a low-res grid.",
                vec![p("res", "Grid", Kind::Vec2 { min: 8.0, max: 1024.0 }, json!([160, 120]))],
            ),
            e(
                "wave",
                "Vertex Wave",
                "Vertex",
                "Sine ripple on Y (water, flags).",
                vec![
                    f("amp", "Amp", 0.0, 2.0, 0.01, 0.15),
                    f("freq", "Freq", 0.0, 16.0, 0.05, 2.0),
                    f("speed", "Speed", 0.0, 12.0, 0.05, 1.5),
                ],
            ),
            e(
                "wind",
                "Foliage Wind",
                "Vertex",
                "Sway weighted by height or vertex red.",
                vec![
                    f("strength", "Power", 0.0, 2.0, 0.01, 0.25),
                    f("speed", "Speed", 0.0, 10.0, 0.05, 2.0),
                    f("scale", "Scale", 0.0, 4.0, 0.05, 0.5),
                    p("mask", "Mask", Kind::Choice(&["height", "vertex_red", "none"]), json!("height")),
                ],
            ),
            e("affine", "Affine Texturing", "Texture", "Screen-linear UVs (the PSX texture swim). Uses uv*w / w.", vec![]),
            e(
                "uv_anim",
                "UV Tile / Scroll",
                "Texture",
                "Tile and scroll the texture over time (water, lava, conveyor).",
                vec![
                    p("tile", "Tile", Kind::Vec2 { min: -64.0, max: 64.0 }, json!([1, 1])),
                    p("scroll", "Scroll", Kind::Vec2 { min: -8.0, max: 8.0 }, json!([0.1, 0])),
                ],
            ),
            e(
                "triplanar",
                "Triplanar World UV",
                "Texture",
                "Project the texture in world space on 3 axes; ignores mesh UVs.",
                vec![f("scale", "Scale", 0.01, 8.0, 0.01, 0.5), f("sharp", "Sharp", 1.0, 16.0, 0.1, 4.0)],
            ),
            e(
                "quantize",
                "Color Depth + Dither",
                "Color",
                "Reduce color levels per channel with ordered Bayer dither (32 = PSX 15-bit).",
                vec![p("levels", "Levels", Kind::Int { min: 2, max: 256 }, json!(32)), f("dither", "Dither", 0.0, 1.0, 0.01, 0.5)],
            ),
            e(
                "emission",
                "Emission / Pulse",
                "Color",
                "Glow with optional sine pulse (added to albedo when unshaded).",
                vec![
                    p("color", "Color", Kind::Color, json!("#ff6a1a")),
                    f("energy", "Energy", 0.0, 8.0, 0.05, 1.0),
                    f("pulse", "Pulse", 0.0, 1.0, 0.01, 0.0),
                    f("speed", "Speed", 0.0, 20.0, 0.1, 3.0),
                    p("use_tex", "Multiply by texture", Kind::Bool, json!(false)),
                ],
            ),
            e(
                "rim",
                "Rim / Fresnel",
                "Color",
                "Edge glow based on view angle.",
                vec![
                    p("color", "Color", Kind::Color, json!("#ffffff")),
                    f("power", "Power", 0.1, 10.0, 0.05, 3.0),
                    f("intensity", "Gain", 0.0, 4.0, 0.05, 1.0),
                ],
            ),
            e(
                "toon",
                "Toon Bands",
                "Light",
                "Quantises diffuse lighting into bands (custom light(); lit shaders only).",
                vec![p("steps", "Bands", Kind::Int { min: 2, max: 8 }, json!(3))],
            ),
        ]
    })
    .as_slice()
}

#[derive(Clone, Debug)]
pub struct EV {
    pub on: bool,
    pub v: HashMap<&'static str, Value>,
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::Null => false,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
impl EV {
    pub fn f(&self, k: &str) -> f64 {
        self.v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
    }
    pub fn b(&self, k: &str) -> bool {
        self.v.get(k).is_some_and(truthy)
    }
    pub fn s(&self, k: &str) -> &str {
        self.v.get(k).and_then(Value::as_str).unwrap_or("")
    }
    pub fn v2(&self, k: &str) -> [f64; 2] {
        let a = self.v.get(k).and_then(Value::as_array);
        let g = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(0.0);
        [g(0), g(1)]
    }
    pub fn shows(&self, w: When) -> bool {
        match w {
            When::Always => true,
            When::Lit => !self.b("unshaded"),
            When::Cutout => self.s("alpha") == "cutout",
            When::Blended => matches!(self.s("alpha"), "blend" | "add"),
        }
    }
}
pub struct Resolved(HashMap<&'static str, EV>);
impl std::ops::Index<&str> for Resolved {
    type Output = EV;
    fn index(&self, k: &str) -> &EV {
        &self.0[k]
    }
}

impl ShaderDef {
    pub fn resolve(&self) -> Resolved {
        let mut out = HashMap::new();
        for ef in effects() {
            let src = self.params.get(ef.key);
            let on = ef.always || src.and_then(|s| s.get("on")).is_some_and(truthy);
            let mut v = HashMap::new();
            for q in &ef.params {
                v.insert(q.key, src.and_then(|s| s.get(q.key)).cloned().unwrap_or_else(|| q.def.clone()));
            }
            out.insert(ef.key, EV { on, v });
        }
        Resolved(out)
    }
    pub fn set(&mut self, effect: &str, key: &str, v: Value) {
        self.params.entry(effect.to_string()).or_default().insert(key.to_string(), v);
    }
    pub fn new(name: &str, preset: &str) -> Self {
        let params: BTreeMap<String, BTreeMap<String, Value>> = serde_json::from_value(preset_params(preset)).unwrap_or_default();
        ShaderDef { id: new_id(), name: if name.is_empty() { "shader".into() } else { name.into() }, params, custom: None }
    }
}

pub struct Spec {
    pub name: String,
    pub param: &'static Param,
    pub value: Value,
}
pub fn specs(def: &ShaderDef) -> Vec<Spec> {
    let r = def.resolve();
    let mut out = vec![];
    for ef in effects() {
        let o = &r[ef.key];
        if !o.on {
            continue;
        }
        for q in &ef.params {
            if matches!(q.kind, Kind::Bool | Kind::Choice(_)) || !o.shows(q.when) {
                continue;
            }
            out.push(Spec { name: format!("{}_{}", ef.key, q.key), param: q, value: o.v[q.key].clone() });
        }
    }
    out
}

pub const PRESETS: &[(&str, &str)] = &[
    ("psx", "PSX Unlit"),
    ("psx_lit", "PSX Lit"),
    ("water", "Water"),
    ("lava", "Lava"),
    ("foliage_wind", "Foliage (wind)"),
    ("cutout", "Cutout / Fence"),
    ("glow_pulse", "Glow Pulse"),
    ("toon", "Toon"),
    ("triplanar_stone", "Triplanar Stone"),
    ("plain", "Plain Lit"),
];

fn preset_params(key: &str) -> Value {
    let snap = json!({"on": true, "res": [160, 120]});
    let aff = json!({"on": true});
    let q = json!({"on": true, "levels": 32, "dither": 0.5});
    match key {
        "psx_lit" => {
            json!({"base": {"unshaded": false, "vertexLighting": true, "specularOff": true, "vertexColor": true}, "psx_snap": snap, "affine": aff, "quantize": q})
        }
        "water" => {
            json!({"base": {"unshaded": true, "vertexColor": false, "alpha": "blend", "opacity": 0.65, "cull": "none"}, "wave": {"on": true, "amp": 0.12, "freq": 2.5, "speed": 1.6},
            "uv_anim": {"on": true, "tile": [2, 2], "scroll": [0.05, 0.03]}, "psx_snap": snap})
        }
        "lava" => {
            json!({"base": {"unshaded": true, "vertexColor": false}, "uv_anim": {"on": true, "tile": [1, 1], "scroll": [0.03, 0.06]}, "wave": {"on": true, "amp": 0.05, "freq": 3, "speed": 0.8},
            "emission": {"on": true, "color": "#ff4a00", "energy": 0.6, "pulse": 0.5, "speed": 2, "use_tex": false}, "psx_snap": snap, "affine": aff})
        }
        "foliage_wind" => {
            json!({"base": {"unshaded": true, "vertexColor": true, "alpha": "cutout", "cutoff": 0.5, "cull": "none"}, "wind": {"on": true, "strength": 0.3, "speed": 2, "scale": 0.6, "mask": "height"}, "psx_snap": snap, "affine": aff})
        }
        "cutout" => {
            json!({"base": {"unshaded": true, "vertexColor": true, "alpha": "cutout", "cutoff": 0.5, "cull": "none"}, "psx_snap": snap, "affine": aff, "quantize": q})
        }
        "glow_pulse" => {
            json!({"base": {"unshaded": true, "vertexColor": false}, "emission": {"on": true, "color": "#4fd1c0", "energy": 1.2, "pulse": 0.6, "speed": 3, "use_tex": true}, "rim": {"on": true, "color": "#b9e34b", "power": 2.5, "intensity": 1}})
        }
        "toon" => {
            json!({"base": {"unshaded": false, "specularOff": true, "vertexColor": false}, "toon": {"on": true, "steps": 3}, "rim": {"on": true, "color": "#ffffff", "power": 4, "intensity": 0.5}})
        }
        "triplanar_stone" => {
            json!({"base": {"unshaded": false, "specularOff": true, "vertexColor": false, "roughness": 1}, "triplanar": {"on": true, "scale": 0.5, "sharp": 4}, "quantize": q})
        }
        "plain" => json!({"base": {"unshaded": false, "specularOff": false, "vertexColor": false}}),
        _ => json!({"base": {"unshaded": true, "vertexColor": true}, "psx_snap": snap, "affine": aff, "quantize": q}),
    }
}

fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static C: AtomicU32 = AtomicU32::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    format!("sh{:x}{:x}", t, C.fetch_add(1, Ordering::Relaxed))
}

pub fn hex_rgb(h: &str) -> [f64; 3] {
    let n = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0);
    [(n >> 16 & 255) as f64 / 255.0, (n >> 8 & 255) as f64 / 255.0, (n & 255) as f64 / 255.0]
}
pub use crate::util::color::rgb_hex;

pub fn published_shaders() -> (u64, std::sync::Arc<Vec<ShaderDef>>) {
    let g = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner());
    (g.0, g.1.clone().unwrap_or_default())
}
static PUBLISHED: std::sync::Mutex<(u64, Option<std::sync::Arc<Vec<ShaderDef>>>)> = std::sync::Mutex::new((0, None));
pub fn publish_shaders(list: &[ShaderDef]) {
    let mut g = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner());
    if g.1.as_ref().is_some_and(|c| c.as_slice() == list) {
        return;
    }
    g.0 += 1;
    g.1 = Some(std::sync::Arc::new(list.to_vec()));
}
