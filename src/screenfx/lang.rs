//! The "FX dialect": effects are written once in a small GLSL-like language (typed declarations, `vec2/3/4`, braces always) and translated to
//! WGSL (wgpu preview + compositor) and to Godot 4 `canvas_item` shader text. Helpers shared by every effect live in [`PRELUDE`].
//!
//! Dialect rules (checked by the unit tests through naga and by `tests/godot_fx_check.sh`-style headless Godot loading):
//! * every effect defines `vec4 effect(vec2 uv, vec4 c)`; `c` and the result are PREMULTIPLIED RGBA, `uv` is 0..1 with y down;
//! * tokens: `RES` (pixel size), `TIME`, `LIGHT` (uv), `PI`, `TAU`, `p_<key>` (float param), `c_<key>` (vec3 colour param), `tex(uv)`, `tex_base(uv)`;
//! * no ternary, no `mod`, no scalar bounds on vector `clamp/min/max/smoothstep`, no braceless `if`, floats always written with a `.`.
use super::lib::{PKind, Template};

pub const PRELUDE: &str = r#"
float sat(float v) { return clamp(v, 0.0, 1.0); }
vec3 sat3(vec3 v) { return clamp(v, vec3(0.0), vec3(1.0)); }
uint pcg(uint v) { uint s = v * 747796405u + 2891336453u; uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
uint hash_u(int x, int y, int z) { return pcg(uint(x) + pcg(uint(y) + pcg(uint(z) + 1013904223u))); }
float u2f(uint h) { return float(h >> 8u) * (1.0 / 16777216.0); }
float hash31(vec3 p) { return u2f(hash_u(int(floor(p.x)), int(floor(p.y)), int(floor(p.z)))); }
float hash21(vec2 p) { return u2f(hash_u(int(floor(p.x)), int(floor(p.y)), 0)); }
float hash11(float n) { return u2f(hash_u(int(floor(n)), 0, 7)); }
vec2 hash22(vec2 p) { uint h = hash_u(int(floor(p.x)), int(floor(p.y)), 1); return vec2(u2f(h), u2f(pcg(h ^ 2654435769u))); }
float sinr(float x) { return sin(TAU * fract(x * 0.15915494)); }
float cosr(float x) { return cos(TAU * fract(x * 0.15915494)); }
vec4 gridp(vec2 p, vec2 t) { vec2 ti = floor(t); vec2 tf = t - ti; vec2 q = p - tf; vec2 c = floor(q); return vec4(c - ti, q - c); }
float fitk(float rmax) { return min(1.0, 1.0 / max(rmax, 0.0001)); }
float framei(float rate) { float f = floor(TIME * rate); if (LOOP > 0.0) { f = fmodf(f, max(floor(LOOP * rate + 0.5), 1.0)); } return f; }
float reach(float rcells) { if (rcells > 0.45) { return 2.0; } return 1.0; }
float vnoise(vec2 p) {
  vec2 i = floor(p); vec2 f = fract(p); vec2 u = f * f * (vec2(3.0) - 2.0 * f);
  float a = hash21(i); float b = hash21(i + vec2(1.0, 0.0)); float cc = hash21(i + vec2(0.0, 1.0)); float d = hash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(cc, d, u.x), u.y);
}
float fbm(vec2 p) {
  float s = 0.0; float a = 0.5; vec2 q = p;
  for (int i = 0; i < 5; i++) { s += a * vnoise(q); q = q * 2.03 + vec2(11.7, 3.1); a *= 0.5; }
  return s;
}
float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
vec3 unprem(vec4 c) { if (c.a > 0.0001) { return c.rgb / c.a; } return vec3(0.0); }
vec4 glow(vec4 c, vec3 l) { float a = max(l.r, max(l.g, l.b)); return vec4(c.rgb + l, c.a + (1.0 - c.a) * sat(a)); }
vec4 over(vec4 top, vec4 bottom) { return top + bottom * (1.0 - top.a); }
vec2 rot2(vec2 p, float a) { float s = sin(a); float k = cos(a); return vec2(p.x * k - p.y * s, p.x * s + p.y * k); }
float blend1(float b, float s, int mode) {
  float r = s;
  if (mode == 1) { r = b + s; }
  if (mode == 2) { r = b + s - b * s; }
  if (mode == 3) { r = b * s; }
  if (mode == 4) { if (b < 0.5) { r = 2.0 * b * s; } else { r = 1.0 - 2.0 * (1.0 - b) * (1.0 - s); } }
  if (mode == 5) { r = (1.0 - 2.0 * s) * b * b + 2.0 * s * b; }
  if (mode == 6) { r = max(b, s); }
  if (mode == 7) { r = min(b, s); }
  if (mode == 8) { r = abs(b - s); }
  return clamp(r, 0.0, 1.0);
}
vec4 combine(vec4 c, vec4 r) {
  float m = 1.0;
  if (MASKMODE > 0.5 && MASKMODE < 1.5) { m = c.a; }
  if (MASKMODE > 1.5) { m = 1.0 - c.a; }
  float k = clamp(AMOUNT, 0.0, 1.0) * m;
  int mode = int(BLENDMODE + 0.5);
  vec4 res = r;
  if (mode > 0) {
    vec3 cb = unprem(c); vec3 cs = unprem(r);
    vec3 bl = vec3(blend1(cb.r, cs.r, mode), blend1(cb.g, cs.g, mode), blend1(cb.b, cs.b, mode));
    float ar = r.a; float ab = c.a;
    vec3 col = (1.0 - ar) * c.rgb + ar * ((1.0 - ab) * cs + ab * bl);
    res = vec4(col, ar + ab * (1.0 - ar));
  }
  return mix(c, res, k);
}
"#;

