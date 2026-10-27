//! WGSL translation of an effect stack for the live preview (mirror of the web app's `buildGLSL`).
//! One module per stack *structure*: parameter values are never baked into the text, they live in the uniform block
//! (`HEAD` floats of fixed header, then one vec4 slot per enabled parameter, in `Wgsl::specs` order).
use super::def::*;
use serde_json::Value;

/// Floats in the fixed uniform header: proj, mv, model (3 x mat4), tint, fog colour (+on flag), misc (time, fog near, fog far, vertex-colour demo).
pub const HEAD: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alpha { Opaque, Cutout, Blend, Add }

pub struct Wgsl { pub src: String, pub specs: Vec<Spec>, pub alpha: Alpha, pub cull_none: bool }
impl Wgsl {
    /// Pipeline identity: rebuild the render pipeline only when this changes.
    pub fn key(&self) -> String { format!("{:?}|{}|{}", self.alpha, self.cull_none, self.src) }
    /// Number of floats of the whole uniform block.
    pub fn floats(&self) -> usize { HEAD + 4 * self.specs.len() }
    /// Write the parameter slots into `buf[HEAD..]`.
    pub fn write_params(&self, buf: &mut [f32]) {
        for (i, s) in self.specs.iter().enumerate() {
            let o = HEAD + i * 4; let n = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
            match s.param.kind {
                Kind::Color => { let c = hex_rgb(s.value.as_str().unwrap_or("")); buf[o] = c[0] as f32; buf[o + 1] = c[1] as f32; buf[o + 2] = c[2] as f32; }
                Kind::Vec2 { .. } => { let a = s.value.as_array().cloned().unwrap_or_default(); buf[o] = a.first().map_or(0.0, n); buf[o + 1] = a.get(1).map_or(0.0, n); }
                Kind::Int { .. } => buf[o] = n(&s.value).round(),
                _ => buf[o] = n(&s.value),
            }
        }
    }
}

fn wf(n: f64) -> String { if n.fract() == 0.0 { format!("{n:.1}") } else { format!("{n}") } }

