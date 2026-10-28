// Selection outlines for ANY number of selected objects in one draw call: all edges of all selected meshes live in one storage buffer
// (two vec4 per edge: local position + instance index bit-cast in .w), expanded to screen-space quads and transformed by the shared instance matrices,
// so dragging a selection of thousands of objects only rewrites the instance buffer.
struct OL { p0: vec4<f32>, ids: vec4<u32> }; // p0: line width px, depth bias, 0, 0 | ids.x = active object (instance) index
@group(1) @binding(0) var<uniform> ol: OL;
@group(1) @binding(1) var<storage, read> oe: array<vec4<f32>>;
struct OOut { @builtin(position) p: vec4<f32>, @location(0) col: vec4<f32> };
fn quad(vi: u32) -> vec2<f32> {
  var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
  return q[vi];
}
@vertex fn vs_ol(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> OOut {
  var o: OOut; let c = quad(vi); let a = oe[ii * 2u]; let b = oe[ii * 2u + 1u]; let inst = bitcast<u32>(a.w); let model = insts[inst].model;
  let ca = g.view_proj * (model * vec4<f32>(a.xyz, 1.0)); let cb = g.view_proj * (model * vec4<f32>(b.xyz, 1.0));
  if (ca.w <= 0.0 || cb.w <= 0.0) { o.p = vec4<f32>(2.0, 2.0, 2.0, 1.0); return o; }
  let na = ca.xy / ca.w * g.screen.xy * 0.5; let nb = cb.xy / cb.w * g.screen.xy * 0.5;
  var d = nb - na; if (length(d) < 1e-4) { d = vec2<f32>(1.0, 0.0); } d = normalize(d); let perp = vec2<f32>(-d.y, d.x);
  let base = select(ca, cb, c.x > 0.0); let w = ol.p0.x;
  let off = (perp * c.y * w * 0.5 + d * c.x * w * 0.5) / (g.screen.xy * 0.5);
  o.p = vec4<f32>(base.xy + off * base.w, base.z + ol.p0.y * base.w, base.w);
  o.col = select(vec4<f32>(0.62, 0.55, 0.42, 1.0), vec4<f32>(1.0, 0.42, 0.1, 1.0), inst == ol.ids.x);
  return o;
}
@fragment fn fs_ol(i: OOut) -> @location(0) vec4<f32> { return i.col; }