pub const BLEND_NAMES: [&str; 9] = ["Normal", "Add", "Screen", "Multiply", "Overlay", "Soft light", "Lighten", "Darken", "Difference"];
pub const MASK_NAMES: [&str; 3] = ["Everywhere", "Only on content (alpha)", "Only behind content"];
/// Map a compositor layer blend mode (`Blend::index`) to the closest effect blend index.
pub fn blend_from_layer(layer_blend: u32) -> u32 {
    // Normal Multiply Screen Overlay SoftLight HardLight ColorDodge ColorBurn LinearDodge LinearBurn Darken Lighten Difference ...
    match layer_blend { 1 => 3, 2 => 2, 3 => 4, 4 => 5, 5 => 4, 8 => 1, 10 => 7, 11 => 6, 12 => 8, _ => 0 }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok { Id(String), Other(String), Ws(String) }
fn lex(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect(); let mut out = vec![]; let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() { let st = i; while i < cs.len() && cs[i].is_whitespace() { i += 1; } out.push(Tok::Ws(cs[st..i].iter().collect())); }
        else if c.is_alphabetic() || c == '_' { let st = i; while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') { i += 1; } out.push(Tok::Id(cs[st..i].iter().collect())); }
        else if c.is_ascii_digit() || (c == '.' && i + 1 < cs.len() && cs[i + 1].is_ascii_digit()) {
            let st = i; while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '.' || ((cs[i] == '-' || cs[i] == '+') && (cs[i - 1] == 'e' || cs[i - 1] == 'E'))) { i += 1; } out.push(Tok::Other(cs[st..i].iter().collect())); }
        else if c == '/' && i + 1 < cs.len() && cs[i + 1] == '/' { let st = i; while i < cs.len() && cs[i] != '\n' { i += 1; } out.push(Tok::Other(cs[st..i].iter().collect())); }
        else { out.push(Tok::Other(c.to_string())); i += 1; }
    }
    out
}
fn is_type(s: &str) -> bool { matches!(s, "float" | "int" | "uint" | "bool" | "vec2" | "vec3" | "vec4") }
fn wty(t: &str) -> String { match t { "float" => "f32".into(), "int" => "i32".into(), "uint" => "u32".into(), "bool" => "bool".into(), v => format!("{v}<f32>") } }

