
struct U { rect: vec4<f32>, init: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var before: texture_2d<f32>;
@group(0) @binding(2) var after: texture_2d<f32>;
@group(0) @binding(3) var mask: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { var p = array<vec2<f32>, 3>(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.)); return vec4(p[i], 0.0, 1.0); }
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let p = vec2<i32>(pos.xy);
  let b = textureLoad(before, p, 0); let a = textureLoad(after, p, 0);
  let q = pos.xy - u.rect.xy; var m = u.init.x;
  if (q.x >= 0.0 && q.y >= 0.0 && q.x < u.rect.z && q.y < u.rect.w) { m = textureLoad(mask, vec2<i32>(q), 0).r; }
  return mix(b, a, m);
}