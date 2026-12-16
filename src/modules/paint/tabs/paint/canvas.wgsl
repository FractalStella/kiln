struct U {
    canvas_origin: vec2<f32>, zoom: f32, ppp: f32,
    tex_size: vec2<f32>, flags: u32, mode: u32,
    adj: vec4<f32>,
    sel: vec4<f32>,
    m: vec4<f32>,
    p0: vec4<f32>,
    p1: vec4<f32>,
    glow_col: vec4<f32>,
    area: vec4<f32>,
    reps: vec4<f32>,
    turn: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}
fn s2l(c: vec3<f32>) -> vec3<f32> { return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045)); }
fn load_wrapped(p: vec2<i32>) -> vec4<f32> {
    let sz = vec2<i32>(u.tex_size); let q = ((p % sz) + sz) % sz;
    let c = textureLoad(tex, q, 0);
    // The GPU layer stack's picture is premultiplied (flag 32); the rest of the shader mixes straight colour.
    if ((u.flags & 32u) != 0u && c.a > 0.0) { return vec4<f32>(c.rgb / c.a, c.a); }
    return c;
}
fn checker(fp: vec2<f32>, a: vec3<f32>, b: vec3<f32>, origin: vec2<f32>) -> vec3<f32> {
    let cs = floor((fp - origin) / (8.0 * u.ppp)); let k = (i32(cs.x) + i32(cs.y)) & 1;
    return select(b, a, k == 0);
}

@fragment fn fs(@builtin(position) fp: vec4<f32>) -> @location(0) vec4<f32> {
    var col = vec3<f32>(0.0);
    if (u.mode == 0u) {
        let size = u.tex_size;
        let half = size * u.zoom * 0.5;
        let v = fp.xy - u.canvas_origin - half;
        var t = (vec2<f32>(v.x * u.turn.x + v.y * u.turn.y, v.y * u.turn.x - v.x * u.turn.y) + half) / u.zoom;
        if ((u.flags & 16u) != 0u) { t.x = size.x - t.x; }
        let center = t.x >= 0.0 && t.y >= 0.0 && t.x < size.x && t.y < size.y;
        let tiled = (u.flags & 1u) != 0u;
        var ext = center;
        if (tiled) { ext = t.x >= -size.x && t.y >= -size.y && t.x < 2.0 * size.x && t.y < 2.0 * size.y; }
        let hs = size * 0.5;
        let dpx = max(abs(t.x - hs.x) - hs.x, abs(t.y - hs.y) - hs.y) * u.zoom;
        if (!ext) {
            if (dpx >= 0.0 && dpx < u.ppp && !tiled) { col = vec3<f32>(1.0, 0.416, 0.102); }
            else { discard; }
        } else {
            let bg = checker(fp.xy, vec3<f32>(0.22, 0.188, 0.153), vec3<f32>(0.169, 0.145, 0.114), u.canvas_origin);
            let ip = vec2<i32>(floor(t));
            let px = load_wrapped(ip);
            let k = select(0.6, 1.0, center);
            col = mix(bg, mix(bg, px.rgb, px.a), k);
            if ((u.flags & 2u) != 0u && u.zoom / u.ppp >= 2.0) {
                let f = fract(t); let d = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y)) * u.zoom;
                // Darkens a light picture and lightens a dark one, so the lines show on white as well as on black.
                let ink = select(vec3<f32>(1.0), vec3<f32>(0.0), dot(col, vec3<f32>(0.299, 0.587, 0.114)) > 0.5);
                if (d < 0.5 * u.ppp) { col = mix(col, ink, 0.25); }
            }
            if (tiled && abs(dpx) <= 0.5 * u.ppp) { col = vec3<f32>(1.0, 0.416, 0.102); }
        }
    } else {
        let q = (fp.xy - u.area.xy) / u.area.zw * u.reps.x;
        let bg = checker(fp.xy, vec3<f32>(0.227, 0.196, 0.153), vec3<f32>(0.169, 0.145, 0.114), u.area.xy);
        let cols = u.p1.z; let rows = u.p1.w; let size = u.tex_size;
        var px: vec4<f32>;
        if (cols * rows > 1.0) {
            let n = i32(cols * rows); let f = ((i32(floor(u.p1.y)) % n) + n) % n;
            let cx = f32(f % i32(cols)); let cy = f32(f / i32(cols));
            let tuv = fract(q);
            px = load_wrapped(vec2<i32>(floor((vec2<f32>(cx, cy) + tuv) * size / vec2<f32>(cols, rows))));
        } else {
            let uv = vec2<f32>(u.m.x * (q.x - 0.5) + u.m.y * (q.y - 0.5), u.m.z * (q.x - 0.5) + u.m.w * (q.y - 0.5)) + vec2<f32>(0.5) + u.p0.xy;
            px = load_wrapped(vec2<i32>(floor(uv * size)));
        }
        col = mix(bg, px.rgb * max(u.p0.z, 0.0), clamp(px.a * u.p0.w, 0.0, 1.0));
        if (u.p1.x > 0.01) { col = min(col + u.glow_col.rgb * min(1.0, u.p1.x) * 0.45, vec3<f32>(1.0)); }
    }
    if ((u.flags & 4u) != 0u) { col = s2l(col); }
    return vec4<f32>(col, 1.0);
}
