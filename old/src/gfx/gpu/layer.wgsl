// What is left after the mixer moved to `crates/gpu/src/mixer.wgsl`: emboss, several masks, refraction and glow of liquids, and a
// background, for Rig 2D. It does not compile.
struct U {
  rect: vec4<f32>,
  stage: vec2<f32>,
  opacity: f32,
  mode: u32,
  tint: vec4<f32>,
  m0: vec4<f32>, m1: vec4<f32>, m2: vec4<f32>,
  mi: vec4<f32>,
  clip: vec4<f32>,
  flags: vec4<u32>,
  shade: vec4<f32>,
  map: array<vec4<f32>, 3>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var color_tex: texture_2d<f32>;
@group(0) @binding(3) var mask0: texture_2d<f32>;
@group(0) @binding(4) var mask1: texture_2d<f32>;
@group(0) @binding(5) var mask2: texture_2d<f32>;
@group(0) @binding(6) var clip_tex: texture_2d<f32>;
@group(0) @binding(7) var refr_tex: texture_2d<f32>;
@group(0) @binding(8) var glow_tex: texture_2d<f32>;
@group(1) @binding(0) var backdrop: texture_2d<f32>;

struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) doc: vec2<f32> };
@vertex fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>) -> VOut {
  var o: VOut;
  o.pos = vec4(p.x / u.stage.x * 2.0 - 1.0, 1.0 - p.y / u.stage.y * 2.0, 0.0, 1.0);
  o.uv = uv; o.doc = u.rect.xy + uv * u.rect.zw;
  return o;
}