/// Translate dialect text to WGSL (see [`wgsl_module`] for the full module).
pub fn to_wgsl(src: &str, t: Option<&Template>) -> String {
    let mut map: Vec<(String, String)> = [("RES", "u.res"), ("TIME", "g_time"), ("LOOP", "u.lp.x"), ("AMOUNT", "u.amount"), ("LIGHT", "u.light"), ("BLENDMODE", "u.bm.x"), ("MASKMODE", "u.bm.y")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    if let Some(t) = t {
        let (mut fi, mut ci) = (0usize, 0usize);
        for p in t.params { match p.kind { PKind::Color => { map.push((format!("c_{}", p.key), format!("u.col[{ci}].rgb"))); ci += 1; } _ => { map.push((format!("p_{}", p.key), format!("u.p[{}][{}]", fi / 4, fi % 4))); fi += 1; } } }
    }
    let toks = lex(src); let mut out = String::new(); let mut i = 0; let mut depth = 0i32;
    let next_nonws = |mut j: usize| -> Option<usize> { while j < toks.len() { if !matches!(toks[j], Tok::Ws(_)) { return Some(j); } j += 1; } None };
    let mut prev_const = false;
    while i < toks.len() {
        match &toks[i] {
            Tok::Ws(w) => { out.push_str(w); i += 1; }
            Tok::Other(o) => { if o == "{" { depth += 1; } if o == "}" { depth -= 1; } out.push_str(o); i += 1; }
            Tok::Id(id) => {
                if id == "const" { prev_const = true; i += 1; while i < toks.len() && matches!(toks[i], Tok::Ws(_)) { i += 1; } continue; }
                if is_type(id) {
                    let n1 = next_nonws(i + 1);
                    match n1.map(|j| &toks[j]) {
                        Some(Tok::Id(name)) => { // declaration or function definition
                            let j = n1.unwrap(); let n2 = next_nonws(j + 1);
                            match n2.map(|k| &toks[k]) {
                                Some(Tok::Other(o)) if o == "(" && depth == 0 => {
                                    let mut k = n2.unwrap() + 1; let mut params = vec![]; let mut cur: Vec<String> = vec![];
                                    while k < toks.len() { match &toks[k] { Tok::Other(o) if o == ")" => break, Tok::Other(o) if o == "," => { params.push(cur.clone()); cur.clear(); } Tok::Id(x) => cur.push(x.clone()), _ => {} } k += 1; }
                                    if !cur.is_empty() { params.push(cur); }
                                    let ps: Vec<String> = params.iter().map(|p| format!("{}: {}", p[1], wty(&p[0]))).collect();
                                    out.push_str(&format!("fn {}({}) -> {}", name, ps.join(", "), wty(id))); i = k + 1; continue;
                                }
                                Some(Tok::Other(o)) if o == "=" || o == ";" => {
                                    if prev_const { out.push_str(&format!("const {name}: {}", wty(id))); } else { out.push_str(&format!("var {name}: {}", wty(id))); }
                                    prev_const = false; i = j + 1; continue;
                                }
                                _ => {}
                            }
                        }
                        Some(Tok::Other(o)) if o == "(" => { // constructor / cast
                            out.push_str(&match id.as_str() { "float" => "f32".to_string(), "int" => "i32".to_string(), "uint" => "u32".to_string(), v => format!("{v}<f32>") }); i += 1; continue;
                        }
                        _ => {}
                    }
                    out.push_str(&wty(id)); i += 1; continue;
                }
                match map.iter().find(|(a, _)| a == id) { Some((_, b)) => out.push_str(b), None => out.push_str(id) }
                i += 1;
            }
        }
    }
    out
}

const WGSL_HEAD: &str = r#"
const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318531;
struct U { res: vec2<f32>, time: f32, amount: f32, light: vec2<f32>, lp: vec2<f32>, bm: vec4<f32>, col: array<vec4<f32>, 2>, p: array<vec4<f32>, 6> };
@group(0) @binding(0) var<uniform> u: U;
var<private> g_time: f32;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var src_t: texture_2d<f32>;
@group(0) @binding(3) var base_t: texture_2d<f32>;
fn pm(c: vec4<f32>, straight: bool) -> vec4<f32> { if (straight) { return vec4<f32>(c.rgb * c.a, c.a); } return c; }
fn tex(uv: vec2<f32>) -> vec4<f32> { return pm(textureSampleLevel(src_t, samp, uv, 0.0), u.bm.z > 0.5); }
fn tex_base(uv: vec2<f32>) -> vec4<f32> { return pm(textureSampleLevel(base_t, samp, uv, 0.0), u.bm.z > 0.5); }
fn angle2(y: f32, x: f32) -> f32 { return atan2(y, x); }
fn fmodf(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }
fn outc(c: vec4<f32>) -> vec4<f32> { if (u.bm.w > 0.5) { var o = c; if (c.a > 0.0001) { o = vec4<f32>(c.rgb / c.a, c.a); } return o; } return c; }
"#;
const WGSL_TAIL: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
  var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: VOut; o.pos = vec4<f32>(p[i], 0.0, 1.0); return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> {
  let uv = v.pos.xy / u.res; let c = tex(uv);
  g_time = u.time; var r = effect(uv, c);
  XFADE
  return outc(combine(c, r));
}
@fragment fn fs_comp(v: VOut) -> @location(0) vec4<f32> {
  let uv = v.pos.xy / u.res; let b = tex_base(uv); let r = tex(uv);
  return outc(combine(b, r));
}
"#;
pub const IDENTITY: &str = "vec4 effect(vec2 uv, vec4 c) { return c; }";

/// Complete WGSL module (entry points `vs`, `fs`, `fs_comp`) of one template.
pub fn wgsl_module(t: Option<&Template>) -> String {
    let body = t.map(|t| t.code).unwrap_or(IDENTITY);
    let tail = WGSL_TAIL.replace("XFADE", if loop_native(body) { "" } else { XFADE_WGSL });
    format!("{WGSL_HEAD}\n{}\n{}\n{tail}", to_wgsl(PRELUDE, None), to_wgsl(body, t))
}
/// Templates that reference `LOOP` themselves wrap their own frame/phase indices; all others get a generic end-of-loop crossfade.
pub fn loop_native(code: &str) -> bool { code.contains("LOOP") || code.contains("framei(") }
/// Fraction of the loop (at its end) over which the loop crossfades back into the start.
pub const XFADE_FRAC: f32 = 0.3;
const XFADE_WGSL: &str = "if (u.lp.x > 0.0) { let xf = u.lp.x * 0.3; let w = clamp((u.time - (u.lp.x - xf)) / xf, 0.0, 1.0); if (w > 0.0) { g_time = u.time - u.lp.x; let r2 = effect(uv, c); r = mix(r, r2, w * w * (3.0 - 2.0 * w)); } }";

/// Godot 4 `canvas_item` shader (screen-texture based: put it on a full-rect `ColorRect` in a `CanvasLayer`).
/// `values` (item) bakes the current parameter values in as uniform defaults.
pub fn godot_shader(t: &Template, item: &super::stack::FxItem, title: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("// {title} - generated by Kiln (Screen FX: {}).\n// Put this on a full-rect ColorRect inside a CanvasLayer; it reads the screen behind it (hint_screen_texture).\nshader_type canvas_item;\n\n", t.label));
    s.push_str("uniform sampler2D fx_screen : hint_screen_texture, repeat_disable, filter_linear;\n");
    s.push_str(&format!("uniform float fx_amount : hint_range(0.0, 1.0) = {};\n", f(item.amount)));
    s.push_str(&format!("uniform float fx_blend : hint_range(0.0, 8.0, 1.0) = {};  // 0 normal 1 add 2 screen 3 multiply 4 overlay 5 soft light 6 lighten 7 darken 8 difference\n", f(item.blend as f32)));
    s.push_str(&format!("uniform float fx_mask : hint_range(0.0, 2.0, 1.0) = {};  // 0 everywhere, 1 only on content, 2 only behind content\n", f(item.mask as f32)));
    s.push_str(&format!("uniform float fx_play : hint_range(0.0, 1.0, 1.0) = {};  // 1 = animate with TIME, 0 = hold the frame at fx_offset\nuniform float fx_speed : hint_range(0.0, 8.0) = {};  // animation speed multiplier\nuniform float fx_offset = {};  // time offset in seconds\nuniform float fx_loop : hint_range(0.0, 120.0) = {};  // loop length in seconds (0 = no loop; time wraps, unlike Kiln exports there is no end crossfade here)\n", f(item.play as u32 as f32), f(item.tspeed), f(item.toffset), f(item.tloop)));
    let l = item.light.unwrap_or(t.light);
    s.push_str(&format!("uniform vec2 light_pos = vec2({}, {});\n", f(l[0]), f(l[1])));
    for p in t.params { match p.kind {
        PKind::Color => { let c = item.colors.get(p.key).copied().unwrap_or(p.color); s.push_str(&format!("uniform vec3 c_{} : source_color = vec3({}, {}, {});  // {}\n", p.key, f(c[0]), f(c[1]), f(c[2]), p.label)); }
        _ => { let v = item.params.get(p.key).copied().unwrap_or(p.def); s.push_str(&format!("uniform float p_{} : hint_range({}, {}) = {};  // {}\n", p.key, f(p.min), f(p.max), f(v), p.label)); }
    } }
    s.push_str("\nfloat fx_clock() { float t = TIME * fx_speed * fx_play + fx_offset; if (fx_loop > 0.0) { t = mod(t, fx_loop); } return t; }\n#define g_time fx_clock()\nvec2 fx_res() { return vec2(textureSize(fx_screen, 0)); }\n");
    s.push_str("vec4 tex(vec2 uv) { vec4 c = textureLod(fx_screen, uv, 0.0); return vec4(c.rgb * c.a, c.a); }\n");
    s.push_str("vec4 tex_base(vec2 uv) { return tex(uv); }\nfloat angle2(float y, float x) { return atan(y, x); }\nfloat fmodf(float x, float y) { return x - y * floor(x / y); }\n\n");
    let tok = |src: &str| -> String { let mut o = String::new(); for t in lex(src) { match t { Tok::Id(x) => o.push_str(match x.as_str() { "RES" => "fx_res()", "TIME" => "g_time", "LOOP" => "fx_loop", "AMOUNT" => "fx_amount", "LIGHT" => "light_pos", "BLENDMODE" => "fx_blend", "MASKMODE" => "fx_mask", y => y }), Tok::Other(x) | Tok::Ws(x) => o.push_str(&x) } } o };
    s.push_str(tok(PRELUDE).trim_start());
    s.push('\n'); s.push_str(&tok(t.code)); s.push('\n');
    s.push_str(&format!("\nvoid fragment() {{\n\tvec2 uv = SCREEN_UV;\n\tvec4 c = tex(uv);\n\tvec4 r = effect(uv, c);\n\tvec4 o = combine(c, r);\n\tCOLOR = vec4(o.rgb / max(o.a, 0.0001), o.a);\n}}\n"));
    s
}
/// One effect layer for the Godot export: its active effects plus how Kiln composites the layer (opacity, blend mode, "mask by alpha") and which mask channel limits it.
pub struct SpatialGroup<'a> { pub items: Vec<(&'a Template, &'a super::stack::FxItem)>, pub mask: Option<usize>, pub opacity: f32, pub blend: u32, pub alpha_mask: bool }
/// One Godot 4 `spatial` shader that runs every effect layer in order on a full-screen quad: the quad ignores the camera (`POSITION = vec4(VERTEX.xy, 1, 1)`), reads the
/// rendered 3D scene through `hint_screen_texture` and replaces it with the processed picture. Pixels without geometry count as transparent while the effects run (like the
/// empty canvas in Kiln) and the result is laid over the real sky. Effects see each other because they are chained inside this one shader (separate quads would all read the
/// same, unprocessed screen copy). The picture is processed in gamma space like in Kiln, and each layer is composited with its opacity / blend mode like Kiln's compositor does.
pub fn godot_spatial_stack(groups: &[SpatialGroup], title: &str) -> String {
    let flat: Vec<(&Template, &super::stack::FxItem)> = groups.iter().flat_map(|g| g.items.iter().copied()).collect();
    let mut s = String::new();
    s.push_str(&format!("// {title} - generated by Kiln (live screen effects, {} effect(s) in {} layer(s)).\n// Used by kiln_fx.gd on the Kiln_FX quad of the .glb; it reads the 3D scene behind it (hint_screen_texture).\nshader_type spatial;\nrender_mode unshaded, blend_mix, depth_test_disabled, depth_draw_never, cull_disabled;\n\n", flat.len(), groups.len()));
    s.push_str("uniform sampler2D fx_screen : hint_screen_texture, repeat_disable, filter_linear;\n// where each effect layer shows: its mask drawn in Kiln (channel 0 = red, 1 = green, 2 = blue; white = everywhere); set by kiln_fx.gd from the .glb\nuniform sampler2D fx_masks : filter_linear, repeat_disable, hint_default_white;\n");
    s.push_str("// 1 when the screen texture is linear (Forward+ / Mobile), 0 when it is already sRGB (Compatibility): kiln_fx.gd sets it\nuniform float fx_linear = 1.0;\n");
    s.push_str("// pixels without geometry (the sky) count as transparent while the effects run, like the empty canvas in Kiln, and the result is laid over the real sky afterwards\nuniform sampler2D fx_depth : hint_depth_texture, repeat_disable, filter_nearest;\nuniform float fx_far = 0.0;   // depth value of the far plane: 0 in Forward+ / Mobile (reversed Z)\n// the Compatibility renderer gives no depth texture: there the sky is recognised by its colour (the flat background colour; -1 = unknown, nothing is treated as empty)\nuniform float fx_use_depth = 1.0;\nuniform vec3 fx_sky = vec3(-1.0);\n");
    for (n, g) in groups.iter().enumerate() { let n = n + 1; s.push_str(&format!("uniform float g{n}_opacity = {};\nuniform float g{n}_blend = {};\nuniform float g{n}_mask = {};\n", f(g.opacity), f(g.blend as f32), f(g.alpha_mask as u32 as f32))); }
    for (k, (t, item)) in flat.iter().enumerate() { let k = k + 1;
        s.push_str(&format!("uniform float f{k}_amount : hint_range(0.0, 1.0) = {};\nuniform float f{k}_blend = {};\nuniform float f{k}_mask = {};\n", f(item.amount), f(item.blend as f32), f(item.mask as f32)));
        let l = item.light.unwrap_or(t.light); s.push_str(&format!("uniform vec2 f{k}_light = vec2({}, {});\n", f(l[0]), f(l[1])));
        for p in t.params { match p.kind {
            PKind::Color => { let c = item.colors.get(p.key).copied().unwrap_or(p.color); s.push_str(&format!("uniform vec3 c{k}_{} : source_color = vec3({}, {}, {});  // {}\n", p.key, f(c[0]), f(c[1]), f(c[2]), p.label)); }
            _ => { let v = item.params.get(p.key).copied().unwrap_or(p.def); s.push_str(&format!("uniform float p{k}_{} = {};  // {}\n", p.key, f(v), p.label)); } } } }
    s.push_str("\nvoid vertex() {\n\tPOSITION = vec4(VERTEX.xy, 1.0, 1.0);\n}\n\n");
    s.push_str("#define g_time TIME\nfloat fx_mask_at(vec2 uv, int ch) { vec3 m = textureLod(fx_masks, uv, 0.0).rgb; if (ch == 0) { return m.r; } if (ch == 1) { return m.g; } return m.b; }\nvec2 fx_res() { return vec2(textureSize(fx_screen, 0)); }\n");
    s.push_str("// colour settings (source_color) arrive linear in Forward+ / Mobile; the effect code works on gamma-space numbers like Kiln\nvec3 fx_col(vec3 c) { return mix(c, pow(c, vec3(1.0 / 2.2)), fx_linear); }\nvec3 fx_enc(vec3 c) { vec3 r = clamp(c, vec3(0.0), vec3(1.0)); return mix(r, pow(r, vec3(1.0 / 2.2)), fx_linear); }\nbool fx_empty(vec2 uv) { if (fx_use_depth > 0.5) { return abs(textureLod(fx_depth, uv, 0.0).r - fx_far) < 0.00001; } vec3 s = textureLod(fx_screen, uv, 0.0).rgb; return fx_sky.r >= 0.0 && distance(s, fx_sky) < 0.004; }\nvec4 tex(vec2 uv) { if (fx_empty(uv)) { return vec4(0.0); } return vec4(fx_enc(textureLod(fx_screen, uv, 0.0).rgb), 1.0); }\n");
    s.push_str("vec4 tex_base(vec2 uv) { return tex(uv); }\nfloat angle2(float y, float x) { return atan(y, x); }\nfloat fmodf(float x, float y) { return x - y * floor(x / y); }\n\n");
    let tok = |src: &str, k: usize, texf: &str, basef: &str| -> String { let mut o = String::new(); for t in lex(src) { match t {
        Tok::Id(x) => { let m: String = match x.as_str() { "tex" if k > 0 => texf.to_string(), "tex_base" if k > 0 => basef.to_string(), "RES" => "fx_res()".into(), "TIME" => "g_time".into(), "LOOP" => "0.0".into(),
            "AMOUNT" if k > 0 => format!("f{k}_amount"), "LIGHT" if k > 0 => format!("f{k}_light"), "BLENDMODE" if k > 0 => format!("f{k}_blend"), "MASKMODE" if k > 0 => format!("f{k}_mask"), "AMOUNT" => "fx_amount".into(), "BLENDMODE" => "fx_blend".into(), "MASKMODE" => "fx_mask".into(),
            "effect" if k > 0 => format!("effect{k}"), y if k > 0 && y.starts_with("p_") => format!("p{k}_{}", &y[2..]), y if k > 0 && y.starts_with("c_") => format!("fx_col(c{k}_{})", &y[2..]), y => y.to_string() }; o.push_str(&m); }
        Tok::Other(x) | Tok::Ws(x) => o.push_str(&x) } } o };
    // Godot shaders have no global variables: the per-effect settings reach combine() as arguments
    let prelude = tok(PRELUDE, 0, "tex", "tex_base").replace("vec4 combine(vec4 c, vec4 r)", "vec4 combine(vec4 c, vec4 r, float fx_amount, float fx_blend, float fx_mask)"); s.push_str(prelude.trim_start()); s.push('\n');
    // Every effect reads the picture as left by the effects before it (bloom must see the aurora, like in Kiln's compositor): each step is a function `stN(uv)` that
    // runs the previous steps. An effect that samples neighbours calls its predecessor many times, so it only reads steps that contain no other neighbour-sampling effect
    // (otherwise the work multiplies); after a second such effect the approximation falls back to the last step without one.
    let samples = |code: &str| code.match_indices("tex(").any(|(i, _)| !code[i + 4..].starts_with("uv)"));
    let (mut cur, mut cur_depth, mut zero, mut sidx, mut k) = ("tex".to_string(), 0usize, "tex".to_string(), 0usize, 0usize);
    for (n, g) in groups.iter().enumerate() { let n = n + 1; let (gstart, gstart_depth) = (cur.clone(), cur_depth);
        for (t, _) in &g.items { k += 1; sidx += 1; let smp = samples(t.code);
            let texf = if !smp || cur_depth == 0 { cur.clone() } else { zero.clone() }; let basef = if gstart_depth == 0 { gstart.clone() } else { zero.clone() };
            s.push_str(&format!("// ---- {}\n", t.label)); s.push_str(&tok(t.code, k, &texf, &basef)); s.push('\n');
            let name = format!("st{sidx}");
            s.push_str(&format!("vec4 {name}(vec2 uv) {{ vec4 c = {cur}(uv); return combine(c, effect{k}(uv, c), f{k}_amount, f{k}_blend, f{k}_mask); }}\n\n"));
            cur_depth += smp as usize; if cur_depth == 0 { zero = name.clone(); } cur = name; }
        // the layer itself: opacity, blend mode, mask by alpha (Kiln's compositor does the same), then its drawn mask
        sidx += 1; let name = format!("st{sidx}"); let msk = match g.mask { Some(ch) => format!(" c = mix(base, c, fx_mask_at(uv, {ch}));"), None => String::new() };
        s.push_str(&format!("vec4 {name}(vec2 uv) {{ vec4 base = {gstart}(uv); vec4 c = {cur}(uv); c = combine(base, c, g{n}_opacity, g{n}_blend, g{n}_mask);{msk} return c; }}\n\n"));
        if cur_depth == 0 { zero = name.clone(); } cur = name; }
    s.push_str(&format!("\nvoid fragment() {{\n\tvec2 uv = SCREEN_UV;\n\tvec4 c = {cur}(uv);\n"));
    s.push_str("\tvec3 o = clamp(c.rgb + fx_enc(textureLod(fx_screen, uv, 0.0).rgb) * (1.0 - c.a), vec3(0.0), vec3(1.0));   // premultiplied result over the sky\n\tALBEDO = mix(o + 0.025 * max(vec3(1.0) - o / 0.25, vec3(0.0)), pow(o, vec3(2.2)), fx_linear);   // Forward+ / Mobile write linear colour; Compatibility writes the screen colour as it is, but darkens values below ~0.2 a little, which the first term pre-compensates\n\tALPHA = 1.0;\n}\n");
    s
}
fn f(v: f32) -> String { if v.fract() == 0.0 { format!("{v:.1}") } else { format!("{v}") } }
