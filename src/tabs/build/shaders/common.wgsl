struct Globals {
  view_proj: mat4x4<f32>,
  inv_view_proj: mat4x4<f32>,
  eye: vec4<f32>,      // xyz, w = 1 for orthographic
  psx: vec4<f32>,      // on, half-res x, half-res y, shading (0 tex+lit, 1 unlit, 2 flat)
  screen: vec4<f32>,   // width, height (px), grid size, grid plane axis (0 x, 1 y, 2 z)
  sun_dir: vec4<f32>,  // xyz = direction towards the light, w = 1 in game-lighting mode
  sun_col: vec4<f32>,
  amb_col: vec4<f32>,
  fog_col: vec4<f32>,  // rgb, on
  fog_p: vec4<f32>,    // near, far, density, mode (0 linear, 1 exp)
  counts: vec4<f32>,   // n_lights, grid on, work plane offset, 0
  lp: array<vec4<f32>, 16>,  // xyz position, w range
  lc: array<vec4<f32>, 16>,  // rgb * energy, w kind (0 omni, 1 spot)
  ld: array<vec4<f32>, 16>,  // xyz spot direction, w cos(angle)
  post: vec4<f32>,     // tonemap mode, glow intensity, 0, 0
  sky_top: vec4<f32>, sky_hor: vec4<f32>, sky_gnd: vec4<f32>,
  view: mat4x4<f32>, proj: mat4x4<f32>,
  fog2: vec4<f32>,     // sun scatter, aerial perspective, sky affect, depth strength
  fog3: vec4<f32>,     // height, height density, depth curve, number of fog walls
  vol0: vec4<f32>,     // volumetric albedo, density
  vol1: vec4<f32>,     // volumetric emission, length
  vol2: vec4<f32>,     // anisotropy, ambient inject, sky affect, on
  vol3: vec4<f32>,     // sun colour x energy x pi (Godot's light units), 1 = walls are unlit (Unity)
  fv_inv: array<mat4x4<f32>, 8>,  // world to a unit shape centred on the origin
  fv_col: array<vec4<f32>, 8>,    // albedo, density
  fv_emi: array<vec4<f32>, 8>,    // emission, shape (0 box, 1 ellipsoid, 2 cylinder, 3 cone)
  fv_ext: array<vec4<f32>, 8>,    // height falloff, edge softness, object y, 0
  post2: vec4<f32>,    // exposure, brightness, contrast, saturation
  bg: vec4<f32>,       // background colour or sky energy (w: 0 sky, 1 this colour)
};
struct Inst { model: mat4x4<f32>, nrm: mat4x4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> insts: array<Inst>;
@group(0) @binding(2) var samp: sampler;
fn sky_gradient(d: vec3<f32>) -> vec3<f32> {
  if (d.y >= 0.0) { return mix(g.sky_hor.rgb, g.sky_top.rgb, 1.0 - pow(max(1.0 - d.y, 0.0), 1.0 / 0.15)); }
  return mix(g.sky_hor.rgb, g.sky_gnd.rgb, 1.0 - pow(max(1.0 + d.y, 0.0), 1.0 / 0.05));
}
// the colour fog fades to, from Godot's fog_process
fn fog_tint(view: vec3<f32>) -> vec3<f32> {
  var c = g.fog_col.rgb;
  if (g.fog2.y > 0.0) { c = mix(c, sky_gradient(view), g.fog2.y); }
  if (g.fog2.x > 0.0 && g.sun_dir.w > 0.5) { c += g.sun_col.rgb * pow(max(dot(view, g.sun_dir.xyz), 0.0), 8.0) * g.fog2.x; }
  return c;
}
fn normal_fog(c: vec3<f32>, p: vec3<f32>, d: f32, view: vec3<f32>) -> vec3<f32> {
  if (g.fog_col.w < 0.5) { return c; }
  var f = 0.0; let mode = g.fog_p.w;
  if (mode < 0.5) { f = pow(smoothstep(g.fog_p.x, max(g.fog_p.y, g.fog_p.x + 0.001), d), g.fog3.z) * g.fog2.w; }   // Godot's depth fog
  else if (mode < 1.5) { f = 1.0 - exp(min(0.0, -d * g.fog_p.z)); }
  else if (mode < 2.5) { let k = d * g.fog_p.z; f = 1.0 - exp(-k * k); }   // Unity's exponential squared
  else { f = clamp((d - g.fog_p.x) / max(g.fog_p.y - g.fog_p.x, 0.001), 0.0, 1.0); }   // Unity's linear fog
  if (abs(g.fog3.y) >= 0.0001) { f = max(f, 1.0 - exp(min(0.0, (p.y - g.fog3.x) * g.fog3.y))); }
  return mix(c, fog_tint(view), f);
}
// the phase function of Godot's volumetric fog
fn henyey_greenstein(cos_t: f32, k: f32) -> f32 { let s = k * k; return (1.0 - s) / (12.566371 * pow(1.0 + s - 2.0 * k * cos_t, 1.5)); }
fn fog_lit(albedo: vec3<f32>, emission: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
  var light = g.amb_col.rgb / 1.6 * g.vol2.y;
  if (g.sun_dir.w > 0.5) { light += g.vol3.rgb * henyey_greenstein(dot(view, g.sun_dir.xyz), g.vol2.x); }
  return albedo * light + emission;
}
// where the eye-to-point segment (t 0..1, in the shape's unit space) runs through the shape; x > y = it misses
fn shape_span(ro: vec3<f32>, rd: vec3<f32>, kind: f32) -> vec2<f32> {
  let miss = vec2<f32>(1.0, 0.0);
  if (kind < 0.5) { let a = (-0.5 - ro) / rd; let b = (0.5 - ro) / rd; let lo = min(a, b); let hi = max(a, b); return vec2<f32>(max(max(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z)); }
  if (kind < 1.5) { let a = dot(rd, rd); let b = dot(ro, rd); let h = b * b - a * (dot(ro, ro) - 0.25); if (h <= 0.0) { return miss; } let r = sqrt(h); return vec2<f32>((-b - r) / a, (-b + r) / a); }
  // cylinder and cone: a quadratic around y, cut by the two caps
  let ta = (-0.5 - ro.y) / rd.y; let tb = (0.5 - ro.y) / rd.y; let caps = vec2<f32>(min(ta, tb), max(ta, tb));
  var a = rd.x * rd.x + rd.z * rd.z; var b = ro.x * rd.x + ro.z * rd.z; var c = ro.x * ro.x + ro.z * ro.z - 0.25;
  if (kind > 2.5) { let k = 0.25; let y = ro.y - 0.5; a -= k * rd.y * rd.y; b -= k * y * rd.y; c = ro.x * ro.x + ro.z * ro.z - k * y * y; }
  if (abs(a) < 0.000001) { return caps; }
  let h = b * b - a * c; if (h <= 0.0) { return miss; } let r = sqrt(h); var t0 = (-b - r) / a; var t1 = (-b + r) / a;
  if (kind > 2.5) {
    if (t0 > t1) { let t = t0; t0 = t1; t1 = t; }
    if (ro.y + rd.y * t0 > 0.5) { t0 = t1; t1 = 1000000.0; }   // the mirrored cone above the tip
    else if (ro.y + rd.y * t1 > 0.5) { t1 = t0; t0 = -1000000.0; }
  }
  return vec2<f32>(max(t0, caps.x), min(t1, caps.y));
}
fn fog_walls(c0: vec3<f32>, p: vec3<f32>, d: f32, view: vec3<f32>) -> vec3<f32> {
  var c = c0;
  for (var i = 0u; i < u32(g.fog3.w); i++) {
    let m = g.fv_inv[i]; let ro = (m * vec4<f32>(g.eye.xyz, 1.0)).xyz; let rd = (m * vec4<f32>(p, 1.0)).xyz - ro;
    let s = shape_span(ro, rd, g.fv_emi[i].w); var t0 = max(s.x, 0.0); var t1 = min(s.y, 1.0);
    if (g.vol1.w > 0.0) { t1 = min(t1, g.vol1.w / max(d, 0.001)); }
    if (t1 <= t0) { continue; }
    let len = (t1 - t0) * d; let mid_y = g.eye.y + (p.y - g.eye.y) * (t0 + t1) * 0.5; let e = g.fv_ext[i];
    let dens = g.fv_col[i].w * clamp(pow(2.0, -e.x * (mid_y - e.z)), 0.0, 1.0);
    let a = (1.0 - exp(-dens * len)) * clamp(len / max(e.y * 4.0, 0.0001), 0.0, 1.0);
    var tint = g.fv_col[i].rgb + g.fv_emi[i].rgb; if (g.vol3.w < 0.5) { tint = fog_lit(g.fv_col[i].rgb, g.fv_emi[i].rgb, view); }
    c = mix(c, tint, a);
  }
  return c;
}
fn apply_fog(c0: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  let d = length(g.eye.xyz - p); let view = normalize(p - g.eye.xyz);
  var c = normal_fog(c0, p, d, view);
  if (g.vol2.w > 0.5) { let t = exp(-g.vol0.w * min(d, g.vol1.w)); c = mix(fog_lit(g.vol0.rgb, g.vol1.rgb, view), c, t); }
  return fog_walls(c, p, d, view);
}
// the same over the sky: fog tints it by sky affect, fog walls run out to the far distance
fn sky_fog(c0: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
  var c = c0;
  if (g.fog_col.w > 0.5) { c = mix(c, fog_tint(view), g.fog2.z); }
  if (g.vol2.w > 0.5) { let t = exp(-g.vol0.w * g.vol1.w); c = mix(c, mix(fog_lit(g.vol0.rgb, g.vol1.rgb, view), c, t), g.vol2.z); }
  return fog_walls(c, g.eye.xyz + view * 5000.0, 5000.0, view);
}

// WORLD tab: tonemap (Godot modes) + an approximate glow (highlight lift, no blur) applied in game-lighting mode only.
fn adjust(c: vec3<f32>) -> vec3<f32> {
  var o = c * g.post2.y; o = mix(vec3<f32>(0.5), o, g.post2.z); let l = dot(o, vec3<f32>(0.2126, 0.7152, 0.0722)); return mix(vec3<f32>(l), o, g.post2.w);
}
fn tonemap(c0: vec3<f32>) -> vec3<f32> { return adjust(tonemap_inner(c0 * g.post2.x)); }
fn tonemap_inner(c0: vec3<f32>) -> vec3<f32> {
  var c = c0;
  if (g.post.y > 0.0) { c = c + g.post.y * 0.6 * max(c - vec3<f32>(0.75), vec3<f32>(0.0)); }
  let m = g.post.x;
  if (m > 2.5) { // ACES (Narkowicz fit)
    c = clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
  } else if (m > 1.5) { // filmic (Hable)
    let f = (c * (c * 0.15 + 0.05) + 0.004) / (c * (c * 0.15 + 0.5) + 0.06) - 0.0667;
    let w = vec3<f32>(11.2); let ws = (w * (w * 0.15 + 0.05) + 0.004) / (w * (w * 0.15 + 0.5) + 0.06) - 0.0667;
    c = f / ws * 1.6;
  } else if (m > 0.5) { c = c / (c + vec3<f32>(1.0)) * 1.4; } // reinhard
  return c;
}
fn srgb_dec(c: vec3<f32>) -> vec3<f32> {
  let lo = c / 12.92; let hi = pow((max(c, vec3<f32>(0.0)) + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
  return select(hi, lo, c <= vec3<f32>(0.04045));
}
fn srgb_enc(c: vec3<f32>) -> vec3<f32> {
  let lo = c * 12.92; let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
  return select(hi, lo, c <= vec3<f32>(0.0031308));
}
