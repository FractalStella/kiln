// Lays one picture over what is there. The sums are those of crates/base/src/blend.rs and correct.rs, which make the same
// picture without the card: a change here is made there too.

struct Uniform {
  // Where the picture is on the canvas: left, top, width and height.
  place: vec4<f32>,
  // The same of the mask, and of the picture that cuts this one.
  mask: vec4<f32>,
  cut: vec4<f32>,
  // The colour that shows instead of the picture's own.
  tint: vec4<f32>,
  // The numbers of a correction (`numbers` in mixer.rs).
  correction: array<vec4<f32>, 3>,
  canvas: vec2<f32>,
  opacity: f32,
  // What the mask shows outside its picture.
  mask_outside: f32,
  // The blend mode, by its place in `Blend::ALL`.
  blend: u32,
  // Which of the parts below count.
  flags: u32,
  // Which correction it is (`kind` in mixer.rs).
  kind: u32,
  unused: u32,
};
const MASK = 1u;
const CUT = 2u;
const TINT = 4u;
// Colours are mixed as real light.
const LINEAR = 8u;
// It changes the colours under it, and has none itself.
const CORRECTION = 16u;
// It is bent, so it is read between its pixels.
const SMOOTH = 32u;
// It is a group that was mixed here: its colours are multiplied by their opacity, and are real light already.
const GROUP = 64u;
// It is what was under it, changed: it fades in instead of being laid over.
const THROUGH = 128u;
const DISSOLVE = 26u;

@group(0) @binding(0) var<uniform> u: Uniform;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var mask: texture_2d<f32>;
@group(0) @binding(3) var cut: texture_2d<f32>;
@group(0) @binding(4) var under: texture_2d<f32>;

struct Corner {
  @builtin(position) position: vec4<f32>,
  // Where this is in the picture, 0 to 1.
  @location(0) inside: vec2<f32>,
  // Where it would be on the canvas if the picture was not bent: a mask bends with its picture.
  @location(1) flat_at: vec2<f32>,
};

@vertex fn corner(@location(0) at: vec2<f32>, @location(1) inside: vec2<f32>) -> Corner {
  var out: Corner;
  out.position = vec4(at.x / u.canvas.x * 2.0 - 1.0, 1.0 - at.y / u.canvas.y * 2.0, 0.0, 1.0);
  out.inside = inside;
  out.flat_at = u.place.xy + inside * u.place.zw;
  return out;
}

fn has(flag: u32) -> bool { return (u.flags & flag) != 0u; }

