// Liquid 2: smooth union of tapered capsules (SDF) shaded in one of several selectable STYLES (gel, water, milky, cartoon, anime, ink / paint, glow goo).
// One fullscreen pass, three outputs:
// 0 = straight-alpha colour of the layer texture
// 1 = refraction data (nx, ny packed to 0..1, thickness, coverage) read by the compositor
// 2 = emission (rgb, premultiplied halo of the glow, added / screened over the backdrop by the compositor)
// The surface normal comes from a thickness (sphere cap) profile of the smooth-union distance and its gradient, so every highlight / reflection follows the shape.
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
  s5: vec4<f32>,   // gravity dir xy, glow radius, glow falloff
  s6: vec4<f32>,   // style, contact shadow, sheen, environment reflection
  s7: vec4<f32>,   // diffuse wrap, meniscus, bands, bulge
  s8: vec4<f32>,   // shine size, grain, unused, unused
  s9: vec4<f32>,
  s10: vec4<f32>,
  s11: vec4<f32>,
  s12: vec4<f32>,
  s13: vec4<f32>,
  s14: vec4<f32>,
  s15: vec4<f32>,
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
struct Out { @location(0) col: vec4<f32>, @location(1) refr: vec4<f32>, @location(2) glow: vec4<f32> };
struct Fld { d: f32, g: vec2<f32>, rr: f32, kd: f32 };
fn field(p: vec2<f32>) -> Fld {
  var d = 1.0e5; var g = vec2<f32>(0.0, 1.0); var rr = 8.0; var kd = 0.0;
  let cnt = min(u.n, 900u);
  for (var i = 0u; i < cnt; i = i + 1u) {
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
  return Fld(d, g, rr, kd);
}
// surface description handed to the style functions
struct S { n: vec3<f32>, g: vec2<f32>, depth: f32, edge: f32, nl: f32, nh: f32, nh2: f32, base: vec3<f32>, p: vec2<f32>, rr: f32, far: f32 };
fn sstep(a: f32, b: f32, x: f32) -> f32 { return clamp((x - a) / max(b - a, 1.0e-4), 0.0, 1.0); }
fn smooth01(x: f32) -> f32 { let t = clamp(x, 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
// sky / ground gradient seen in a reflection vector (y down: -r.y = up) with a soft window light
fn env_at(r: vec3<f32>) -> f32 {
  let up = -r.y;
  var e = mix(0.08, 0.95, smooth01((up + 0.45) / 1.3));
  let wl = vec2<f32>(u.s1.y, u.s1.z) * 0.8;
  let wd = abs(r.xy - wl) / vec2<f32>(0.34, 0.2);
  e = e + 0.9 * (1.0 - smooth01(max(wd.x, wd.y) - 0.15)) * 0.5;
  return e;
}

// ---- (0) realistic gel / gloss ----
fn st_gel(s: S) -> vec4<f32> {
  let L = normalize(vec3<f32>(u.s1.y, u.s1.z, u.s1.w));
  let wrap = u.s7.x;
  let wr = clamp((s.nl + wrap) / (1.0 + wrap), 0.0, 1.0);
  var col = s.base * (0.34 + 0.78 * wr);
  // deeper liquid absorbs: more saturated, a little darker, light bleeding through at the back side
  col = mix(col, s.base * s.base * 1.25, 0.5 * s.depth);
  let back = clamp(0.5 - 0.5 * s.nl, 0.0, 1.0);
  col = col + u.c4.rgb * u.c4.w * (0.10 + 0.6 * pow(s.depth, 0.75)) * (0.5 + 0.5 * back);
  // light focused through the volume onto the side away from the lamp (bright inner crescent)
  col = col + mix(s.base, u.c4.rgb, 0.5) * (0.25 + 0.5 * u.c4.w) * pow(s.far, 2.2) * smooth01((s.edge - 0.25) / 0.5) * (1.0 - smooth01((s.edge - 0.88) / 0.1));
  // environment reflection + fresnel
  let R = vec3<f32>(2.0 * s.n.z * s.n.xy, 2.0 * s.n.z * s.n.z - 1.0);
  let F = 0.04 + 0.96 * pow(1.0 - s.n.z, 5.0);
  let Fu = u.s2.x * pow(s.edge, u.s2.y);
  let refl = clamp((F * 1.4 + Fu * 0.8) * u.s6.w, 0.0, 1.0);
  col = mix(col, u.c2.rgb * env_at(R), refl * 0.85);
  // tight specular + broad sheen
  let spec = pow(s.nh, u.s1.x) * u.c2.w * 1.6;
  let sheen = (pow(s.nh, max(u.s1.x * 0.12, 2.0)) * 0.20 + pow(s.nh, max(u.s1.x * 0.35, 3.0)) * 0.28) * u.s6.z * u.c2.w;
  col = col + u.c2.rgb * (spec + sheen);
  // meniscus rim light on the lit side, dark core / edge
  let m = u.s7.y * (1.0 - smooth01(s.depth / 0.22));
  col = col + u.c2.rgb * 0.30 * m * clamp(0.5 + 0.5 * dot(s.g, normalize(L.xy + vec2<f32>(1.0e-4, 0.0))), 0.0, 1.0);
  col = col * (1.0 - u.s0.y * pow(s.edge, 1.8));
  let at = mix(1.0 - u.s2.z, 1.0, pow(s.edge, 1.2));
  var a = u.c0.w * at;
  a = max(a, clamp(spec * 0.95, 0.0, 1.0));
  a = max(a, refl * 0.75 * u.c0.w);
  a = max(a, clamp(m * 0.4, 0.0, 1.0) * u.c0.w);
  return vec4<f32>(col, a);
}

// ---- (1) water / clear ----
fn st_water(s: S) -> vec4<f32> {
  let wr = clamp((s.nl + 0.5) / 1.5, 0.0, 1.0);
  var col = s.base * (0.82 + 0.25 * wr);
  col = mix(col, s.base * s.base, 0.35 * s.depth);
  // caustic-ish bright arc where the volume focuses light, wobbling with a slow noise
  let q = s.p / (0.45 * s.rr + 6.0);
  let wob = 0.65 + 0.7 * vnoise(q + vec2<f32>(u.s4.z * 0.0, 0.0));
  let cau = pow(s.far, 3.0) * smooth01((s.edge - 0.3) / 0.35) * (1.0 - smooth01((s.edge - 0.82) / 0.14)) * wob;
  col = col + mix(vec3<f32>(1.0), s.base, 0.35) * cau * (0.5 + 0.8 * u.s6.z);
  col = col + u.c4.rgb * u.c4.w * (0.15 + 0.5 * s.depth);
  let R = vec3<f32>(2.0 * s.n.z * s.n.xy, 2.0 * s.n.z * s.n.z - 1.0);
  let F = 0.02 + 0.98 * pow(1.0 - s.n.z, 4.0);
  let Fu = u.s2.x * pow(s.edge, u.s2.y);
  let refl = clamp((F * 1.6 + Fu) * u.s6.w, 0.0, 1.0);
  col = mix(col, u.c2.rgb * env_at(R), refl * 0.9);
  let spec = pow(s.nh, u.s1.x) * u.c2.w * 1.5;
  let band = pow(s.nh, max(u.s1.x * 0.22, 4.0)) * 0.30 * u.s6.z * u.c2.w;
  col = col + u.c2.rgb * (spec + band);
  col = col * (1.0 - u.s0.y * pow(s.edge, 2.0)) * (1.0 - 0.45 * smooth01((s.edge - 0.86) / 0.12));
  var a = u.c0.w * mix(1.0 - u.s2.z, 1.0, pow(s.edge, 1.6));
  a = max(a, band * 0.8);
  a = max(a, 0.45 * smooth01((s.edge - 0.86) / 0.12) * u.c0.w);
  a = max(a, refl * 0.85);
  a = max(a, clamp(spec, 0.0, 1.0));
  a = max(a, clamp(cau * 0.7, 0.0, 1.0));
  return vec4<f32>(col, a);
}

// ---- (2) milky / opaque thick ----
fn st_milky(s: S) -> vec4<f32> {
  let wrap = max(u.s7.x, 0.6);
  let wr = clamp((s.nl + wrap) / (1.0 + wrap), 0.0, 1.0);
  var col = s.base * (0.50 + 0.42 * wr);
  // strong subsurface: warm light scattering through the thick body, brightest in the middle and on the shadow side
  let back = clamp(0.5 - 0.5 * s.nl, 0.0, 1.0);
  col = col + (u.c4.rgb - s.base * 0.8) * u.c4.w * (0.06 + 0.16 * s.depth) * (0.5 + 0.5 * back);
  col = mix(col, col * u.c1.rgb * 1.6, 0.30 * u.c1.w * pow(s.edge, 1.6));
  let spec = pow(s.nh, u.s1.x) * u.c2.w * 0.6;
  let sheen = pow(s.nh, max(u.s1.x * 0.2, 2.0)) * 0.16 * u.s6.z * u.c2.w;
  col = col + u.c2.rgb * (spec + sheen);
  let F = 0.04 + 0.96 * pow(1.0 - s.n.z, 5.0);
  col = mix(col, u.c2.rgb, clamp(F * u.s6.w * 0.6 + u.s2.x * pow(s.edge, u.s2.y) * 0.5, 0.0, 1.0) * 0.5);
  col = col * (1.0 - u.s0.y * pow(s.edge, 2.2) * 0.8);
  var a = u.c0.w * mix(1.0 - u.s2.z, 1.0, smooth01(s.depth / 0.35));
  a = max(a, clamp(spec, 0.0, 1.0) * 0.9);
  return vec4<f32>(col, a);
}

// ---- (3) cartoon / cel ----
fn st_cartoon(s: S) -> vec4<f32> {
  let lit = clamp(s.nl * 0.5 + 0.5, 0.0, 1.0);
  let nb = max(u.s7.z, 2.0);
  let x = lit * nb; let b = floor(x); let fr = fract(x);
  let band = (b + smooth01((fr - 0.5) / 0.08 + 0.5)) / nb;
  let shade = mix(s.base * vec3<f32>(0.52, 0.55, 0.74), s.base * 1.06 + vec3<f32>(0.04), clamp(band * (nb / (nb - 1.0)) - 0.15, 0.0, 1.0));
  var col = shade;
  // crisp stylised shine: a blob where the normal faces the lamp and a thin streak from a second lamp
  let e1 = 1.0 - s.nh; let e2 = 1.0 - s.nh2;
  let blob = smooth01((0.04 * u.s8.x - e1) / 0.006);
  let streak = smooth01((0.042 * u.s8.x - e2) / 0.006) * smooth01((e2 - 0.016 * u.s8.x) / 0.006);
  let sh = clamp(blob + streak * 0.9, 0.0, 1.0) * clamp(u.c2.w, 0.0, 1.0);
  col = mix(col, u.c2.rgb, sh);
  // rim: a slightly lighter band hugging the shadow side
  col = mix(col, col * 1.12 + vec3<f32>(0.03), 0.5 * smooth01((s.edge - 0.8) / 0.08) * (1.0 - smooth01((s.edge - 0.9) / 0.06)) * s.far);
  col = col * (1.0 - u.s0.y * 0.5 * smooth01((s.edge - 0.88) / 0.1));
  let a = max(u.c0.w, sh);
  return vec4<f32>(col, a);
}

// ---- (4) anime gloss ----
fn st_anime(s: S) -> vec4<f32> {
  let L = normalize(vec3<f32>(u.s1.y, u.s1.z, u.s1.w));
  // flat base with a soft gradient (lighter towards the lamp, deeper at the far edge), one soft cel shadow
  var col = s.base * (0.86 + 0.20 * clamp(s.nl, -1.0, 1.0));
  col = mix(col, col * mix(vec3<f32>(1.0), u.c1.rgb * 2.0, 0.5 * u.c1.w), 0.55 * pow(s.edge, 1.6));
  let sh2 = smooth01((0.18 - s.nl) / 0.06) * smooth01((s.edge - 0.15) / 0.2);
  col = mix(col, col * vec3<f32>(0.82, 0.82, 0.95), sh2 * 0.5);
  // sharp white specular shapes
  let big = smooth01((0.05 * u.s8.x - (1.0 - s.nh)) / 0.006);
  let dot2 = smooth01((0.006 * u.s8.x - (1.0 - s.nh2)) / 0.003);
  let sh = clamp(big + dot2, 0.0, 1.0) * clamp(u.c2.w, 0.0, 1.0);
  col = mix(col, u.c2.rgb, sh);
  // thin coloured rim light on the far side
  let rim = smooth01((s.edge - 0.78) / 0.05) * (1.0 - smooth01((s.edge - 0.9) / 0.05)) * s.far;
  col = mix(col, mix(s.base, vec3<f32>(1.0), 0.55), rim * 0.7);
  col = col * (1.0 - u.s0.y * 0.4 * smooth01((s.edge - 0.9) / 0.08));
  let a = max(u.c0.w, sh);
  return vec4<f32>(col, a);
}

// ---- (5) ink / paint ----
fn st_ink(s: S) -> vec4<f32> {
  let wr = clamp((s.nl + 0.6) / 1.6, 0.0, 1.0);
  var col = s.base * (0.84 + 0.2 * wr);
  let gr = vnoise(s.p / 3.5) * 0.4 + vnoise(s.p / 9.0) * 0.4 + vnoise(s.p / 24.0) * 0.2;
  col = col * (1.0 + (gr - 0.5) * u.s8.y * 0.5);
  // paint pools darker at the edge, with a thin dry lighter lip
  col = col * (1.0 - u.s0.y * pow(s.edge, 2.0));
  col = mix(col, col * 1.18 + vec3<f32>(0.02), 0.5 * smooth01((s.edge - 0.7) / 0.1) * (1.0 - smooth01((s.edge - 0.9) / 0.08)));
  let spec = pow(s.nh, u.s1.x) * u.c2.w * 0.35;
  col = col + u.c2.rgb * spec;
  let a = max(u.c0.w * mix(1.0 - u.s2.z, 1.0, smooth01(s.depth / 0.2)), spec);
  return vec4<f32>(col, a);
}

// ---- (6) glow goo ----
fn st_glow(s: S) -> vec4<f32> {
  let core = pow(s.depth, 1.25);
  let wr = clamp((s.nl + 0.5) / 1.5, 0.0, 1.0);
  var col = s.base * 0.32 * (0.5 + 0.5 * wr);
  let pl = 0.82 + 0.36 * vnoise(s.p / (0.5 * s.rr + 5.0) + vec2<f32>(u.s4.z * 0.6, -u.s4.z * 0.35));
  col = col + u.c5.rgb * (0.30 + 1.1 * core) * pl * (0.5 + 0.5 * min(u.c5.w, 1.5));
  col = mix(col, vec3<f32>(1.0), clamp(core * core * 0.55 * u.c5.w, 0.0, 0.7));
  col = col + u.c4.rgb * u.c4.w * 0.25 * s.depth;
  col = col + u.c5.rgb * 0.55 * pow(s.edge, 2.5);
  let spec = pow(s.nh, u.s1.x) * u.c2.w;
  col = col + u.c2.rgb * spec;
  col = col * (1.0 - u.s0.y * pow(s.edge, 2.0) * 0.6);
  let a = max(u.c0.w * mix(1.0 - u.s2.z, 1.0, pow(s.edge, 1.3)), clamp(spec, 0.0, 1.0));
  return vec4<f32>(col, a);
}

@fragment fn fs(@builtin(position) pos: vec4<f32>) -> Out {
  var o: Out; o.col = vec4<f32>(0.0); o.refr = vec4<f32>(0.5, 0.5, 0.0, 0.0); o.glow = vec4<f32>(0.0);
  let p = pos.xy;
  let style = u32(u.s6.x + 0.5);
  var f = field(p);
  var d = f.d;
  // dry-brush / painterly silhouette
  if (style == 5u && u.s8.y > 0.0) { d = d + ((vnoise(p / 3.0) - 0.5) * 2.2 + (vnoise(p / 13.0) - 0.5) * 3.0) * u.s8.y; }
  let aa = max(u.s0.z, 1.1);
  let ow = u.c6.w;
  let cov_in = clamp(0.5 - d / aa, 0.0, 1.0);
  let cov_out = clamp(0.5 - (d - ow) / aa, 0.0, 1.0);
  // glow halo outside the edge (goes to the emission target: added / screened by the compositor)
  let gr = max(u.s5.z, 1.0);
  let gx = max(d, 0.0) / gr;
  let halo = u.c5.w * exp(-gx * 3.2 * max(u.s5.w, 0.05)) * (1.0 - smooth01((gx - 0.8) / 0.6)) * mix(0.3, 1.0, smooth01(d / aa + 0.5));
  let dith = (hash2(p) - 0.5) / 255.0;
  if (halo > 0.002) { o.glow = vec4<f32>(clamp(u.c5.rgb * min(halo, 1.2) + vec3<f32>(dith), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0); }
  // contact shadow: the liquid's own distance sampled at an offset away from the lamp
  var sha = 0.0;
  let sh_str = u.s6.y;
  if (sh_str > 0.0 && cov_out < 1.0) {
    let L2 = normalize(vec2<f32>(u.s1.y, u.s1.z) + vec2<f32>(1.0e-4, 0.0));
    let rr0 = max(f.rr, 4.0);
    let off = -L2 * (2.0 + 0.22 * rr0);
    let sr = 3.0 + 0.30 * rr0;
    if (d < sr + 2.0 + 0.22 * rr0 + 2.0) {
      let fs2 = field(p + off);
      sha = sh_str * smooth01(1.0 - (fs2.d + sr * 0.35) / (sr * 1.35)) * (1.0 - cov_in);
    }
  }
  if (cov_out <= 0.0 && sha < 0.004) { return o; }
  let depth = clamp(-d / max(f.rr, 2.0), 0.0, 1.0);
  let edge = 1.0 - depth;
  let pw = u.s0.w;
  let zz = pow(max(1.0 - edge * edge, 0.04), 0.5 * pw) / max(u.s7.w, 0.2);
  var n = normalize(vec3<f32>(f.g * edge, zz));
  // meniscus: the very rim curls the surface the other way (bright rim line, dark core)
  let mn = u.s7.y * (1.0 - smooth01(depth / 0.14));
  n = normalize(vec3<f32>(n.xy * (1.0 - 1.5 * mn), n.z));
  if (u.s3.x > 0.0) {
    let q = p / u.s3.y; let e = 0.7;
    let nx = vnoise(q + vec2(e, 0.0)) - vnoise(q - vec2(e, 0.0)); let ny = vnoise(q + vec2(0.0, e)) - vnoise(q - vec2(0.0, e));
    n = normalize(n + vec3<f32>(nx, ny, 0.0) * u.s3.x * 1.6);
  }
  let L = normalize(vec3<f32>(u.s1.y, u.s1.z, u.s1.w));
  let H = normalize(L + vec3<f32>(0.0, 0.0, 1.0));
  let L2 = normalize(vec3<f32>(-u.s1.y * 0.7 + 0.15, -u.s1.z * 0.5 - 0.35, 0.85));
  let H2 = normalize(L2 + vec3<f32>(0.0, 0.0, 1.0));
  var base = u.c0.rgb;
  base = mix(base, u.c3.rgb, clamp(f.kd * u.c3.w, 0.0, 1.0));
  base = mix(base, u.c1.rgb, clamp(u.c1.w * pow(edge, 1.5), 0.0, 1.0));
  var s: S;
  s.n = n; s.g = f.g; s.depth = depth; s.edge = edge; s.nl = dot(n, L); s.nh = max(dot(n, H), 0.0); s.nh2 = max(dot(n, H2), 0.0);
  s.base = base; s.p = p; s.rr = f.rr;
  s.far = clamp(dot(n.xy, -normalize(L.xy + vec2<f32>(1.0e-4, 0.0))), 0.0, 1.0);
  var r4: vec4<f32>;
  switch style {
    case 1u: { r4 = st_water(s); }
    case 2u: { r4 = st_milky(s); }
    case 3u: { r4 = st_cartoon(s); }
    case 4u: { r4 = st_anime(s); }
    case 5u: { r4 = st_ink(s); }
    case 6u: { r4 = st_glow(s); }
    default: { r4 = st_gel(s); }
  }
  var col = r4.rgb; var a = r4.a;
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
    let cs = 14.0; let cell = floor(p / cs); let fq = fract(p / cs) - 0.5;
    let jx = hash2(cell) - 0.5; let jy = hash2(cell + 7.0) - 0.5;
    let rad = (0.12 + 0.3 * hash2(cell + 3.0)) * u.s3.z + 0.02;
    let on = step(hash2(cell + 11.0), u.s3.z);
    let dd = length(fq - vec2(jx, jy) * 0.5);
    let ring = smoothstep(rad, rad - 0.06, dd) - smoothstep(rad - 0.06, rad - 0.16, dd);
    let fill = smoothstep(rad, rad - 0.05, dd) * 0.18;
    foam_a = (ring * 0.7 + fill) * on * smoothstep(0.05, 0.4, depth);
    col = mix(col, vec3<f32>(1.0), clamp(foam_a, 0.0, 1.0) * 0.8);
    // a tiny highlight on each bubble
    let hl = smoothstep(0.07, 0.0, length(fq - vec2(jx, jy) * 0.5 - vec2(-rad * 0.35, -rad * 0.35))) * on * smoothstep(0.05, 0.4, depth);
    col = mix(col, vec3<f32>(1.0), clamp(hl, 0.0, 1.0));
  }
  // texture overlay
  if (u.has_tex != 0u && u.s4.y > 0.0) {
    let ts = vec2<f32>(textureDimensions(ovl)) * u.s4.x;
    let t = textureSampleLevel(ovl, samp, p / ts, 0.0);
    col = mix(col, col * (t.rgb * 1.7), clamp(u.s4.y * t.a, 0.0, 1.0));
  }
  // emission inside the body
  if (style != 6u) { col = col + u.c5.rgb * u.c5.w * 0.25 * (0.3 + 0.7 * pow(depth, 0.6)); }
  a = max(a, foam_a * 0.7);
  col = clamp(col + vec3<f32>(dith), vec3<f32>(0.0), vec3<f32>(1.0));
  var rgb = col; var alpha = clamp(a, 0.0, 1.0) * cov_in;
  if (ow > 0.0) {
    alpha = max(alpha, cov_out * max(u.c0.w, 0.9));
    rgb = mix(u.c6.rgb, col, clamp(cov_in * 1.5, 0.0, 1.0));
  }
  // contact shadow under / around the body
  if (sha > 0.0) {
    let sc = u.c0.rgb * 0.12;
    let sa = sha * (1.0 - alpha);
    rgb = (rgb * alpha + sc * sa) / max(alpha + sa, 1.0e-4);
    alpha = alpha + sa;
  }
  o.col = vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(alpha, 0.0, 1.0));
  let nn = n.xy * edge * (0.4 + 0.6 * depth);
  o.refr = vec4<f32>(nn * 0.5 + 0.5, depth, cov_in);
  return o;
}
