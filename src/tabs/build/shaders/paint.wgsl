// Brush-dab stamping into a texture-sized storage buffer (packed RGBA8, straight alpha, sRGB bytes like the CPU texture).
// One thread per pixel of the batch's bounding box; the thread applies every dab of the batch in order, so overlapping dabs are deterministic (no read-modify-write races).
struct P {
  dims: vec4<u32>,   // texture w, h, row pitch in pixels, dab count
  color: vec4<f32>,  // brush rgb (0..1, sRGB-encoded bytes / 255), unused
  region: vec4<u32>, // x0, y0, x1, y1 (exclusive)
  mode: vec4<u32>,   // x: 1 = erase
};
struct Dab { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> }; // a: cx, cy, half-size, kind (0 square, 1 triangle, 2 round) | b: x0 y0 x1 y1 | c: x2 y2 strength 0
@group(0) @binding(0) var<uniform> pu: P;
@group(0) @binding(1) var<storage, read> dabs: array<Dab>;
@group(0) @binding(2) var<storage, read_write> canvas: array<u32>;

fn edge(a: vec2<f32>, b: vec2<f32>, p: vec2<f32>) -> f32 { return (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x); }

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let x = pu.region.x + gid.x; let y = pu.region.y + gid.y;
  if (x >= pu.region.z || y >= pu.region.w) { return; }
  let idx = y * pu.dims.z + x;
  var px = unpack4x8unorm(canvas[idx]);
  let c = vec2<f32>(f32(x) + 0.5, f32(y) + 0.5);
  var changed = false;
  for (var i = 0u; i < pu.dims.w; i = i + 1u) {
    let d = dabs[i]; let kind = u32(d.a.w + 0.5); var cover = 0.0;
    if (kind == 1u) {
      let a = d.b.xy; let b = d.b.zw; let cc = d.c.xy; let area = edge(a, b, cc);
      if (abs(area) > 1e-9) {
        let w0 = edge(b, cc, c) / area; let w1 = edge(cc, a, c) / area; let w2 = edge(a, b, c) / area; let e = -0.02;
        if (w0 >= e && w1 >= e && w2 >= e) { cover = 1.0; }
      }
    } else {
      let q = abs(c - d.a.xy);
      if (kind == 2u) { if (length(q) <= d.a.z) { cover = 1.0; } }
      else if (max(q.x, q.y) <= d.a.z) { cover = 1.0; }
    }
    if (cover > 0.0) {
      let s = clamp(d.c.z, 0.0, 1.0) * cover;
      if (pu.mode.x == 1u) { px.a = px.a * (1.0 - s); }
      else {
        let ao = s + px.a * (1.0 - s);
        if (ao > 0.0) { px = vec4<f32>((pu.color.rgb * s + px.rgb * px.a * (1.0 - s)) / ao, ao); }
      }
      changed = true;
    }
  }
  if (changed) { canvas[idx] = pack4x8unorm(px); }
}