// The blend modes, as in blend.rs.
fn screen(a: f32, b: f32) -> f32 { return a + b - a * b; }
fn hard(a: f32, b: f32) -> f32 { if (b <= 0.5) { return a * 2.0 * b; } return screen(a, 2.0 * b - 1.0); }
fn dodge(a: f32, b: f32) -> f32 { if (a <= 0.0) { return 0.0; } if (b >= 1.0) { return 1.0; } return min(1.0, a / (1.0 - b)); }
fn burn(a: f32, b: f32) -> f32 { if (a >= 1.0) { return 1.0; } if (b <= 0.0) { return 0.0; } return 1.0 - min(1.0, (1.0 - a) / b); }
fn soft(a: f32, b: f32) -> f32 {
  if (b <= 0.5) { return a - (1.0 - 2.0 * b) * a * (1.0 - a); }
  var bent = sqrt(a);
  if (a <= 0.25) { bent = ((16.0 * a - 12.0) * a + 4.0) * a; }
  return a + (2.0 * b - 1.0) * (bent - a);
}
fn light(c: vec3<f32>) -> f32 { return dot(c, vec3(0.3, 0.59, 0.11)); }
fn lowest(c: vec3<f32>) -> f32 { return min(c.r, min(c.g, c.b)); }
fn highest(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)); }
fn range(c: vec3<f32>) -> f32 { return highest(c) - lowest(c); }
fn with_range(c: vec3<f32>, to: f32) -> vec3<f32> {
  if (range(c) <= 0.0) { return vec3(0.0); }
  return (c - lowest(c)) * to / range(c);
}
fn with_light(c: vec3<f32>, to: f32) -> vec3<f32> {
  var out = c + (to - light(c));
  let grey = light(out); let low = lowest(out); let high = highest(out);
  if (low < 0.0) { out = grey + (out - grey) * grey / max(grey - low, 1e-6); }
  if (high > 1.0) { out = grey + (out - grey) * (1.0 - grey) / max(high - grey, 1e-6); }
  return out;
}
fn blend_channel(a: f32, b: f32) -> f32 {
  switch u.blend {
    case 1u: { return a * b; }
    case 2u: { return screen(a, b); }
    case 3u: { return hard(b, a); }
    case 4u: { return soft(a, b); }
    case 5u: { return hard(a, b); }
    case 6u: { return dodge(a, b); }
    case 7u: { return burn(a, b); }
    case 8u: { return min(1.0, a + b); }
    case 9u: { return max(0.0, a + b - 1.0); }
    case 10u: { return min(a, b); }
    case 11u: { return max(a, b); }
    case 12u: { return abs(a - b); }
    case 13u: { return a + b - 2.0 * a * b; }
    case 14u: { return max(0.0, a - b); }
    case 15u: { if (b <= 0.0) { return 1.0; } return min(1.0, a / b); }
    case 16u: { if (b < 0.5) { return burn(a, 2.0 * b); } return dodge(a, 2.0 * (b - 0.5)); }
    case 17u: { return clamp(a + 2.0 * b - 1.0, 0.0, 1.0); }
    case 18u: { if (b < 0.5) { return min(a, 2.0 * b); } return max(a, 2.0 * (b - 0.5)); }
    case 19u: { if (a + b >= 1.0) { return 1.0; } return 0.0; }
    default: { return b; }
  }
}
fn blended(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
  switch u.blend {
    case 20u: { return with_light(with_range(b, range(a)), light(a)); }
    case 21u: { return with_light(with_range(a, range(b)), light(a)); }
    case 22u: { return with_light(b, light(a)); }
    case 23u: { return with_light(a, light(b)); }
    case 24u: { if (light(b) < light(a)) { return b; } return a; }
    case 25u: { if (light(b) > light(a)) { return b; } return a; }
    default: { return vec3(blend_channel(a.r, b.r), blend_channel(a.g, b.g), blend_channel(a.b, b.b)); }
  }
}

// Stored values to real light and back.
fn to_light(c: vec3<f32>) -> vec3<f32> {
  return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}
