// Liquid 2: smooth union of tapered capsules (SDF) shaded as a customisable translucent liquid. One fullscreen pass, two outputs:
// 0 = straight-alpha colour of the layer texture, 1 = refraction data (nx, ny packed to 0..1, thickness, coverage) read by the compositor.
struct U {
  size: vec2<f32>, n: u32, has_tex: u32,
  c0: vec4<f32>,   // base rgb, opacity
  c1: vec4<f32>,   // edge rgb, edge mix
  c2: vec4<f32>,   // highlight rgb, specular strength
  c3: vec4<f32>,   // drip rgb, drip mix
  c4: vec4<f32>,   // subsurface rgb, strength
  c5: vec4<f32>,   // glow rgb, strength
  c6: vec4<f32>,   // outline rgb, width
  s0: vec4<f32>,   // union width, edge darkening, edge softness, profile
  s1: vec4<f32>,   // specular power, light x, light y, light height
  s2: vec4<f32>,   // fresnel, fresnel power, opacity falloff, refraction px
  s3: vec4<f32>,   // noise amount, noise scale, foam, streaks
  s4: vec4<f32>,   // texture scale, texture strength, time, seed
  s5: vec4<f32>,   // gravity dir xy
  s6: vec4<f32>,
  s7: vec4<f32>,
  prims: array<vec4<f32>, 1800>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var ovl: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  var p = array<vec2<f32>, 3>(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
  return vec4(p[i], 0.0, 1.0);
}
fn hash2(p: vec2<f32>) -> f32 { return fract(sin(dot(p + u.s4.w * 1.37, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn vnoise(p: vec2<f32>) -> f32 {
  let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), w.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), w.x), w.y);
}
struct Out { @location(0) col: vec4<f32>, @location(1) refr: vec4<f32> };
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> Out {
  var o: Out; o.col = vec4<f32>(0.0); o.refr = vec4<f32>(0.5, 0.5, 0.0, 0.0);
  let p = pos.xy;
  var d = 1.0e5; var g = vec2<f32>(0.0, 1.0); var rr = 8.0; var kd = 0.0;
  for (var i = 0u; i < u.n; i = i + 1u) {
    let a = u.prims[i * 2u]; let b = u.prims[i * 2u + 1u];
    let pa = a.xy; let ba = a.zw - a.xy;
    let h = clamp(dot(p - pa, ba) / max(dot(ba, ba), 1.0e-6), 0.0, 1.0);
    let v = p - (pa + ba * h); let len = max(length(v), 1.0e-4);
    let r = mix(b.x, b.y, h); let di = len - r; let gi = v / len;
    let k = max(u.s0.x * b.z, 1.0e-3);
    let w = clamp(0.5 + 0.5 * (di - d) / k, 0.0, 1.0);
    let nd = mix(di, d, w) - k * w * (1.0 - w);
    g = mix(gi, g, w); rr = mix(r, rr, w); kd = mix(b.w, kd, w); d = nd;
  }
  let soft = u.s0.z;
  let ow = u.c6.w;
  let cov_in = clamp(0.5 - d / soft, 0.0, 1.0);
  let cov_out = clamp(0.5 - (d - ow) / soft, 0.0, 1.0);
  // emission halo outside the edge
  let halo = u.c5.w * 0.5 * exp(-max(d, 0.0) / (6.0 + 0.5 * rr)) * select(0.0, 1.0, d > 0.0);
  if (cov_out <= 0.0 && halo < 0.004) { return o; }
  let depth = clamp(-d / max(rr, 2.0), 0.0, 1.0);
  let edge = 1.0 - depth;
  let pw = u.s0.w;
  var z = pow(max(1.0 - edge * edge, 0.03), 0.5 * pw);
  var n = normalize(vec3<f32>(g * edge, z));
  // surface variation: perturb the normal with value noise
  if (u.s3.x > 0.0) {
    let q = p / u.s3.y; let e = 0.7;
    let nx = vnoise(q + vec2(e, 0.0)) - vnoise(q - vec2(e, 0.0)); let ny = vnoise(q + vec2(0.0, e)) - vnoise(q - vec2(0.0, e));
    n = normalize(n + vec3<f32>(nx, ny, 0.0) * u.s3.x * 1.6);
  }
  let L = normalize(vec3<f32>(u.s1.y, u.s1.z, u.s1.w));
  let H = normalize(L + vec3<f32>(0.0, 0.0, 1.0));
  let diff = dot(n, L);
  let spec = pow(max(dot(n, H), 0.0), u.s1.x) * u.c2.w;
  let spec2 = pow(max(dot(n, normalize(vec3<f32>(-u.s1.y * 0.9, -u.s1.z * 0.9, 0.67) + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 14.0) * u.c2.w * 0.22;
  // colour: base, gradient to the edge colour across the thickness, separate drip colour
  var base = u.c0.rgb;
  base = mix(base, u.c3.rgb, clamp(kd * u.c3.w, 0.0, 1.0));
  base = mix(base, u.c1.rgb, clamp(u.c1.w * pow(edge, 1.5), 0.0, 1.0));
  var col = base * (0.66 + 0.42 * diff);
  col = col * mix(1.0, 0.8, depth * 0.6);
  col = col + base * 0.5 * pow(edge, 2.5) * max(g.y, 0.0);
  col = col * (1.0 - u.s0.y * pow(edge, 1.8));
  // subsurface / inner glow
  col = col + u.c4.rgb * u.c4.w * pow(depth, 0.7) * (0.55 + 0.45 * max(-diff, 0.0) + 0.2);
  // streaks along gravity
  if (u.s3.w > 0.0) {
    let gd = u.s5.xy; let pd = vec2<f32>(-gd.y, gd.x);
    let sc = vec2<f32>(dot(p, pd) / 6.0, dot(p, gd) / 70.0);
    let st = vnoise(sc) * 0.7 + vnoise(sc * 2.3) * 0.3;
    col = col * (1.0 + (st - 0.5) * u.s3.w * 1.2) + vec3<f32>(1.0) * max(st - 0.7, 0.0) * u.s3.w * 0.8 * depth;
  }
  // foam / bubbles: a jittered grid of ring-lit discs
  var foam_a = 0.0;
  if (u.s3.z > 0.0) {
    let cs = 14.0; let cell = floor(p / cs); let f = fract(p / cs) - 0.5;
    let jx = hash2(cell) - 0.5; let jy = hash2(cell + 7.0) - 0.5;
    let rad = (0.12 + 0.3 * hash2(cell + 3.0)) * u.s3.z + 0.02;
    let on = step(hash2(cell + 11.0), u.s3.z);
    let dd = length(f - vec2(jx, jy) * 0.5);
    let ring = smoothstep(rad, rad - 0.06, dd) - smoothstep(rad - 0.06, rad - 0.16, dd);
    let fill = smoothstep(rad, rad - 0.05, dd) * 0.18;
    foam_a = (ring * 0.7 + fill) * on * smoothstep(0.05, 0.4, depth);
    col = mix(col, vec3<f32>(1.0), clamp(foam_a, 0.0, 1.0) * 0.8);
  }
  // fresnel rim
  let fr = u.s2.x * pow(edge, u.s2.y);
  col = mix(col, u.c2.rgb, clamp(fr, 0.0, 1.0) * 0.8);
  col = mix(col, u.c2.rgb, clamp(spec + spec2, 0.0, 1.0));
  // texture overlay
  if (u.has_tex != 0u && u.s4.y > 0.0) {
    let ts = vec2<f32>(textureDimensions(ovl)) * u.s4.x;
    let t = textureSampleLevel(ovl, samp, p / ts, 0.0);
    col = mix(col, col * (t.rgb * 1.7), clamp(u.s4.y * t.a, 0.0, 1.0));
  }
  // emission
  col = col + u.c5.rgb * u.c5.w * (0.3 + 0.7 * pow(depth, 0.6));
  var a = u.c0.w * mix(1.0 - u.s2.z, 1.0, pow(edge, 1.2));
  a = max(a, clamp(spec + spec2, 0.0, 1.0) * 0.95);
  a = max(a, clamp(fr, 0.0, 1.0) * 0.6);
  a = max(a, foam_a * 0.7);
  col = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
  // outline: a ring of the outline colour around the fill
  var rgb = col; var alpha = a * cov_in;
  if (ow > 0.0) {
    alpha = max(a * cov_in, cov_out * u.c0.w);
    rgb = mix(u.c6.rgb, col, clamp(cov_in * 1.5, 0.0, 1.0));
  }
  if (halo > 0.0) {
    let ha = clamp(halo, 0.0, 1.0);
    rgb = (rgb * alpha + u.c5.rgb * ha * (1.0 - alpha)) / max(alpha + ha * (1.0 - alpha), 1.0e-4);
    alpha = alpha + ha * (1.0 - alpha);
  }
  o.col = vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
  let nn = n.xy * edge * (0.4 + 0.6 * depth);
  o.refr = vec4<f32>(nn * 0.5 + 0.5, depth, cov_in);
  return o;
}
