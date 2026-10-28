// GPU box-select: project every vertex of the mesh and flag those inside the screen rectangle.
struct P { mvp: mat4x4<f32>, rect: vec4<f32>, n: vec4<u32> };
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<storage, read> vpos: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;
@compute @workgroup_size(256) fn main(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
  let i = id.x + id.y * nw.x * 256u;
  if (i >= p.n.x) { return; }
  let c = p.mvp * vec4<f32>(vpos[i].xyz, 1.0);
  var inside = 0u;
  if (c.w > 0.0) {
    let n = c.xyz / c.w;
    if (n.z > 0.0 && n.z < 1.0 && n.x >= p.rect.x && n.x <= p.rect.z && n.y >= p.rect.y && n.y <= p.rect.w) { inside = 1u; }
  }
  out[i] = inside;
}