fn from_light(c: vec3<f32>) -> vec3<f32> {
  let v = clamp(c, vec3(0.0), vec3(1.0));
  return select(1.055 * pow(v, vec3(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3(0.0031308));
}

// The chance of a place (`chance_at` in blend.rs).
fn chance_at(at: vec2<f32>) -> f32 {
  let place = bitcast<vec2<u32>>(vec2<i32>(floor(at)));
  var mixed = (place.x * 0x9E3779B1u) ^ (place.y * 0x85EBCA6Bu);
  mixed = (mixed ^ (mixed >> 16u)) * 0x7FEB352Du;
  mixed = (mixed ^ (mixed >> 15u)) * 0x846CA68Bu;
  return f32((mixed ^ (mixed >> 16u)) & 0xFFFFu) / 65536.0;
}

// Corrections (`Map::at` in correct.rs). `picture` is the table of those that have one.
fn whole_bytes(c: vec3<f32>) -> vec3<f32> { return floor(clamp(c, vec3(0.0), vec3(1.0)) * 255.0 + 0.5) / 255.0; }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.299, 0.587, 0.114)); }
fn entry(v: f32) -> vec3<f32> { return textureLoad(picture, vec2(i32(floor(clamp(v, 0.0, 1.0) * 255.0 + 0.5)), 0), 0).rgb; }
fn to_hsl(c: vec3<f32>) -> vec3<f32> {
  let high = highest(c); let low = lowest(c); let l = (high + low) / 2.0; let d = high - low;
  if (d <= 0.0) { return vec3(0.0, 0.0, l); }
  var s = d / (high + low);
  if (l > 0.5) { s = d / (2.0 - high - low); }
  var sixth = (c.r - c.g) / d + 4.0;
  if (high == c.r) { sixth = (c.g - c.b) / d + select(0.0, 6.0, c.g < c.b); }
  else if (high == c.g) { sixth = (c.b - c.r) / d + 2.0; }
  return vec3(sixth * 60.0, s, l);
}
fn hue_channel(low: f32, high: f32, turn: f32) -> f32 {
  let at = turn - floor(turn / 360.0) * 360.0;
  if (at < 60.0) { return low + (high - low) * at / 60.0; }
  if (at < 180.0) { return high; }
  if (at < 240.0) { return low + (high - low) * (240.0 - at) / 60.0; }
  return low;
}
fn from_hsl(c: vec3<f32>) -> vec3<f32> {
  var high = c.z + c.y - c.z * c.y;
  if (c.z < 0.5) { high = c.z * (1.0 + c.y); }
  let low = 2.0 * c.z - high;
  return vec3(hue_channel(low, high, c.x + 120.0), hue_channel(low, high, c.x), hue_channel(low, high, c.x - 120.0));
}
fn corrected(c: vec3<f32>) -> vec3<f32> {
  let n = u.correction;
  switch u.kind {
    case 0u: { return vec3(entry(c.r).r, entry(c.g).g, entry(c.b).b); }
    case 1u: { return entry(luma(c)); }
    case 2u: {
      var turn = n[0].x; var vivid = n[0].y; var from_colour = c;
      if (n[1].x > 0.5) {
        from_colour = whole_bytes(from_hsl(vec3(turn, clamp((vivid + 100.0) / 200.0, 0.0, 1.0), to_hsl(c).z)));
        turn = 0.0; vivid = 0.0;
      }
      let k = to_hsl(from_colour);
      let turned = from_hsl(vec3(k.x + turn, clamp(k.y * (100.0 + vivid) / 100.0, 0.0, 1.0), k.z));
      let pull = (100.0 + n[0].w) / 100.0;
      return whole_bytes(((turned * 255.0 + n[0].z * 2.55 - 128.0) * pull * pull + 128.0) / 255.0);
    }
    case 3u: {
      let was = luma(c);
      let shadow = clamp((0.5 - was) * 2.0, 0.0, 1.0); let highlight = clamp((was - 0.5) * 2.0, 0.0, 1.0);
      let by = shadow * n[0].xyz + (1.0 - shadow - highlight) * n[1].xyz + highlight * n[2].xyz;
      var out = clamp(c + by / 255.0, vec3(0.0), vec3(1.0));
      if (n[0].w > 0.5) { out = out + (was - luma(out)); }
      return whole_bytes(out);
    }
    default: {
      let k = to_hsl(c);
      let at = clamp(k.x / 360.0 * 255.0, 0.0, 255.0); let low = floor(at);
      let moved = mix(round(entry(low / 255.0) * 255.0), round(entry((low + 1.0) / 255.0) * 255.0), at - low) - 128.0;
      let l = clamp(k.z + moved.z / 127.0 * 0.3 * k.y, 0.0, 1.0);
      return whole_bytes(from_hsl(vec3(k.x + moved.x * 0.5, clamp(k.y * (1.0 + moved.y / 127.0), 0.0, 1.0), l)));
    }
  }
}

// A colour shown in the tint, in whole numbers (`tinted` in blend.rs). What is added keeps a whole number from being cut to
// the one below it.
fn tinted(c: vec3<f32>) -> vec3<f32> {
  let light = floor(dot(round(whole_bytes(c) * 255.0), vec3(299.0, 587.0, 114.0)) / 1000.0 + 0.0002);
  let tint = round(u.tint.rgb * 255.0);
  return floor(tint + (255.0 - tint) * light / 255.0 + 0.001) / 255.0;
}

