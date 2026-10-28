struct Globals {
  view_proj: mat4x4<f32>,
  inv_view_proj: mat4x4<f32>,
  eye: vec4<f32>,      // xyz, w = 1 for orthographic
  psx: vec4<f32>,      // on, half-res x, half-res y, shading (0 tex+lit, 1 unlit, 2 flat)
  screen: vec4<f32>,   // width, height (px), grid size, grid plane axis (0 x, 1 y, 2 z)
  sun_dir: vec4<f32>,  // xyz = direction towards the light, w = 1 in game-lighting mode
  sun_col: vec4<f32>,
  amb_col: vec4<f32>,
  fog_col: vec4<f32>,  // rgb, on
  fog_p: vec4<f32>,    // near, far, density, mode (0 linear, 1 exp)
  counts: vec4<f32>,   // n_lights, grid on, work plane offset, 0
  lp: array<vec4<f32>, 16>,  // xyz position, w range
  lc: array<vec4<f32>, 16>,  // rgb * energy, w kind (0 omni, 1 spot)
  ld: array<vec4<f32>, 16>,  // xyz spot direction, w cos(angle)
  post: vec4<f32>,     // tonemap mode, glow intensity, 0, 0
  sky_top: vec4<f32>, sky_hor: vec4<f32>, sky_gnd: vec4<f32>,
  view: mat4x4<f32>, proj: mat4x4<f32>,
};
struct Inst { model: mat4x4<f32>, nrm: mat4x4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> insts: array<Inst>;
@group(0) @binding(2) var samp: sampler;

fn srgb_enc(c: vec3<f32>) -> vec3<f32> {
  let lo = c * 12.92; let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
  return select(hi, lo, c <= vec3<f32>(0.0031308));
}
