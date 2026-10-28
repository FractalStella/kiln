// Shared WGSL prelude for the texture lab (generators, patterns).
struct U {
    ids: vec4<u32>,            // seed, kind, width, height
    f: vec4<f32>,              // unused, unused, unused, unused
    p: array<vec4<f32>, 6>,    // up to 24 parameters
    c: array<vec4<f32>, 5>,    // up to 5 colors (0..1)
};
@group(0) @binding(0) var<uniform> u: U;

struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    var o: VOut;
    let x = f32((i << 1u) & 2u); let y = f32(i & 2u);
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    return o;
}

const PI: f32 = 3.14159265359;
const BAYER = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
fn bayer(x: i32, y: i32) -> f32 { return (BAYER[u32((y & 3) * 4 + (x & 3))] + 0.5) / 16.0; }

fn P(i: u32) -> f32 { return u.p[i >> 2u][i & 3u]; }
fn PI_(i: u32) -> i32 { return i32(round(P(i))); }
fn CL(i: u32) -> vec3<f32> { return u.c[i].rgb; }
fn c01(v: f32) -> f32 { return clamp(v, 0.0, 1.0); }
fn fr(x: f32) -> f32 { return x - floor(x); }
fn smooth_(a: f32, b: f32, x: f32) -> f32 {
    var d = b - a; if (d == 0.0) { d = 1.0; }
    let t = clamp((x - a) / d, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}
fn wrapi(a: i32, n: i32) -> i32 { let m = max(n, 1); return ((a % m) + m) % m; }
fn shade(c: vec3<f32>, f: f32) -> vec3<f32> { return c * f; }

fn hash4(x: i32, y: i32, k: i32, seed: u32) -> f32 {
    var h: u32 = u32(x) * 374761393u + u32(y) * 668265263u + u32(k) * 2147483647u + seed * 1274126177u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h) * (1.0 / 4294967296.0);
}
// tileable value noise: lattice coordinates wrap with period (px,py)
fn vnoise4(x: f32, y: f32, px: i32, py: i32, k: i32, seed: u32) -> f32 {
    let xi = floor(x); let yi = floor(y); let fx = x - xi; let fy = y - yi;
    let ux = fx * fx * (3.0 - 2.0 * fx); let uy = fy * fy * (3.0 - 2.0 * fy);
    let ix = i32(xi); let iy = i32(yi);
    let a = hash4(wrapi(ix, px), wrapi(iy, py), k, seed);
    let b = hash4(wrapi(ix + 1, px), wrapi(iy, py), k, seed);
    let c = hash4(wrapi(ix, px), wrapi(iy + 1, py), k, seed);
    let d = hash4(wrapi(ix + 1, px), wrapi(iy + 1, py), k, seed);
    return mix(mix(a, b, ux), mix(c, d, ux), uy);
}