fn mask_at(t: texture_2d<f32>, r: vec4<f32>, init: f32, enabled: bool, p: vec2<f32>) -> f32 {
  if (!enabled) { return 1.0; }
  let q = p - r.xy;
  if (q.x < 0.0 || q.y < 0.0 || q.x >= r.z || q.y >= r.w) { return init; }
  return textureLoad(t, vec2<i32>(q), 0).r;
}
@fragment fn fs(in: VOut) -> @location(0) vec4<f32> {
  var c = textureSample(color_tex, samp, in.uv);
  if ((u.flags.x & 16u) != 0u) { c = smooth_at(in.uv); }
  if (u.flags.w != 0u && c.a > 0.0) { c = vec4<f32>(min(c.rgb / c.a, vec3<f32>(1.0)), c.a); }
  // Linear blending (flags.z bit 8): every tweak to the source (emboss, tint) works on sRGB numbers, as Paint's CPU
  // path does, so a premultiplied input (flags.w, a stage target, already linear) is encoded first; the colour is
  // decoded again after tinting.
  let lin = (u.flags.z & 8u) != 0u;
  if (lin && u.flags.w != 0u) { c = vec4<f32>(to_srgb(c.rgb), c.a); }
  if (u.shade.x > 0.0 && c.a > 0.0) {
    let dim = vec2<f32>(textureDimensions(color_tex)); let r = u.shade.w;
    var g = vec2<f32>(0.0);
    for (var j = -1; j <= 1; j = j + 1) { for (var i = -1; i <= 1; i = i + 1) {
      let o = vec2<f32>(f32(i), f32(j)) * r; let w = select(1.0, 2.0, i == 0 && j == 0);
      let px = textureSampleLevel(color_tex, samp, in.uv + vec2<f32>(r, 0.0) / dim + o / dim, 0.0).a - textureSampleLevel(color_tex, samp, in.uv - vec2<f32>(r, 0.0) / dim + o / dim, 0.0).a;
      let py = textureSampleLevel(color_tex, samp, in.uv + vec2<f32>(0.0, r) / dim + o / dim, 0.0).a - textureSampleLevel(color_tex, samp, in.uv - vec2<f32>(0.0, r) / dim + o / dim, 0.0).a;
      g = g + w * vec2<f32>(px, py);
    } }
    g = g / 10.0;
    let n = normalize(vec3<f32>(-g.x * 2.0, -g.y * 2.0, 1.0)); let l = normalize(vec3<f32>(u.shade.y * 0.7, u.shade.z * 0.7, 0.7));
    let k = dot(n, l) - l.z;
    c = vec4<f32>(clamp(c.rgb * (1.0 + u.shade.x * k * 2.0), vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
  }
  var am = u.opacity;
  am = am * mask_at(mask0, u.m0, u.mi.x, (u.flags.x & 1u) != 0u, select(in.doc, in.pos.xy, (u.flags.y & 1u) != 0u));
  am = am * mask_at(mask1, u.m1, u.mi.y, (u.flags.x & 2u) != 0u, select(in.doc, in.pos.xy, (u.flags.y & 2u) != 0u));
  am = am * mask_at(mask2, u.m2, u.mi.z, (u.flags.x & 4u) != 0u, select(in.doc, in.pos.xy, (u.flags.y & 4u) != 0u));
  if ((u.flags.x & 8u) != 0u) {
    let q = in.doc - u.clip.xy;
    if (q.x < 0.0 || q.y < 0.0 || q.x >= u.clip.z || q.y >= u.clip.w) { am = 0.0; } else { am = am * textureLoad(clip_tex, vec2<i32>(q), 0).a; }
  }
  var a = c.a * am;
  if (u.mode == 26u) { a = select(0.0, 1.0, dissolve_roll(in.doc) < a); }
  var bd = textureLoad(backdrop, vec2<i32>(in.pos.xy), 0);
  if ((u.flags.z & 1u) != 0u) {
    let rf = textureSample(refr_tex, samp, in.uv);
    if (rf.a > 0.0) {
      let off = (rf.xy * 2.0 - 1.0) * u.tint.w * (0.3 + rf.z);
      let sz = vec2<i32>(textureDimensions(backdrop));
      let q = clamp(vec2<i32>(in.pos.xy - off), vec2<i32>(0), sz - vec2<i32>(1));
      bd = mix(bd, textureLoad(backdrop, q, 0), rf.a);
    }
  }
  let ab = bd.a;
  var cb = vec3<f32>(0.0); if (ab > 0.0) { cb = bd.rgb / ab; }
  let src = c.rgb;
  var cs = src * u.tint.rgb;
  // Paint's layer colour (layers::tinted): dark parts take the tint, light parts fade to white.
  if ((u.flags.z & 4u) != 0u) { cs = u.tint.rgb + (vec3<f32>(1.0) - u.tint.rgb) * dot(src, vec3<f32>(0.299, 0.587, 0.114)); }
  if (lin) { cs = to_lin(cs); }
  var bl = vec3<f32>(ch(cb.r, cs.r, u.mode), ch(cb.g, cs.g, u.mode), ch(cb.b, cs.b, u.mode));
  if (u.mode >= 20u && u.mode <= 25u) { bl = nonsep(cb, cs, u.mode); }
  let cs2 = (1.0 - ab) * cs + ab * bl;
  var oc = a * cs2 + (1.0 - a) * bd.rgb; var oa = a + ab * (1.0 - a);
  if ((u.flags.z & 1u) != 0u) {
    let ge = textureSample(glow_tex, samp, in.uv).rgb * am;
    if (max(ge.r, max(ge.g, ge.b)) > 0.0) {
      if ((u.flags.z & 2u) != 0u) { oc = oc + ge * (vec3<f32>(1.0) - min(oc, vec3<f32>(1.0))); } else { oc = oc + ge; }
      oa = max(oa, max(ge.r, max(ge.g, ge.b)));
    }
  }
  return vec4<f32>(oc, oa);
}

struct BgU { color: vec4<f32>, transparent: u32, linear: u32, p1: u32, p2: u32 };
@group(0) @binding(0) var stage_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> bg: BgU;
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  var p = array<vec2<f32>, 3>(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
  return vec4(p[i], 0.0, 1.0);
}
@fragment fn fs_display(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let t = textureLoad(stage_tex, vec2<i32>(pos.xy), 0);
  if (bg.linear != 0u) {
    // The stage is linear premultiplied: encode the straight colour, then premultiply again for the display.
    if (bg.transparent != 0u) {
      if (t.a <= 0.0) { return vec4<f32>(0.0); }
      return vec4<f32>(to_srgb(t.rgb / t.a) * t.a, t.a);
    }
    return vec4<f32>(to_srgb(t.rgb + to_lin(bg.color.rgb) * (1.0 - t.a)), 1.0);
  }
  if (bg.transparent != 0u) { return t; }
  return vec4<f32>(t.rgb + bg.color.rgb * (1.0 - t.a), 1.0);
}