pub fn build_wgsl(def: &ShaderDef) -> Wgsl {
    let r = def.resolve(); let b = &r["base"]; let un = b.b("unshaded"); let sp = specs(def);
    let on = |k: &str| r[k].on;
    let alpha = match b.s("alpha") { "cutout" => Alpha::Cutout, "blend" => Alpha::Blend, "add" => Alpha::Add, _ => Alpha::Opaque };

    let mut s = String::new();
    s.push_str("struct UBlock {\n  proj: mat4x4<f32>,\n  mv: mat4x4<f32>,\n  model: mat4x4<f32>,\n  tint: vec4<f32>,\n  fogc: vec4<f32>,\n  misc: vec4<f32>,\n");
    for x in &sp { s.push_str(&format!("  {}: vec4<f32>,\n", x.name)); }
    s.push_str("};\n@group(0) @binding(0) var<uniform> U: UBlock;\n@group(0) @binding(1) var t_map: texture_2d<f32>;\n@group(0) @binding(2) var t_samp: sampler;\n\n");
    s.push_str("struct VIn { @location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) color: vec3<f32> };\n");
    s.push_str("struct VOut {\n  @builtin(position) clip: vec4<f32>,\n  @location(0) uv: vec2<f32>,\n  @location(1) uva: vec2<f32>,\n  @location(2) wa: f32,\n  @location(3) vn: vec3<f32>,\n  @location(4) vp: vec3<f32>,\n  @location(5) wp: vec3<f32>,\n  @location(6) wn: vec3<f32>,\n  @location(7) col: vec3<f32>,\n  @location(8) fogd: f32,\n};\n\n");
    // parameter prelude (same text in both stages)
    let mut pre = String::new();
    for x in &sp {
        let n = &x.name;
        match x.param.kind {
            Kind::Vec2 { .. } => pre.push_str(&format!("  let {n} = U.{n}.xy;\n")),
            Kind::Color => pre.push_str(&format!("  let {n} = U.{n}.rgb;\n")),
            _ => pre.push_str(&format!("  let {n} = U.{n}.x;\n")),
        }
    }
    // ---- vertex
    s.push_str("@vertex\nfn vs(v: VIn) -> VOut {\n");
    s.push_str(&pre);
    s.push_str("  let time = U.misc.x;\n  var pos = v.position;\n  var vc = vec3<f32>(1.0);\n  if (U.misc.w > 0.5) { vc = v.color; }\n");
    if on("wave") { s.push_str("  pos.y += sin(pos.x * wave_freq + time * wave_speed) * wave_amp + cos(pos.z * wave_freq * 0.8 + time * wave_speed * 1.3) * wave_amp;\n"); }
    if on("wind") {
        let m = match r["wind"].s("mask") { "height" => "max(pos.y, 0.0)", "vertex_red" => "vc.r", _ => "1.0" };
        s.push_str(&format!("  let wind_m = {m};\n  let wind_ph = time * wind_speed + (pos.x + pos.z) * wind_scale;\n  pos.x += sin(wind_ph) * wind_strength * wind_m;\n  pos.z += cos(wind_ph * 0.8) * wind_strength * 0.5 * wind_m;\n"));
    }
    s.push_str("  let mv4 = U.mv * vec4<f32>(pos, 1.0);\n  var clip = U.proj * mv4;\n");
    if on("psx_snap") {
        s.push_str("  if (clip.w > 0.001) {\n    let ndc = clip.xyz / clip.w;\n    let grid = psx_snap_res * 0.5;\n    let sn = floor(ndc.xy * grid + vec2<f32>(0.5)) / grid;\n    clip = vec4<f32>(vec3<f32>(sn, ndc.z) * clip.w, clip.w);\n  }\n");
    }
    s.push_str("  var o: VOut;\n  o.clip = clip;\n  o.uv = v.uv;\n  o.uva = v.uv * clip.w;\n  o.wa = clip.w;\n  o.vn = normalize((U.mv * vec4<f32>(v.normal, 0.0)).xyz);\n  o.vp = mv4.xyz;\n");
    s.push_str("  o.wp = (U.model * vec4<f32>(pos, 1.0)).xyz;\n  o.wn = (U.model * vec4<f32>(v.normal, 0.0)).xyz;\n  o.col = vc;\n  o.fogd = -mv4.z;\n  return o;\n}\n\n");
    // ---- fragment
    if on("quantize") {
        s.push_str("fn dither2(a: vec2<f32>) -> f32 { let b = floor(a); return fract(b.x / 2.0 + b.y * b.y * 0.75); }\nfn dither4(a: vec2<f32>) -> f32 { return dither2(0.5 * a) * 0.25 + dither2(a); }\n");
    }
    s.push_str("fn tex_at(c: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t_map, t_samp, vec2<f32>(c.x, 1.0 - c.y), 0.0); }\n\n");
    s.push_str("@fragment\nfn fs(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {\n");
    s.push_str(&pre);
    s.push_str("  let time = U.misc.x;\n");
    s.push_str(&format!("  var uv = {};\n", if on("affine") { "i.uva / i.wa" } else { "i.uv" }));
    if on("uv_anim") { s.push_str("  let uv_mul = uv_anim_tile;\n  let uv_off = uv_anim_scroll * time;\n  uv = uv * uv_mul + uv_off;\n"); }
    else if on("triplanar") { s.push_str("  let uv_mul = vec2<f32>(1.0);\n  let uv_off = vec2<f32>(0.0);\n"); }
    if on("triplanar") {
        s.push_str("  let wpos = i.wp;\n  var tw = pow(abs(normalize(i.wn)), vec3<f32>(triplanar_sharp));\n  tw = tw / (tw.x + tw.y + tw.z);\n  let tk = vec2<f32>(triplanar_scale) * uv_mul;\n");
        s.push_str("  let tex = tex_at(wpos.zy * tk + uv_off) * tw.x + tex_at(wpos.xz * tk + uv_off) * tw.y + tex_at(wpos.xy * tk + uv_off) * tw.z;\n");
    } else { s.push_str("  let tex = tex_at(uv);\n"); }
    s.push_str("  var col = tex * U.tint;\n");
    if b.b("vertexColor") { s.push_str("  col = vec4<f32>(col.rgb * i.col, col.a);\n"); }
    if on("quantize") {
        s.push_str("  let q_l = quantize_levels - 1.0;\n  col = vec4<f32>(floor(col.rgb * q_l + vec3<f32>(0.5 + (dither4(i.clip.xy) - 0.5) * quantize_dither)) / q_l, col.a);\n");
    }
    s.push_str("  var emit = vec3<f32>(0.0);\n");
    if on("emission") { s.push_str(&format!("  emit += emission_color * emission_energy * (1.0 - emission_pulse + emission_pulse * (0.5 + 0.5 * sin(time * emission_speed))){};\n", if r["emission"].b("use_tex") { " * tex.rgb" } else { "" })); }
    if on("rim") { s.push_str("  emit += rim_color * rim_intensity * pow(1.0 - clamp(dot(normalize(i.vn), normalize(-i.vp)), 0.0, 1.0), rim_power);\n"); }
    if !un {
        s.push_str("  var n = normalize(i.vn);\n  if (!front) { n = -n; }\n  var d = clamp(dot(n, normalize(vec3<f32>(0.4, 0.7, 0.6))), 0.0, 1.0);\n");
        if on("toon") { s.push_str("  let st = toon_steps;\n  d = min(floor(d * st) / (st - 1.0), 1.0);\n"); }
        s.push_str("  var rgb = col.rgb * (0.3 + 0.7 * d) + emit;\n");
    } else { s.push_str("  var rgb = col.rgb + emit;\n"); }
    let a = match alpha { Alpha::Opaque => "1.0".to_string(), Alpha::Cutout => { s.push_str("  if (col.a < base_cutoff) { discard; }\n"); "col.a".into() } _ => "col.a * base_opacity".into() };
    if b.b("fog") { s.push_str("  if (U.fogc.w > 0.5) {\n    let ff = smoothstep(U.misc.y, U.misc.z, i.fogd);\n    rgb = mix(rgb, U.fogc.rgb, ff);\n  }\n"); }
    s.push_str(&format!("  return vec4<f32>(rgb, {a});\n}}\n"));
    let _ = wf;
    Wgsl { src: s, specs: sp, alpha, cull_none: b.s("cull") == "none" }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn validate(src: &str) -> Result<(), String> {
        let m = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).map_err(|e| format!("{e:?}"))?; Ok(())
    }
    #[test] fn presets_and_all_effect_combos_validate() {
        for (k, _) in PRESETS { let d = ShaderDef::new(k, k); let w = build_wgsl(&d); validate(&w.src).unwrap_or_else(|e| panic!("{k}: {e}\n{}", w.src)); }
        for alpha in ["opaque", "cutout", "blend", "add"] { for lit in [false, true] { for mask in ["height", "vertex_red", "none"] { for cull in ["back", "none"] {
            let mut d = ShaderDef::new("all", "psx");
            for ef in effects() { d.set(ef.key, "on", true.into()); }
            d.set("base", "alpha", alpha.into()); d.set("base", "unshaded", (!lit).into()); d.set("wind", "mask", mask.into()); d.set("base", "cull", cull.into());
            let w = build_wgsl(&d); validate(&w.src).unwrap_or_else(|e| panic!("{alpha} {lit}: {e}\n{}", w.src));
        } } } }
        // every effect alone
        for ef in effects() { let mut d = ShaderDef::new("one", "plain"); d.set(ef.key, "on", true.into()); let w = build_wgsl(&d); validate(&w.src).unwrap_or_else(|e| panic!("{}: {e}\n{}", ef.key, w.src)); }
    }
    #[test] fn params_are_not_baked_into_the_module() {
        let mut d = ShaderDef::new("w", "water"); let a = build_wgsl(&d).key();
        d.set("wave", "amp", 1.5.into()); d.set("uv_anim", "scroll", serde_json::json!([3, 4])); assert_eq!(a, build_wgsl(&d).key());
        d.set("wave", "on", false.into()); assert_ne!(a, build_wgsl(&d).key());
    }
}
