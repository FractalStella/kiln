struct Mat { color: vec4<f32>, emis: vec4<f32>, flags: vec4<f32>, coat: vec4<f32>, tint: vec4<f32>, maps: vec4<f32> };
@group(1) @binding(0) var<uniform> mat: Mat;
@group(1) @binding(1) var tex: texture_2d<f32>;
@group(1) @binding(2) var ntex: texture_2d<f32>;
@group(1) @binding(3) var orm_tex: texture_2d<f32>;

fn world_light(d: vec3<f32>) -> vec3<f32> {
  var c = g.sh[0].rgb * 0.282095;
  c += g.sh[1].rgb * (0.488603 * d.y) + g.sh[2].rgb * (0.488603 * d.z) + g.sh[3].rgb * (0.488603 * d.x);
  c += g.sh[4].rgb * (1.092548 * d.x * d.y) + g.sh[5].rgb * (1.092548 * d.y * d.z) + g.sh[6].rgb * (0.315392 * (3.0 * d.z * d.z - 1.0));
  c += g.sh[7].rgb * (1.092548 * d.x * d.z) + g.sh[8].rgb * (0.546274 * (d.x * d.x - d.y * d.y));
  return max(c, vec3<f32>(0.0));
}

fn parallax(uv: vec2<f32>, n: vec3<f32>, v: vec3<f32>, dp1: vec3<f32>, dp2: vec3<f32>, du1: vec2<f32>, du2: vec2<f32>, depth: f32, h: f32) -> vec2<f32> {
  let r1 = cross(dp2, n); let r2 = cross(n, dp1);
  let hand = select(-1.0, 1.0, dot(dp1, r1) >= 0.0);
  let t = (r1 * du1.x + r2 * du2.x) * hand; let b = (r1 * du1.y + r2 * du2.y) * hand;
  let longest = max(dot(t, t), dot(b, b));
  if (longest < 1e-24) { return uv; }
  let k = inverseSqrt(longest);
  let flat_view = vec2<f32>(dot(v, t * k), dot(v, b * k)) / max(dot(v, n), 0.35);
  return uv + flat_view * ((h - 0.5) * depth);
}

struct VIn { @location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) col: vec3<f32>, @builtin(instance_index) ii: u32, @builtin(vertex_index) vid: u32 };
struct VOut {
  @builtin(position) p: vec4<f32>,
  @location(0) wp: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>,
  @location(3) @interpolate(linear) uva: vec2<f32>,
  @location(4) col: vec3<f32>,
  @location(5) bary: vec3<f32>,
};

@vertex fn vs(v: VIn) -> VOut {
  let m = insts[v.ii];
  let wp = m.model * vec4<f32>(v.pos, 1.0);
  var clip = g.view_proj * wp;
  if (g.psx.x > 0.5 && clip.w > 0.0) {
    let r = g.psx.yz;
    clip = vec4<f32>(floor(clip.xy / clip.w * r + 0.5) / r * clip.w, clip.z, clip.w);
  }
  var o: VOut;
  o.p = clip; o.wp = wp.xyz; o.n = (m.nrm * vec4<f32>(v.nrm, 0.0)).xyz; o.uv = v.uv; o.uva = v.uv; o.col = v.col;
  let k = v.vid % 3u; o.bary = vec3<f32>(select(0.0, 1.0, k == 0u), select(0.0, 1.0, k == 1u), select(0.0, 1.0, k == 2u));
  return o;
}

fn bumped(n: vec3<f32>, dp1: vec3<f32>, dp2: vec3<f32>, du1: vec2<f32>, du2: vec2<f32>, s: vec3<f32>) -> vec3<f32> {
  let r1 = cross(dp2, n); let r2 = cross(n, dp1);
  let hand = select(-1.0, 1.0, dot(dp1, r1) >= 0.0);
  let t = (r1 * du1.x + r2 * du2.x) * hand; let b = (r1 * du1.y + r2 * du2.y) * hand;
  let longest = max(dot(t, t), dot(b, b));
  if (longest < 1e-24) { return n; }
  let k = inverseSqrt(longest);
  return normalize(t * k * s.x + b * k * s.y + n * s.z);
}

