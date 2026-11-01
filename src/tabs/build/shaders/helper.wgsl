// Coloured lines / triangles (bones, cameras, light icons, previews) and the analytic ground grid.
struct HIn { @location(0) pos: vec3<f32>, @location(1) col: vec4<f32> };
struct HOut { @builtin(position) p: vec4<f32>, @location(0) col: vec4<f32> };
@vertex fn vs_h(v: HIn) -> HOut { var o: HOut; o.p = g.view_proj * vec4<f32>(v.pos, 1.0); o.col = v.col; return o; }
@fragment fn fs_h(i: HOut) -> @location(0) vec4<f32> { return i.col; }

struct GOut { @builtin(position) p: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs_g(@builtin(vertex_index) vi: u32) -> GOut {
  var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: GOut; o.p = vec4<f32>(q[vi], 0.0, 1.0); o.ndc = q[vi]; return o;
}
struct GFrag { @location(0) c: vec4<f32>, @builtin(frag_depth) d: f32 };
@fragment fn fs_g(i: GOut) -> GFrag {
  let a = g.inv_view_proj * vec4<f32>(i.ndc, 0.0, 1.0); let b = g.inv_view_proj * vec4<f32>(i.ndc, 1.0, 1.0);
  let o = a.xyz / a.w; let d = normalize(b.xyz / b.w - o);
  let axis = i32(g.screen.w);
  var oa = o.y - g.counts.z; var da = d.y;
  if (axis == 0) { oa = o.x; da = d.x; } else if (axis == 2) { oa = o.z; da = d.z; }
  if (abs(da) < 1e-6) { discard; }
  let t = -oa / da;
  if (t < 0.0) { discard; }
  let p = o + d * t;
  var uv = p.xz; if (axis == 0) { uv = p.yz; } else if (axis == 2) { uv = p.xy; }
  let gs = g.screen.z;
  let c = uv / gs; let w = max(fwidth(c), vec2<f32>(1e-5));
  let ln = abs(fract(c - 0.5) - 0.5) / w;
  var line = 1.0 - min(min(ln.x, ln.y), 1.0);
  let fade_cells = clamp(1.0 - max(w.x, w.y) * 2.0, 0.0, 1.0);
  let dist = length(p - g.eye.xyz);
  var fade = fade_cells; if (g.eye.w < 0.5) { fade = fade * clamp(1.0 - dist / 120.0, 0.0, 1.0); }
  // major lines every 10 cells + world axes
  let cm = uv / (gs * 10.0); let wm = max(fwidth(cm), vec2<f32>(1e-5)); let lm = abs(fract(cm - 0.5) - 0.5) / wm; let major = 1.0 - min(min(lm.x, lm.y), 1.0);
  var col = vec3<f32>(0.30, 0.25, 0.19); var al = line * 0.45;
  col = mix(col, vec3<f32>(0.42, 0.34, 0.24), major); al = max(al, major * 0.7);
  let ax = 1.0 - min(abs(uv.x) / (w.x * gs * 1.2), 1.0); let az = 1.0 - min(abs(uv.y) / (w.y * gs * 1.2), 1.0);
  if (ax > 0.0) { col = mix(col, vec3<f32>(0.35, 0.55, 0.95), ax); al = max(al, ax * 0.95); }
  if (az > 0.0) { col = mix(col, vec3<f32>(0.95, 0.35, 0.30), az); al = max(al, az * 0.95); }
  var out: GFrag; out.c = vec4<f32>(col, al * fade);
  let cp = g.view_proj * vec4<f32>(p, 1.0); out.d = clamp(cp.z / cp.w, 0.0, 1.0);
  return out;
}

// Procedural sky (Godot ProceduralSkyMaterial-like gradient), drawn at the far plane before the scene. Colours are display (sRGB) values.
@vertex fn vs_sky(@builtin(vertex_index) vi: u32) -> GOut {
  var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: GOut; o.p = vec4<f32>(q[vi], 1.0, 1.0); o.ndc = q[vi]; return o;
}
@fragment fn fs_sky(i: GOut) -> @location(0) vec4<f32> {
  let a = g.inv_view_proj * vec4<f32>(i.ndc, 0.0, 1.0); let b = g.inv_view_proj * vec4<f32>(i.ndc, 1.0, 1.0);
  let d = normalize(b.xyz / b.w - a.xyz / a.w);
  // without game lighting the sky pass only runs to draw fog walls, over the plain editor background
  var c = vec3<f32>(0.043, 0.039, 0.031); if (g.sun_dir.w > 0.5) { if (g.bg.w > 0.5) { c = g.bg.rgb; } else { c = sky_gradient(d) * g.bg.x; } }
  // the fog colors are linear and the scene is tonemapped: the sky goes the same way, or fog never meets the horizon
  var o = sky_fog(srgb_dec(c), d); if (g.sun_dir.w > 0.5) { o = tonemap(o); }
  return vec4<f32>(srgb_enc(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
