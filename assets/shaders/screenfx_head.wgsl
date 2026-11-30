
const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318531;
struct U { res: vec2<f32>, time: f32, amount: f32, light: vec2<f32>, lp: vec2<f32>, bm: vec4<f32>, col: array<vec4<f32>, 2>, p: array<vec4<f32>, 6> };
@group(0) @binding(0) var<uniform> u: U;
var<private> g_time: f32;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var src_t: texture_2d<f32>;
@group(0) @binding(3) var base_t: texture_2d<f32>;
fn pm(c: vec4<f32>, straight: bool) -> vec4<f32> { if (straight) { return vec4<f32>(c.rgb * c.a, c.a); } return c; }
fn tex(uv: vec2<f32>) -> vec4<f32> { return pm(textureSampleLevel(src_t, samp, uv, 0.0), u.bm.z > 0.5); }
fn tex_base(uv: vec2<f32>) -> vec4<f32> { return pm(textureSampleLevel(base_t, samp, uv, 0.0), u.bm.z > 0.5); }
fn angle2(y: f32, x: f32) -> f32 { return atan2(y, x); }
fn fmodf(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }
fn outc(c: vec4<f32>) -> vec4<f32> { if (u.bm.w > 0.5) { var o = c; if (c.a > 0.0001) { o = vec4<f32>(c.rgb / c.a, c.a); } return o; } return c; }
