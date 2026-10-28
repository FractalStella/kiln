// Procedural viscous liquid: smooth union of tapered capsules (SDF) shaded as a glossy translucent blob. One fullscreen pass into the layer's texture.
struct U {
  size: vec2<f32>, n: u32, p0: u32,
  color: vec4<f32>,   // rgb, opacity
  shade: vec4<f32>,   // gloss, edge darkening, smooth-union width, unused
  prims: array<vec4<f32>, 768>,   // per primitive: (ax, ay, bx, by), (r0, r1, k multiplier, unused)
};
@group(0) @binding(0) var<uniform> u: U;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  var p = array<vec2<f32>, 3>(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
  return vec4(p[i], 0.0, 1.0);
}
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let p = pos.xy;
  var d = 1.0e5; var g = vec2<f32>(0.0, 1.0); var rr = 8.0;
  for (var i = 0u; i < u.n; i = i + 1u) {
    let a = u.prims[i * 2u]; let b = u.prims[i * 2u + 1u];
    let pa = a.xy; let ba = a.zw - a.xy;
    let h = clamp(dot(p - pa, ba) / max(dot(ba, ba), 1.0e-6), 0.0, 1.0);
    let v = p - (pa + ba * h); let len = max(length(v), 1.0e-4);
    let r = mix(b.x, b.y, h); let di = len - r; let gi = v / len;
    let k = max(u.shade.z * b.z, 1.0e-3);
    let w = clamp(0.5 + 0.5 * (di - d) / k, 0.0, 1.0);   // weight of the running minimum
    let nd = mix(di, d, w) - k * w * (1.0 - w);
    g = mix(gi, g, w); rr = mix(r, rr, w); d = nd;
  }
  let cov = clamp(0.5 - d, 0.0, 1.0);
  if (cov <= 0.0) { return vec4<f32>(0.0); }
  let gl = u.shade.x;
  let depth = clamp(-d / max(rr, 2.0), 0.0, 1.0);
  let edge = 1.0 - depth;
  let z = sqrt(max(1.0 - edge * edge, 0.03));
  let n = normalize(vec3<f32>(g * edge, z));
  let L = normalize(vec3<f32>(-0.45, -0.62, 0.64));
  let H = normalize(L + vec3<f32>(0.0, 0.0, 1.0));
  let diff = dot(n, L);
  let spec = pow(max(dot(n, H), 0.0), 38.0) * gl;
  let spec2 = pow(max(dot(n, normalize(vec3<f32>(0.5, 0.55, 0.67) + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 14.0) * gl * 0.22;
  let base = u.color.rgb;
  var col = base * (0.66 + 0.42 * diff);
  col = col * mix(1.0, 0.8, depth * 0.6);
  col = col + base * 0.5 * pow(edge, 2.5) * max(g.y, 0.0);         // light refracted through the bottom edge
  col = col * (1.0 - u.shade.y * pow(edge, 1.8));                   // dark rim
  col = mix(col, vec3<f32>(1.0), clamp(spec + spec2, 0.0, 1.0));
  var a = u.color.w * mix(0.58, 1.0, pow(edge, 1.2));
  a = max(a, clamp(spec + spec2, 0.0, 1.0) * 0.95);
  return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), a * cov);
}
