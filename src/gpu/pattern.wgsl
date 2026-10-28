// Tiled fill: a shared texture repeated over the target with scale / rotation / offset.
struct U {
  size: vec2<f32>, tex: vec2<f32>,
  xf: vec4<f32>,      // scale, rotation (rad), offset x, offset y (target px)
  tint: vec4<f32>,    // rgb, opacity
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  var p = array<vec2<f32>, 3>(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
  return vec4(p[i], 0.0, 1.0);
}
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  var q = pos.xy - u.size * 0.5 - u.xf.zw;
  let c = cos(-u.xf.y); let sn = sin(-u.xf.y);
  q = vec2<f32>(q.x * c - q.y * sn, q.x * sn + q.y * c) / max(u.xf.x, 1.0e-3);
  let col = textureSampleLevel(t, s, q / u.tex + vec2<f32>(0.5), 0.0);
  return vec4<f32>(col.rgb * u.tint.rgb, col.a * u.tint.w);
}
