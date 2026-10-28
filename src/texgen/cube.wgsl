// Rotating cube preview: one fullscreen triangle, an analytic ray / box hit per pixel (4 jittered rays for edge AA) and a repeat-sampled tile on every face.
struct CU {
    ro: vec4<f32>,      // camera origin in cube space
    fw: vec4<f32>,      // forward
    rt: vec4<f32>,      // right  * tan(fov/2) * aspect
    up: vec4<f32>,      // up     * tan(fov/2)
    p: vec4<f32>,       // reps, nearest (1) / linear (0), half size, 0
    size: vec4<f32>,    // target w, h
};
@group(0) @binding(0) var<uniform> U: CU;
@group(0) @binding(1) var tile: texture_2d<f32>;
@group(0) @binding(2) var s_near: sampler;
@group(0) @binding(3) var s_lin: sampler;

struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    var o: VOut; let x = f32((i << 1u) & 2u); let y = f32(i & 2u);
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0); return o;
}

fn shade_ray(ndc: vec2<f32>, bg: vec3<f32>) -> vec3<f32> {
    let ro = U.ro.xyz; let rd = normalize(U.fw.xyz + U.rt.xyz * ndc.x + U.up.xyz * ndc.y);
    let h = U.p.z;
    let inv = 1.0 / rd;
    let t0 = (vec3<f32>(-h) - ro) * inv; let t1 = (vec3<f32>(h) - ro) * inv;
    let tn = min(t0, t1); let tf = max(t0, t1);
    let tmin = max(max(tn.x, tn.y), tn.z); let tmax = min(min(tf.x, tf.y), tf.z);
    if (tmax < max(tmin, 0.0)) { return bg; }
    let p = ro + rd * tmin;
    var uv = vec2<f32>(0.0); var shade = 1.0;
    // face = axis of the latest entry plane
    if (tn.x >= tn.y && tn.x >= tn.z) { let s = sign(p.x); uv = vec2<f32>(-s * p.z, -p.y); shade = 0.86; }
    else if (tn.y >= tn.z) { let s = sign(p.y); uv = vec2<f32>(p.x, s * p.z); shade = select(0.62, 1.0, s > 0.0); }
    else { let s = sign(p.z); uv = vec2<f32>(s * p.x, -p.y); shade = 0.76; }
    let q = (uv / h * 0.5 + vec2<f32>(0.5)) * U.p.x;
    var c = textureSampleLevel(tile, s_near, q, 0.0);
    if (U.p.y < 0.5) { c = textureSampleLevel(tile, s_lin, q, 0.0); }
    return mix(bg, c.rgb * shade, c.a);
}

@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let bg = vec3<f32>(20.0, 17.0, 14.0) / 255.0;
    var acc = vec3<f32>(0.0);
    for (var j = 0; j < 2; j++) { for (var i = 0; i < 2; i++) {
        let px = pos.xy + (vec2<f32>(f32(i), f32(j)) + 0.5) * 0.5 - vec2<f32>(0.5);
        let ndc = vec2<f32>((px.x / U.size.x) * 2.0 - 1.0, 1.0 - (px.y / U.size.y) * 2.0);
        acc += shade_ray(ndc, bg);
    } }
    return vec4<f32>(acc * 0.25, 1.0);
}
