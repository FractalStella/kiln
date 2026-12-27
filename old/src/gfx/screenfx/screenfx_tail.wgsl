
struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
  var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: VOut; o.pos = vec4<f32>(p[i], 0.0, 1.0); return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> {
  let uv = v.pos.xy / u.res; let c = tex(uv);
  g_time = u.time; var r = effect(uv, c);
  XFADE
  return outc(combine(c, r));
}
@fragment fn fs_comp(v: VOut) -> @location(0) vec4<f32> {
  let uv = v.pos.xy / u.res; let b = tex_base(uv); let r = tex(uv);
  return outc(combine(b, r));
}