fn gloss(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
  let nl = dot(n, l);
  if (nl <= 0.0) { return vec3<f32>(0.0); }
  let h = normalize(l + v); let nh = max(dot(n, h), 0.0); let nv = max(dot(n, v), 0.001); let vh = max(dot(v, h), 0.0);
  let a = rough * rough; let a2 = a * a; let d = nh * nh * (a2 - 1.0) + 1.0;
  let spread = a2 / (3.14159265 * d * d);
  let k = a * 0.5; let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
  let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
  return fres * (min(spread * vis * 3.14159265, 64.0) * nl);
}

@fragment fn fs(i: VOut, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  if (g.counts.w > 0.5) { let fw = fwidth(i.bary); let e = min(min(i.bary.x / fw.x, i.bary.y / fw.y), i.bary.z / fw.z); if (e > 1.2) { discard; } }
  let psx = g.psx.x > 0.5;
  var uv = select(i.uv, i.uva, psx);
  let plain_uv = uv;
  let du1 = dpdx(plain_uv); let du2 = dpdy(plain_uv); let wp1 = dpdx(i.wp); let wp2 = dpdy(i.wp);
  let deep = textureSample(orm_tex, samp, plain_uv).a;
  var facing = normalize(i.n); if (!ff) { facing = -facing; }
  if (mat.maps.y > 0.0) { uv = parallax(plain_uv, facing, normalize(g.eye.xyz - i.wp), wp1, wp2, du1, du2, mat.maps.y, deep); }
  let orm = srgb_enc(textureSample(orm_tex, samp, uv).rgb);
  let t = textureSample(tex, samp, uv);
  let shading = g.psx.w;
  var albedo = mat.color.rgb * i.col;
  var a = 1.0;
  if (shading < 1.5) { albedo = albedo * t.rgb; a = t.a; }
  let mode = mat.emis.w;
  if (mode > 0.5 && mode < 1.5 && a < mat.color.a) { discard; }
  var n = normalize(i.n); if (!ff) { n = -n; }
  let raw = srgb_enc(textureSample(ntex, samp, uv).rgb) * 2.0 - vec3<f32>(1.0);
  let with_map = bumped(n, wp1, wp2, du1, du2, normalize(vec3<f32>(raw.x * mat.flags.y, -raw.y * mat.flags.y, max(raw.z, 0.05))));
  if (mat.flags.y > 0.0 && shading < 1.5) { n = with_map; }
  var lit = vec3<f32>(1.0);
  let unlit = mat.flags.x > 0.5 || (shading > 0.5 && shading < 1.5);
  if (!unlit) {
    if (g.sun_dir.w > 0.5) {
      var ambient = g.amb_col.rgb;
      if (g.sh[0].w > 0.5) { ambient = world_light(n); }
      if (mat.maps.z > 0.5) { ambient = ambient * orm.r; }
      lit = ambient + g.sun_col.rgb * max(dot(n, g.sun_dir.xyz), 0.0);
      let nl = i32(g.counts.x);
      for (var k = 0; k < nl; k = k + 1) {
        let lp = g.lp[k]; let d = lp.xyz - i.wp; let dist = length(d); let l = d / max(dist, 0.001);
        var att = clamp(1.0 - dist / max(lp.w, 0.01), 0.0, 1.0); att = att * att;
        if (g.lc[k].w > 0.5) { att = att * smoothstep(g.ld[k].w, g.ld[k].w + 0.1, dot(-l, g.ld[k].xyz)); }
        lit = lit + g.lc[k].rgb * max(dot(n, l), 0.0) * att;
      }
    } else {
      var base_light = vec3<f32>(0.62);
      if (g.sh[0].w > 0.5) { base_light = world_light(n); }
      if (mat.maps.z > 0.5) { base_light = base_light * orm.r; }
      lit = base_light + vec3<f32>(0.55) * max(dot(n, g.sun_dir.xyz), 0.0);
    }
  }
  var c = albedo * lit + mat.emis.rgb;
  if (!unlit) {
    var raw_rough = mat.flags.z; var raw_metal = mat.flags.w;
    if (mat.maps.x > 0.5) { raw_rough = raw_rough * orm.g; raw_metal = raw_metal * orm.b; }
    let rough = clamp(raw_rough, 0.045, 1.0); let metal = clamp(raw_metal, 0.0, 1.0);
    let bend = (mat.coat.w - 1.0) / (mat.coat.w + 1.0);
    let base_f0 = clamp(vec3<f32>(bend * bend) * (mat.tint.w * 2.0) * mat.tint.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let f0 = mix(base_f0, albedo, metal);
    let v = normalize(g.eye.xyz - i.wp);
    let sunny = g.sun_dir.w > 0.5;
    var spec = gloss(n, v, g.sun_dir.xyz, rough, f0) * select(vec3<f32>(0.55), g.sun_col.rgb, sunny);
    if (sunny) {
      let count = i32(g.counts.x);
      for (var k = 0; k < count; k = k + 1) {
        let lp = g.lp[k]; let d = lp.xyz - i.wp; let dist = length(d); let l = d / max(dist, 0.001);
        var att = clamp(1.0 - dist / max(lp.w, 0.01), 0.0, 1.0); att = att * att;
        if (g.lc[k].w > 0.5) { att = att * smoothstep(g.ld[k].w, g.ld[k].w + 0.1, dot(-l, g.ld[k].xyz)); }
        spec = spec + gloss(n, v, l, rough, f0) * g.lc[k].rgb * att;
      }
    }
    let r = reflect(-v, n);
    var around = mix(vec3<f32>(0.22), vec3<f32>(0.8), clamp(r.y * 0.5 + 0.5, 0.0, 1.0));
    if (sunny) {
      let sky = select(mix(g.sky_hor.rgb, g.sky_gnd.rgb, clamp(-r.y * 2.0, 0.0, 1.0)), mix(g.sky_hor.rgb, g.sky_top.rgb, clamp(r.y, 0.0, 1.0)), r.y > 0.0);
      around = mix(pow(max(sky, vec3<f32>(0.0)), vec3<f32>(2.2)), g.amb_col.rgb * 2.0, rough);
    }
    if (g.sh[0].w > 0.5) { around = world_light(normalize(mix(r, n, rough * rough))); }
    var mirror = f0 * around * mix((1.0 - rough) * (1.0 - rough), 1.0, metal);
    if (mat.coat.x > 0.0) {
      let gloss_rough = clamp(mat.coat.y, 0.045, 1.0);
      var shine = gloss(n, v, g.sun_dir.xyz, gloss_rough, vec3<f32>(0.04)) * select(vec3<f32>(0.55), g.sun_col.rgb, sunny);
      let edge = 0.04 + 0.96 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
      shine = shine + around * edge * (1.0 - gloss_rough);
      spec = spec + shine * mat.coat.x;
    }
    c = albedo * lit * (1.0 - metal) * (1.0 - mat.coat.z * 0.85) + spec + mirror + mat.emis.rgb;
  }
  c = apply_fog(c, i.wp);
  if (g.sun_dir.w > 0.5) { c = tonemap(c); }
  var o = srgb_enc(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
  if (psx) {
    let fc = floor(vec2<f32>(i.p.x % 4.0, i.p.y % 4.0));
    let b = ((fc.x * 2.0 + fc.y * 3.0) % 4.0 / 4.0 - 0.375) / 31.0;
    o = floor((o + b) * 31.0 + 0.5) / 31.0;
  }
  var alpha = 1.0; if (mode > 1.5) { alpha = a; }
  if (mat.coat.z > 0.0) { let edge = pow(1.0 - abs(dot(n, normalize(g.eye.xyz - i.wp))), 3.0); alpha = alpha * clamp(1.0 - mat.coat.z * (0.82 - edge * 0.7), 0.0, 1.0); }
  return vec4<f32>(o, alpha);
}
struct PanoOut { @builtin(position) p: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs_pano(@builtin(vertex_index) vi: u32) -> PanoOut {
  var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: PanoOut; o.p = vec4<f32>(q[vi], 1.0, 1.0); o.ndc = q[vi]; return o;
}
@fragment fn fs_pano(i: PanoOut) -> @location(0) vec4<f32> {
  let a = g.inv_view_proj * vec4<f32>(i.ndc, 0.0, 1.0); let b = g.inv_view_proj * vec4<f32>(i.ndc, 1.0, 1.0); let d = normalize(b.xyz / b.w - a.xyz / a.w);
  let uv = vec2<f32>(atan2(d.x, -d.z) / 6.2831853 + 0.5, acos(clamp(d.y, -1.0, 1.0)) / 3.14159265);
  return vec4<f32>(srgb_enc(clamp(tonemap(sky_fog(textureSampleLevel(tex, samp, uv, 0.0).rgb * g.bg.x, d)), vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
