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
fn b_screen(b: f32, s: f32) -> f32 { return b + s - b * s; }
fn b_hard(b: f32, s: f32) -> f32 { if (s <= 0.5) { return b * 2.0 * s; } return b_screen(b, 2.0 * s - 1.0); }
fn b_soft(b: f32, s: f32) -> f32 {
  var d: f32; if (b <= 0.25) { d = ((16.0 * b - 12.0) * b + 4.0) * b; } else { d = sqrt(b); }
  if (s <= 0.5) { return b - (1.0 - 2.0 * s) * b * (1.0 - b); }
  return b + (2.0 * s - 1.0) * (d - b);
}
fn b_dodge(b: f32, s: f32) -> f32 { if (b <= 0.0) { return 0.0; } if (s >= 1.0) { return 1.0; } return min(1.0, b / (1.0 - s)); }
fn b_burn(b: f32, s: f32) -> f32 { if (b >= 1.0) { return 1.0; } if (s <= 0.0) { return 0.0; } return 1.0 - min(1.0, (1.0 - b) / s); }
fn lum3(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.3, 0.59, 0.11)); }
fn clip_col(c: vec3<f32>) -> vec3<f32> {
  let l = lum3(c); let n = min(c.r, min(c.g, c.b)); let x = max(c.r, max(c.g, c.b));
  var o = c;
  if (n < 0.0) { o = l + (o - l) * l / max(l - n, 1e-6); }
  if (x > 1.0) { o = l + (o - l) * (1.0 - l) / max(x - l, 1e-6); }
  return o;
}
fn set_lum(c: vec3<f32>, l: f32) -> vec3<f32> { return clip_col(c + (l - lum3(c))); }
fn sat3(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
fn set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
  let mn = min(c.r, min(c.g, c.b)); let mx = max(c.r, max(c.g, c.b));
  if (mx <= mn) { return vec3<f32>(0.0); }
  return (c - mn) * s / (mx - mn);
}
fn nonsep(b: vec3<f32>, s: vec3<f32>, mode: u32) -> vec3<f32> {
  switch mode {
    case 20u: { return set_lum(set_sat(s, sat3(b)), lum3(b)); }
    case 21u: { return set_lum(set_sat(b, sat3(s)), lum3(b)); }
    case 22u: { return set_lum(s, lum3(b)); }
    case 23u: { return set_lum(b, lum3(s)); }
    case 24u: { if (lum3(s) < lum3(b)) { return s; } return b; }
    case 25u: { if (lum3(s) > lum3(b)) { return s; } return b; }
    default: { return s; }
  }
}
fn ch(b: f32, s: f32, mode: u32) -> f32 {
  switch mode {
    case 1u: { return b * s; }
    case 2u: { return b_screen(b, s); }
    case 3u: { return b_hard(s, b); }
    case 4u: { return b_soft(b, s); }
    case 5u: { return b_hard(b, s); }
    case 6u: { return b_dodge(b, s); }
    case 7u: { return b_burn(b, s); }
    case 8u: { return min(1.0, b + s); }
    case 9u: { return max(0.0, b + s - 1.0); }
    case 10u: { return min(b, s); }
    case 11u: { return max(b, s); }
    case 12u: { return abs(b - s); }
    case 13u: { return b + s - 2.0 * b * s; }
    case 14u: { return max(0.0, b - s); }
    case 15u: { if (s <= 0.0) { return 1.0; } return min(1.0, b / s); }
    case 16u: { if (s < 0.5) { return b_burn(b, 2.0 * s); } return b_dodge(b, 2.0 * (s - 0.5)); }
    case 17u: { return clamp(b + 2.0 * s - 1.0, 0.0, 1.0); }
    case 18u: { if (s < 0.5) { return min(b, 2.0 * s); } return max(b, 2.0 * (s - 0.5)); }
    case 19u: { if (b + s >= 1.0) { return 1.0; } return 0.0; }
    default: { return s; }
  }
}
// sRGB to linear light and back, for linear blending (card 238).
fn to_lin(c: vec3<f32>) -> vec3<f32> {
  return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}
