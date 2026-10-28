// Edit-mode overlays (vertices, edges, selected faces), drawn straight from storage buffers (no vertex buffers),
// plus the matching ID-pass variants used for GPU picking.
struct Ov { model: mat4x4<f32>, p0: vec4<f32>, hov: vec4<u32> }; // p0: point size px, line width px, depth bias, 0
@group(1) @binding(0) var<uniform> ov: Ov;
@group(1) @binding(1) var<storage, read> vpos: array<vec4<f32>>;
@group(1) @binding(2) var<storage, read> vflag: array<u32>;
@group(1) @binding(3) var<storage, read> edges: array<vec2<u32>>;
@group(1) @binding(4) var<storage, read> eflag: array<u32>;
@group(1) @binding(5) var<storage, read> tris: array<vec4<u32>>;
@group(1) @binding(6) var<storage, read> fflag: array<u32>;

struct OOut { @builtin(position) p: vec4<f32>, @location(0) col: vec4<f32>, @location(1) uv: vec2<f32>, @location(2) @interpolate(flat) id: u32 };
const HIDE = vec4<f32>(2.0, 2.0, 2.0, 1.0);

fn quad(vi: u32) -> vec2<f32> {
  var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
  return q[vi];
}
@vertex fn vs_pt(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> OOut {
  var o: OOut; let c = quad(vi);
  var clip = g.view_proj * (ov.model * vec4<f32>(vpos[ii].xyz, 1.0));
  if (clip.w <= 0.0) { o.p = HIDE; return o; }
  let f = vflag[ii]; var size = ov.p0.x; var col = vec4<f32>(0.55, 0.5, 0.45, 1.0);
  if ((f & 1u) != 0u) { col = vec4<f32>(1.0, 0.42, 0.1, 1.0); }
  if (ov.hov.x == ii + 1u) { col = vec4<f32>(0.73, 0.89, 0.29, 1.0); size = size * 1.5; }
  clip = vec4<f32>(clip.xy + c * size / g.screen.xy * clip.w, clip.z + ov.p0.z * clip.w, clip.w);
  o.p = clip; o.col = col; o.uv = c; o.id = ii + 1u; return o;
}
@vertex fn vs_ln(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> OOut {
  var o: OOut; let e = edges[ii]; let c = quad(vi);
  let ca = g.view_proj * (ov.model * vec4<f32>(vpos[e.x].xyz, 1.0)); let cb = g.view_proj * (ov.model * vec4<f32>(vpos[e.y].xyz, 1.0));
  if (ca.w <= 0.0 || cb.w <= 0.0) { o.p = HIDE; return o; }
  let na = ca.xy / ca.w * g.screen.xy * 0.5; let nb = cb.xy / cb.w * g.screen.xy * 0.5;
  var d = nb - na; if (length(d) < 1e-4) { d = vec2<f32>(1.0, 0.0); } d = normalize(d); let perp = vec2<f32>(-d.y, d.x);
  let f = eflag[ii]; var w = ov.p0.y; var col = vec4<f32>(0.62, 0.55, 0.42, 1.0);
  if ((f & 1u) != 0u) { col = vec4<f32>(1.0, 0.42, 0.1, 1.0); }
  if (ov.hov.y == ii + 1u) { col = vec4<f32>(0.73, 0.89, 0.29, 1.0); w = w * 1.8; }
  let base = select(ca, cb, c.x > 0.0);
  let off = (perp * c.y * w * 0.5 + d * c.x * w * 0.5) / (g.screen.xy * 0.5);
  o.p = vec4<f32>(base.xy + off * base.w, base.z + ov.p0.z * base.w, base.w); o.col = col; o.uv = c; o.id = ii + 1u; return o;
}
@vertex fn vs_tri(@builtin(vertex_index) vi: u32) -> OOut {
  var o: OOut; let ti = vi / 3u; let k = vi % 3u; let t = tris[ti];
  let f = fflag[t.w];
  if ((f & 1u) == 0u && ov.hov.z != t.w + 1u) { o.p = HIDE; return o; }
  var idx = t.x; if (k == 1u) { idx = t.y; } else if (k == 2u) { idx = t.z; }
  let clip = g.view_proj * (ov.model * vec4<f32>(vpos[idx].xyz, 1.0));
  o.p = clip; o.col = select(vec4<f32>(0.73, 0.89, 0.29, 0.3), vec4<f32>(1.0, 0.42, 0.1, 0.38), (f & 1u) != 0u); o.uv = vec2<f32>(0.0); o.id = t.w + 1u; return o;
}
// depth-only prepass for hidden-element rejection (every face), id 0
@vertex fn vs_depth(@builtin(vertex_index) vi: u32) -> OOut {
  var o: OOut; let t = tris[vi / 3u]; let k = vi % 3u;
  var idx = t.x; if (k == 1u) { idx = t.y; } else if (k == 2u) { idx = t.z; }
  o.p = g.view_proj * (ov.model * vec4<f32>(vpos[idx].xyz, 1.0)); o.col = vec4<f32>(0.0); o.uv = vec2<f32>(0.0); o.id = 0u; return o;
}
@fragment fn fs_pt(i: OOut) -> @location(0) vec4<f32> { if (length(i.uv) > 1.0) { discard; } return i.col; }
@fragment fn fs_ln(i: OOut) -> @location(0) vec4<f32> { return i.col; }
@fragment fn fs_tri(i: OOut) -> @location(0) vec4<f32> { return i.col; }
@fragment fn fs_id_pt(i: OOut) -> @location(0) u32 { if (length(i.uv) > 1.0) { discard; } return i.id; }
@fragment fn fs_id(i: OOut) -> @location(0) u32 { return i.id; }
