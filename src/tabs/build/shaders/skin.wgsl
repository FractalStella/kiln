// GPU linear-blend skinning: rest vertices (11 floats: pos, nrm, uv, col) -> the mesh's vertex buffer (the viewport's only skinning path).
struct SkinV { j: vec4<u32>, w: vec4<f32> };
@group(0) @binding(0) var<storage, read> rest: array<f32>;
@group(0) @binding(1) var<storage, read> sk: array<SkinV>;
@group(0) @binding(2) var<storage, read> mats: array<mat4x4<f32>>;
@group(0) @binding(3) var<storage, read_write> outv: array<f32>;
@compute @workgroup_size(256) fn main(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
  let i = id.x + id.y * nw.x * 256u;
  if (i >= arrayLength(&sk)) { return; }
  let b = i * 11u;
  for (var c = 6u; c < 11u; c++) { outv[b + c] = rest[b + c]; }
  let p = vec4<f32>(rest[b], rest[b + 1u], rest[b + 2u], 1.0); let n = vec4<f32>(rest[b + 3u], rest[b + 4u], rest[b + 5u], 0.0);
  var s = sk[i]; let nj = arrayLength(&mats);
  var m = mat4x4<f32>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0)); var ws = 0.0;
  for (var k = 0u; k < 4u; k++) { let w = s.w[k]; let j = s.j[k]; if (w > 0.0 && j < nj) { m = m + mats[j] * w; ws += w; } }
  var pp = p.xyz; var nn = n.xyz;
  if (ws > 1e-6) { m = m * (1.0 / ws); pp = (m * p).xyz;
    // normals use the inverse-transpose of the blended 3x3 (cofactor matrix, sign-corrected): correct under non-uniform scale and mirroring
    let a0 = m[0].xyz; let a1 = m[1].xyz; let a2 = m[2].xyz; let c0 = cross(a1, a2); let c1 = cross(a2, a0); let c2 = cross(a0, a1);
    let sg = select(1.0, -1.0, dot(a0, c0) < 0.0); let tn = (c0 * n.x + c1 * n.y + c2 * n.z) * sg;
    nn = select(nn, normalize(tn), dot(tn, tn) > 1e-20); }
  outv[b] = pp.x; outv[b + 1u] = pp.y; outv[b + 2u] = pp.z; outv[b + 3u] = nn.x; outv[b + 4u] = nn.y; outv[b + 5u] = nn.z;
}