fn to_srgb(c: vec3<f32>) -> vec3<f32> {
  let v = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
  return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
}
// Dissolve's chance for the pixel at document point `p`: must stay identical to Paint's layers::dissolve_roll, so
// Paint's GPU and CPU pictures dissolve the same pixels. x and y are hashed apart, so any picture width or a point
// left of or above the canvas (a Rig 2D part) gets no repeats or streaks.
fn dissolve_roll(p: vec2<f32>) -> f32 {
  let q = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
  var h = (q.x * 0x9E3779B1u) ^ (q.y * 0x85EBCA6Bu);
  h = (h ^ (h >> 16u)) * 0x7FEB352Du;
  h = (h ^ (h >> 15u)) * 0x846CA68Bu;
  return f32((h ^ (h >> 16u)) & 0xFFFFu) / 65536.0;
}
// A correction layer: `gfx::colour_map::Map::at` on the colour under it. Both must stay the same, so Paint's GPU and CPU
// pictures match: colours go in and come out in steps of 1/255, as the CPU's bytes do.
fn bytes(c: vec3<f32>) -> vec3<f32> { return floor(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.5) / 255.0; }
fn luma3(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn row_at(v: f32) -> vec3<f32> { return textureLoad(color_tex, vec2<i32>(i32(floor(clamp(v, 0.0, 1.0) * 255.0 + 0.5)), 0), 0).rgb; }
fn to_hsl(c: vec3<f32>) -> vec3<f32> {
  let mx = max(c.r, max(c.g, c.b)); let mn = min(c.r, min(c.g, c.b));
  let l = (mx + mn) / 2.0; let d = mx - mn;
  if (d <= 0.0) { return vec3<f32>(0.0, 0.0, l); }
  var s: f32; if (l > 0.5) { s = d / (2.0 - mx - mn); } else { s = d / (mx + mn); }
  var h: f32;
  if (mx == c.r) { h = (c.g - c.b) / d + select(0.0, 6.0, c.g < c.b); }
  else if (mx == c.g) { h = (c.b - c.r) / d + 2.0; }
  else { h = (c.r - c.g) / d + 4.0; }
  return vec3<f32>(h * 60.0, s, l);
}
fn hue_part(p: f32, q: f32, turn: f32) -> f32 {
  let t = turn - floor(turn / 360.0) * 360.0;
  if (t < 60.0) { return p + (q - p) * t / 60.0; }
  if (t < 180.0) { return q; }
  if (t < 240.0) { return p + (q - p) * (240.0 - t) / 60.0; }
  return p;
}
fn from_hsl(c: vec3<f32>) -> vec3<f32> {
  var q: f32; if (c.z < 0.5) { q = c.z * (1.0 + c.y); } else { q = c.z + c.y - c.z * c.y; }
  let p = 2.0 * c.z - q;
  return vec3<f32>(hue_part(p, q, c.x + 120.0), hue_part(p, q, c.x), hue_part(p, q, c.x - 120.0));
}
fn correct(c: vec3<f32>, kind: u32) -> vec3<f32> {
  switch kind {
    case 0u: { return vec3<f32>(row_at(c.r).r, row_at(c.g).g, row_at(c.b).b); }
    case 1u: { return row_at(luma3(c)); }
    case 2u: {
      var hue = u.map[0].x; var sat = u.map[0].y; let bri = u.map[0].z; let con = u.map[0].w;
      var one = c;
      if (u.map[1].x > 0.5) {
        one = bytes(from_hsl(vec3<f32>(hue, clamp((sat + 100.0) / 200.0, 0.0, 1.0), to_hsl(c).z)));
        hue = 0.0; sat = 0.0;
      }
      let k = to_hsl(one);
      let turned = from_hsl(vec3<f32>(k.x + hue, clamp(k.y * (100.0 + sat) / 100.0, 0.0, 1.0), k.z));
      let pull = (100.0 + con) / 100.0;
      return bytes((((turned * 255.0 + bri * 2.55) - 128.0) * pull * pull + 128.0) / 255.0);
    }
    case 4u: {
      let k = to_hsl(c);
      // The numbers of colour_map.rs: 128 is as it was.
      let at = clamp(k.x / 360.0 * 255.0, 0.0, 255.0); let low = floor(at);
      let m = mix(round(row_at(low / 255.0) * 255.0), round(row_at((low + 1.0) / 255.0) * 255.0), at - low) - 128.0;
      let l = clamp(k.z + m.z / 127.0 * 0.3 * k.y, 0.0, 1.0);
      return bytes(from_hsl(vec3<f32>(k.x + m.x * 0.5, clamp(k.y * (1.0 + m.y / 127.0), 0.0, 1.0), l)));
    }
    default: {
      let was = luma3(c);
      let s = clamp((0.5 - was) * 2.0, 0.0, 1.0); let h = clamp((was - 0.5) * 2.0, 0.0, 1.0);
      let push = s * u.map[0].xyz + (1.0 - s - h) * u.map[1].xyz + h * u.map[2].xyz;
      var o = clamp(c + push / 255.0, vec3<f32>(0.0), vec3<f32>(1.0));
      if (u.map[0].w > 0.5) { o = o + (was - luma3(o)); }
      return bytes(o);
    }
  }
}
// The straight-alpha colour at uv, mixed from its four pixels by their alpha (DrawLayer::smooth).
fn smooth_at(uv: vec2<f32>) -> vec4<f32> {
  let dim = vec2<f32>(textureDimensions(color_tex));
  let p = uv * dim - vec2<f32>(0.5); let b = floor(p); let f = p - b;
  let last = vec2<i32>(dim) - vec2<i32>(1);
  var sum = vec4<f32>(0.0);
  for (var j = 0; j <= 1; j = j + 1) { for (var i = 0; i <= 1; i = i + 1) {
    let t = textureLoad(color_tex, clamp(vec2<i32>(b) + vec2<i32>(i, j), vec2<i32>(0), last), 0);
    let part = select(1.0 - f.x, f.x, i == 1) * select(1.0 - f.y, f.y, j == 1);
    sum = sum + vec4<f32>(t.rgb * t.a, t.a) * part;
  } }
  if (sum.a <= 0.0) { return vec4<f32>(0.0); }
  return vec4<f32>(sum.rgb / sum.a, sum.a);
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
  // A correction (flags.z bit 16, its kind above): it recolours what is there, so what is clear under it stays clear.
  if ((u.flags.z & 16u) != 0u) {
    var amount = am;
    if (u.mode == 26u) { amount = select(0.0, 1.0, dissolve_roll(in.doc) < am); }
    var under = cb; if (lin) { under = to_srgb(cb); }
    var to = correct(bytes(under), u.flags.z >> 5u); if (lin) { to = to_lin(to); }
    var mixed = vec3<f32>(ch(cb.r, to.r, u.mode), ch(cb.g, to.g, u.mode), ch(cb.b, to.b, u.mode));
    if (u.mode >= 20u && u.mode <= 25u) { mixed = nonsep(cb, to, u.mode); }
    return vec4<f32>(clamp(mix(cb, mixed, amount), vec3<f32>(0.0), vec3<f32>(1.0)) * ab, ab);
  }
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
