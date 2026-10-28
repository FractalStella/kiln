// Runtime vector masks: up to 8 shapes (polygon / brush strokes) evaluated per pixel into one R8 coverage texture.
struct U {
  size: vec2<f32>, n: u32, p0: u32,
  heads: array<vec4<f32>, 8>,   // start, count, kind (0 polygon, 1 stroke), feather px
  heads2: array<vec4<f32>, 8>,  // radius px, mode (0 add, 1 subtract, 2 intersect), invert, new stack
  pts: array<vec4<f32>, 512>,   // x, y, break flag (stroke: do not connect to the previous point), unused
};
@group(0) @binding(0) var<uniform> u: U;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  var p = array<vec2<f32>, 3>(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
  return vec4(p[i], 0.0, 1.0);
}
fn seg_d(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
  let ba = b - a; let h = clamp(dot(p - a, ba) / max(dot(ba, ba), 1.0e-6), 0.0, 1.0); return length(p - a - ba * h);
}
fn shape_sd(p: vec2<f32>, m: u32) -> f32 {
  let h = u.heads[m]; let h2 = u.heads2[m];
  let s = u32(h.x); let c = u32(h.y);
  if (c == 0u) { return 1.0e5; }
  if (h.z < 0.5) {
    var dmin = 1.0e5; var inside = false;
    for (var i = 0u; i < c; i = i + 1u) {
      let a = u.pts[s + i].xy; let b = u.pts[s + (i + 1u) % c].xy;
      dmin = min(dmin, seg_d(p, a, b));
      if ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) { inside = !inside; }
    }
    if (inside) { return -dmin; }
    return dmin;
  }
  var dmin = length(p - u.pts[s].xy);
  for (var i = 1u; i < c; i = i + 1u) {
    let q = u.pts[s + i];
    if (q.z > 0.5) { dmin = min(dmin, length(p - q.xy)); } else { dmin = min(dmin, seg_d(p, u.pts[s + i - 1u].xy, q.xy)); }
  }
  return dmin - h2.x;
}
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let p = pos.xy;
  var total = 1.0; var cur = 0.0;
  for (var m = 0u; m < u.n; m = m + 1u) {
    let h = u.heads[m]; let h2 = u.heads2[m];
    if (h2.w > 0.5) {
      if (m > 0u) { total = total * cur; }
      cur = select(1.0, 0.0, h2.y < 0.5);
    }
    let f = max(h.w, 0.5);
    var s = 1.0 - smoothstep(-f, f, shape_sd(p, m));
    if (h2.z > 0.5) { s = 1.0 - s; }
    if (h2.y < 0.5) { cur = max(cur, s); } else if (h2.y < 1.5) { cur = cur * (1.0 - s); } else { cur = cur * s; }
  }
  total = total * cur;
  return vec4<f32>(total, 0.0, 0.0, 1.0);
}
