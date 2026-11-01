struct Mat { color: vec4<f32>, emis: vec4<f32>, flags: vec4<f32> };
@group(1) @binding(0) var<uniform> mat: Mat;
@group(1) @binding(1) var tex: texture_2d<f32>;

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
    // PSX look: snap vertices to the (low-res) pixel grid
    let r = g.psx.yz;
    clip = vec4<f32>(floor(clip.xy / clip.w * r + 0.5) / r * clip.w, clip.z, clip.w);
  }
  var o: VOut;
  o.p = clip; o.wp = wp.xyz; o.n = (m.nrm * vec4<f32>(v.nrm, 0.0)).xyz; o.uv = v.uv; o.uva = v.uv; o.col = v.col;
  let k = v.vid % 3u; o.bary = vec3<f32>(select(0.0, 1.0, k == 0u), select(0.0, 1.0, k == 1u), select(0.0, 1.0, k == 2u));
  return o;
}

// WORLD tab: tonemap (Godot modes) + an approximate glow (highlight lift, no blur) applied in game-lighting mode only.
fn adjust(c: vec3<f32>) -> vec3<f32> {
  var o = c * g.post2.y; o = mix(vec3<f32>(0.5), o, g.post2.z); let l = dot(o, vec3<f32>(0.2126, 0.7152, 0.0722)); return mix(vec3<f32>(l), o, g.post2.w);
}
fn tonemap(c0: vec3<f32>) -> vec3<f32> { return adjust(tonemap_inner(c0 * g.post2.x)); }
fn tonemap_inner(c0: vec3<f32>) -> vec3<f32> {
  var c = c0;
  if (g.post.y > 0.0) { c = c + g.post.y * 0.6 * max(c - vec3<f32>(0.75), vec3<f32>(0.0)); }
  let m = g.post.x;
  if (m > 2.5) { // ACES (Narkowicz fit)
    c = clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
  } else if (m > 1.5) { // filmic (Hable)
    let f = (c * (c * 0.15 + 0.05) + 0.004) / (c * (c * 0.15 + 0.5) + 0.06) - 0.0667;
    let w = vec3<f32>(11.2); let ws = (w * (w * 0.15 + 0.05) + 0.004) / (w * (w * 0.15 + 0.5) + 0.06) - 0.0667;
    c = f / ws * 1.6;
  } else if (m > 0.5) { c = c / (c + vec3<f32>(1.0)) * 1.4; } // reinhard
  return c;
}
@fragment fn fs(i: VOut, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  if (g.counts.w > 0.5) { let fw = fwidth(i.bary); let e = min(min(i.bary.x / fw.x, i.bary.y / fw.y), i.bary.z / fw.z); if (e > 1.2) { discard; } }
  let psx = g.psx.x > 0.5;
  let uv = select(i.uv, i.uva, psx);
  let t = textureSample(tex, samp, uv);
  let shading = g.psx.w;
  var albedo = mat.color.rgb * i.col;
  var a = 1.0;
  if (shading < 1.5) { albedo = albedo * t.rgb; a = t.a; }
  let mode = mat.emis.w;
  if (mode > 0.5 && mode < 1.5 && a < mat.color.a) { discard; }
  var n = normalize(i.n); if (!ff) { n = -n; }
  var lit = vec3<f32>(1.0);
  let unlit = mat.flags.x > 0.5 || (shading > 0.5 && shading < 1.5);
  if (!unlit) {
    if (g.sun_dir.w > 0.5) {
      lit = g.amb_col.rgb + g.sun_col.rgb * max(dot(n, g.sun_dir.xyz), 0.0);
      let nl = i32(g.counts.x);
      for (var k = 0; k < nl; k = k + 1) {
        let lp = g.lp[k]; let d = lp.xyz - i.wp; let dist = length(d); let l = d / max(dist, 0.001);
        var att = clamp(1.0 - dist / max(lp.w, 0.01), 0.0, 1.0); att = att * att;
        if (g.lc[k].w > 0.5) { att = att * smoothstep(g.ld[k].w, g.ld[k].w + 0.1, dot(-l, g.ld[k].xyz)); }
        lit = lit + g.lc[k].rgb * max(dot(n, l), 0.0) * att;
      }
    } else {
      lit = vec3<f32>(0.62) + vec3<f32>(0.55) * max(dot(n, g.sun_dir.xyz), 0.0);
    }
  }
  var c = albedo * lit + mat.emis.rgb;
  c = apply_fog(c, i.wp);
  if (g.sun_dir.w > 0.5) { c = tonemap(c); }
  var o = srgb_enc(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
  if (psx) {
    let fc = floor(vec2<f32>(i.p.x % 4.0, i.p.y % 4.0));
    let b = ((fc.x * 2.0 + fc.y * 3.0) % 4.0 / 4.0 - 0.375) / 31.0;
    o = floor((o + b) * 31.0 + 0.5) / 31.0;
  }
  var alpha = 1.0; if (mode > 1.5) { alpha = a; }
  return vec4<f32>(o, alpha);
}
// Panorama sky: the material slot holds the panorama texture.
struct PanoOut { @builtin(position) p: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs_pano(@builtin(vertex_index) vi: u32) -> PanoOut {
  var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: PanoOut; o.p = vec4<f32>(q[vi], 1.0, 1.0); o.ndc = q[vi]; return o;
}
@fragment fn fs_pano(i: PanoOut) -> @location(0) vec4<f32> {
  let a = g.inv_view_proj * vec4<f32>(i.ndc, 0.0, 1.0); let b = g.inv_view_proj * vec4<f32>(i.ndc, 1.0, 1.0); let d = normalize(b.xyz / b.w - a.xyz / a.w);
  let uv = vec2<f32>(atan2(d.x, -d.z) / 6.2831853 + 0.5, acos(clamp(d.y, -1.0, 1.0)) / 3.14159265);
  return vec4<f32>(sky_fog(textureSampleLevel(tex, samp, uv, 0.0).rgb * g.bg.x, d), 1.0);
}
