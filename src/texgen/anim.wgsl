// Animated / tiled texture preview + flipbook baker. eval_graph is compiled from the node graph and spliced in at the marker line below.
struct AU {
    rect: vec4<f32>,   // x, y, w, h of the drawn area in target pixels
    src: vec4<f32>,    // src w, src h, repeats, time
    cfg: vec4<f32>,    // layout (0 grid, 1 half-drop, 2 brick), rotation (deg), raw (1 = straight RGBA, no backdrop), use graph
    fb: vec4<f32>,     // flipbook cols, rows, 0, 0
    glow: vec4<f32>,   // glow colour
    p: array<vec4<f32>, 64>,
};
@group(0) @binding(0) var<uniform> A: AU;
@group(0) @binding(1) var src_tex: texture_2d<f32>;

struct Outs { offx: f32, offy: f32, scale: f32, rotate: f32, bright: f32, glow: f32, alpha: f32, frame: f32 };
fn k_hash(v: f32) -> f32 { return fract(sin(v * 127.1) * 43758.5453); }
fn k_noise(x: f32) -> f32 { let i = floor(x); var f = fract(x); f = f * f * (3.0 - 2.0 * f); return mix(k_hash(i), k_hash(i + 1.0), f); }
//EVAL//

struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    var o: VOut; let x = f32((i << 1u) & 2u); let y = f32(i & 2u);
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0); return o;
}

fn load_px(uv: vec2<f32>) -> vec4<f32> {
    let sw = A.src.x; let sh = A.src.y; let f = uv - floor(uv);
    let ix = min(i32(f.x * sw), i32(sw) - 1); let iy = min(i32(f.y * sh), i32(sh) - 1);
    return textureLoad(src_tex, vec2<i32>(ix, iy), 0);
}
fn imod2(i: f32) -> f32 { return i - 2.0 * floor(i / 2.0); }
fn sample_at(rel: vec2<f32>, o: Outs) -> vec4<f32> {
    let reps = A.src.z;
    var q = rel * reps;
    if (A.cfg.y != 0.0) {
        let a = radians(A.cfg.y); let c = cos(a); let s = sin(a); let d = q - vec2<f32>(reps * 0.5);
        q = vec2<f32>(c * d.x - s * d.y, s * d.x + c * d.y) + vec2<f32>(reps * 0.5);
    }
    let lay = i32(A.cfg.x);
    if (lay == 1) { q.y = q.y - 0.5 * imod2(floor(q.x)); }
    if (lay == 2) { q.x = q.x - 0.5 * imod2(floor(q.y)); }
    var uv = q;
    if (A.fb.x * A.fb.y > 1.0) {
        let n = A.fb.x * A.fb.y; let f = floor(o.frame); let fi = f - n * floor(f / n);
        let cell = vec2<f32>(fi - A.fb.x * floor(fi / A.fb.x), floor(fi / A.fb.x));
        let fq = q - floor(q);
        uv = (fq + cell) / vec2<f32>(A.fb.x, A.fb.y);
    } else {
        let ang = o.rotate * 6.28318530718; let sc = max(o.scale, 0.0001); let p = (q - vec2<f32>(0.5)) / sc;
        uv = vec2<f32>(cos(ang) * p.x - sin(ang) * p.y, sin(ang) * p.x + cos(ang) * p.y) + vec2<f32>(0.5) + vec2<f32>(o.offx, o.offy);
    }
    let t = load_px(uv);
    return vec4<f32>(t.rgb * o.bright + A.glow.rgb * o.glow, t.a * clamp(o.alpha, 0.0, 1.0));
}

@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    var o = Outs(0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0);
    if (A.cfg.w > 0.5) { o = eval_graph(A.src.w); }
    var cells = 1.0; if (A.fb.x * A.fb.y > 1.0) { cells = A.fb.x; }
    let tpp = A.src.x * A.src.z / cells / max(A.rect.z, 1.0);
    let n = clamp(i32(ceil(tpp)), 1, 8);
    var acc = vec4<f32>(0.0);
    for (var jy = 0; jy < n; jy++) { for (var jx = 0; jx < n; jx++) {
        let jit = (vec2<f32>(f32(jx), f32(jy)) + 0.5) / f32(n) - 0.5;
        let rel = (pos.xy + jit - A.rect.xy) / A.rect.zw;
        let s = sample_at(rel, o);
        acc += vec4<f32>(s.rgb * s.a, s.a);
    } }
    acc = acc / f32(n * n);
    if (A.cfg.z > 0.5) {
        if (acc.a <= 0.0) { return vec4<f32>(0.0); }
        return vec4<f32>(clamp(acc.rgb / acc.a, vec3<f32>(0.0), vec3<f32>(1.0)), acc.a);
    }
    let cx = (i32(floor(pos.x / 16.0)) + i32(floor(pos.y / 16.0))) & 1;
    var bg = vec3<f32>(43.0, 37.0, 29.0) / 255.0; if (cx == 1) { bg = vec3<f32>(58.0, 50.0, 39.0) / 255.0; }
    return vec4<f32>(clamp(acc.rgb + bg * (1.0 - acc.a), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