// The pixel of the picture at `inside`. A bent picture is mixed from four pixels, each counted by its opacity: clear pixels
// would make dark edges otherwise.
fn picture_at(inside: vec2<f32>) -> vec4<f32> {
  let size = vec2<f32>(textureDimensions(picture)); let last = vec2<i32>(size) - 1;
  if (!has(SMOOTH)) { return textureLoad(picture, clamp(vec2<i32>(floor(inside * size)), vec2(0), last), 0); }
  let at = inside * size - 0.5; let first = floor(at); let part = at - first;
  var sum = vec4(0.0);
  for (var y = 0; y <= 1; y++) { for (var x = 0; x <= 1; x++) {
    let pixel = textureLoad(picture, clamp(vec2<i32>(first) + vec2(x, y), vec2(0), last), 0);
    let share = select(1.0 - part.x, part.x, x == 1) * select(1.0 - part.y, part.y, y == 1);
    sum += vec4(pixel.rgb * pixel.a, pixel.a) * share;
  } }
  if (sum.a <= 0.0) { return vec4(0.0); }
  return vec4(sum.rgb / sum.a, sum.a);
}

fn is_in(at: vec2<f32>, size: vec2<f32>) -> bool { return all(at >= vec2(0.0)) && all(at < size); }

@fragment fn mixed(in: Corner) -> @location(0) vec4<f32> {
  var shows = u.opacity;
  if (has(MASK)) {
    let at = in.flat_at - u.mask.xy;
    if (is_in(at, u.mask.zw)) { shows *= textureLoad(mask, vec2<i32>(at), 0).r; } else { shows *= u.mask_outside; }
  }
  if (has(CUT)) {
    let at = in.position.xy - u.cut.xy;
    if (is_in(at, u.cut.zw)) { shows *= textureLoad(cut, vec2<i32>(at), 0).a; } else { shows = 0.0; }
  }

  let below = textureLoad(under, vec2<i32>(in.position.xy), 0);
  if (has(THROUGH)) { return mix(below, textureLoad(picture, vec2<i32>(in.position.xy), 0), shows); }
  var below_colour = vec3(0.0);
  if (below.a > 0.0) { below_colour = below.rgb / below.a; }

  // What is clear under a correction stays clear.
  if (has(CORRECTION)) {
    if (u.blend == DISSOLVE) { shows = select(0.0, 1.0, chance_at(in.position.xy) < shows); }
    var was = below_colour;
    if (has(LINEAR)) { was = from_light(was); }
    var becomes = corrected(whole_bytes(was));
    if (has(LINEAR)) { becomes = to_light(becomes); }
    return vec4(clamp(mix(below_colour, blended(below_colour, becomes), shows), vec3(0.0), vec3(1.0)) * below.a, below.a);
  }

  var top = picture_at(in.inside);
  if (has(GROUP) && top.a > 0.0) { top = vec4(min(top.rgb / top.a, vec3(1.0)), top.a); }
  if (has(TINT)) {
    if (has(GROUP) && has(LINEAR)) { top = vec4(from_light(top.rgb), top.a); }
    top = vec4(tinted(top.rgb), top.a);
  }
  if (has(LINEAR) && (!has(GROUP) || has(TINT))) { top = vec4(to_light(top.rgb), top.a); }

  var covers = top.a * shows;
  if (u.blend == DISSOLVE) { covers = select(0.0, 1.0, chance_at(in.position.xy) < covers); }
  let colour = (1.0 - below.a) * top.rgb + below.a * blended(below_colour, top.rgb);
  return vec4(covers * colour + (1.0 - covers) * below.rgb, covers + below.a * (1.0 - covers));
}

// The last step: what was mixed, as a picture to show. Its colours are multiplied by their opacity, as egui wants them.
@vertex fn everywhere(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
  return vec4(select(-1.0, 3.0, index == 1u), select(-1.0, 3.0, index == 2u), 0.0, 1.0);
}
@fragment fn shown(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
  let pixel = textureLoad(under, vec2<i32>(at.xy), 0);
  if (!has(LINEAR) || pixel.a <= 0.0) { return pixel; }
  return vec4(from_light(pixel.rgb / pixel.a) * pixel.a, pixel.a);
}
