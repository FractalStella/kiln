struct P {
  dims: vec4<u32>,
  color: vec4<f32>,
  region: vec4<u32>,
  mode: vec4<u32>,
};
struct Dab { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> };
@group(0) @binding(0) var<uniform> pu: P;
@group(0) @binding(1) var<storage, read> dabs: array<Dab>;
@group(0) @binding(2) var<storage, read_write> canvas: array<u32>;

fn blended(mode: u32, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
  var out = b;
  if (mode == 1u) { out = a + b; }
  else if (mode == 2u) { out = a - b; }
  else if (mode == 3u) { out = a * b; }
  else if (mode == 4u) { out = max(a, b); }
  else if (mode == 5u) { out = min(a, b); }
  else if (mode == 6u) { out = vec3<f32>(1.0) - (vec3<f32>(1.0) - a) * (vec3<f32>(1.0) - b); }
  else if (mode == 7u) { out = select(vec3<f32>(1.0) - 2.0 * (vec3<f32>(1.0) - a) * (vec3<f32>(1.0) - b), 2.0 * a * b, a < vec3<f32>(0.5)); }
  return clamp(out, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn edge(a: vec2<f32>, b: vec2<f32>, p: vec2<f32>) -> f32 { return (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x); }

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let x = pu.region.x + gid.x; let y = pu.region.y + gid.y;
  if (x >= pu.region.z || y >= pu.region.w) { return; }
  let idx = y * pu.dims.z + x;
  var px = unpack4x8unorm(canvas[idx]);
  let c = vec2<f32>(f32(x) + 0.5, f32(y) + 0.5);
  var changed = false;
  let original = px;
  var covered = 0.0;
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
        covered = covered + s * (1.0 - covered);
        var paint = pu.color.rgb;
        if (pu.mode.y != 0u) { paint = blended(pu.mode.y, original.rgb, pu.color.rgb); }
        if (ao > 0.0) { px = vec4<f32>((paint * s + px.rgb * px.a * (1.0 - s)) / ao, ao); }
      }
      changed = true;
    }
  }
  if (changed) { canvas[idx] = pack4x8unorm(px); }
}
