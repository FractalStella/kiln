// Image filters (source texture -> target). All operate with wrapping coordinates so tiles stay tiles.
struct F {
    ids: vec4<u32>,            // kind, src w, src h, seed
    dst: vec4<u32>,            // dst w, dst h, palette count, 0
    p: array<vec4<f32>, 3>,    // 12 parameters
    c: array<vec4<f32>, 3>,    // 3 colors
    pal: array<vec4<f32>, 32>, // palette
};
@group(0) @binding(0) var<uniform> u: F;
@group(0) @binding(1) var src: texture_2d<f32>;

struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    var o: VOut; let x = f32((i << 1u) & 2u); let y = f32(i & 2u);
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0); return o;
}
const BAYER = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
fn bayer(x: i32, y: i32) -> f32 { return (BAYER[u32((y & 3) * 4 + (x & 3))] + 0.5) / 16.0; }
fn P(i: u32) -> f32 { return u.p[i >> 2u][i & 3u]; }
fn wrapi(a: i32, n: i32) -> i32 { let m = max(n, 1); return ((a % m) + m) % m; }
fn SW() -> i32 { return i32(u.ids.y); }
fn SH() -> i32 { return i32(u.ids.z); }
fn ld(x: i32, y: i32) -> vec4<f32> { return textureLoad(src, vec2<i32>(wrapi(x, SW()), wrapi(y, SH())), 0); }
fn sm(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    var h: u32 = u32(x) * 374761393u + u32(y) * 668265263u + seed * 1274126177u;
    h = (h ^ (h >> 13u)) * 1274126177u; h = h ^ (h >> 16u);
    return f32(h) * (1.0 / 4294967296.0);
}
fn lum(c: vec3<f32>) -> f32 { return c.r * 0.299 + c.g * 0.587 + c.b * 0.114; }

fn hsb(c: vec3<f32>, hue: f32, sat: f32, bri: f32, con: f32) -> vec3<f32> {
    let f = (100.0 + con) / 100.0; let cf = f * f;
    let mx = max(c.r, max(c.g, c.b)); let mn = min(c.r, min(c.g, c.b)); let l = (mx + mn) / 2.0; let dl = mx - mn;
    var hh = 0.0; var s = 0.0;
    if (dl > 0.0) {
        if (l > 0.5) { s = dl / (2.0 - mx - mn); } else { s = dl / (mx + mn); }
        if (mx == c.r) { hh = (c.g - c.b) / dl; if (c.g < c.b) { hh += 6.0; } }
        else if (mx == c.g) { hh = (c.b - c.r) / dl + 2.0; } else { hh = (c.r - c.g) / dl + 4.0; }
        hh *= 60.0;
    }
    hh = hh + hue + 720.0; hh = hh - 360.0 * floor(hh / 360.0);
    s = clamp(s * (100.0 + sat) / 100.0, 0.0, 1.0);
    var q = l + s - l * s; if (l < 0.5) { q = l * (1.0 + s); }
    let p = 2.0 * l - q;
    var o = vec3<f32>(l);
    if (s != 0.0) {
        for (var k = 0; k < 3; k++) {
            var t = hh + 120.0 - 120.0 * f32(k); t = t - 360.0 * floor(t / 360.0);
            var v = p;
            if (t < 60.0) { v = p + (q - p) * t / 60.0; } else if (t < 180.0) { v = q; } else if (t < 240.0) { v = p + (q - p) * (240.0 - t) / 60.0; }
            o[k] = v;
        }
    }
    return clamp(((o + bri / 100.0) - 0.5) * cf + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = i32(floor(pos.x)); let y = i32(floor(pos.y)); let w = SW(); let h = SH();
    let k = u.ids.x; let s = ld(x, y);
    var o = s;
    switch k {
        case 0u: { // offset-blend seamless
            let sh = ld(x - (w >> 1u), y - (h >> 1u));
            let tx = 1.0 - abs(2.0 * (f32(x) + 0.5) / f32(w) - 1.0); let ty = 1.0 - abs(2.0 * (f32(y) + 0.5) / f32(h) - 1.0);
            let a = sm(0.0, max(0.02, P(0)), min(tx, ty));
            o = s * a + sh * (1.0 - a);
        }
        case 1u: { // mirror 2x
            var sx = x; if (x >= w) { sx = 2 * w - 1 - x; } var sy = y; if (y >= h) { sy = 2 * h - 1 - y; }
            o = ld(sx, sy);
        }
        case 2u: { // colorize via luminance ramp
            var l = lum(s.rgb);
            if (P(1) > 0.0) { l += (bayer(x, y) - 0.5) * P(1) * 0.5; }
            l = clamp(l, 0.0, 1.0);
            let lv = round(P(0)); if (lv > 1.0) { l = round(l * (lv - 1.0)) / (lv - 1.0); }
            let f = l * 2.0; let kk = min(1, i32(floor(f)));
            var c0 = u.c[0].rgb; var c1 = u.c[1].rgb; if (kk == 1) { c0 = u.c[1].rgb; c1 = u.c[2].rgb; }
            o = vec4<f32>(mix(c0, c1, f - f32(kk)), s.a);
        }
        case 3u: { // pixelate with levels + dither
            let b = max(1, i32(round(P(0)))); let bx = (x / b) * b; let by = (y / b) * b;
            var acc = vec4<f32>(0.0); var n = 0.0;
            for (var j = 0; j < b; j++) { for (var i = 0; i < b; i++) {
                if (bx + i < w && by + j < h) { acc += textureLoad(src, vec2<i32>(bx + i, by + j), 0); n += 1.0; }
            } }
            var c = acc / max(n, 1.0);
            let lv = round(P(1));
            if (lv > 1.0) { let st = 1.0 / (lv - 1.0); c = vec4<f32>(clamp(round((c.rgb + (bayer(x, y) - 0.5) * P(2) * st) / st) * st, vec3<f32>(0.0), vec3<f32>(1.0)), c.a); }
            o = c;
        }
        case 4u, 5u: { // separable gaussian blur (wrapping)
            let r = max(1, i32(round(P(0)))); let sg = max(0.5, f32(r) * 0.5);
            var acc = vec4<f32>(0.0); var wsum = 0.0;
            for (var d = -r; d <= r; d++) {
                let wgt = exp(-f32(d * d) / (2.0 * sg * sg));
                if (k == 4u) { acc += ld(x + d, y) * wgt; } else { acc += ld(x, y + d) * wgt; }
                wsum += wgt;
            }
            o = acc / wsum;
        }
        case 6u: { // sharpen
            let nb = ld(x - 1, y) + ld(x + 1, y) + ld(x, y - 1) + ld(x, y + 1);
            let sharp = s * 5.0 - nb;
            o = vec4<f32>(clamp(mix(s.rgb, sharp.rgb, P(0)), vec3<f32>(0.0), vec3<f32>(1.0)), s.a);
        }
        case 7u: { o = vec4<f32>(hsb(s.rgb, P(0), P(1), P(2), P(3)), s.a); }
        case 8u: { o = vec4<f32>(1.0 - s.rgb, s.a); }
        case 9u: { let lv = max(2.0, round(P(0))); o = vec4<f32>(round(s.rgb * (lv - 1.0)) / (lv - 1.0), s.a); }
        case 10u: {
            let lv = max(2.0, round(P(0))); let st = 1.0 / (lv - 1.0); let t = bayer(x, y) - 0.5;
            o = vec4<f32>(clamp(round((s.rgb + t * st) / st) * st, vec3<f32>(0.0), vec3<f32>(1.0)), s.a);
        }
        case 11u: { let v = floor(s.rgb * 255.0 + 0.5); let q = floor(v / 8.0); o = vec4<f32>(((q * 8.0) + floor(q / 4.0)) / 255.0, s.a); }
        case 12u: { // nearest palette entry
            var best = 1e9; var bc = s.rgb;
            for (var i = 0u; i < u.dst.z; i++) { let d = u.pal[i].rgb - s.rgb; let dd = dot(d, d); if (dd < best) { best = dd; bc = u.pal[i].rgb; } }
            if (s.a > 0.0) { o = vec4<f32>(bc, s.a); }
        }
        case 13u: { let n = (hash(x, y, u.ids.w) - 0.5) * P(0) * 0.01; o = vec4<f32>(clamp(s.rgb + n, vec3<f32>(0.0), vec3<f32>(1.0)), s.a); }
        case 14u: {
            let span = max(P(1) - P(0), 0.001);
            o = vec4<f32>(pow(clamp((s.rgb - P(0)) / span, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / max(P(2), 0.01))), s.a);
        }
        case 15u: {
            let m = i32(round(P(0)));
            if (m == 0) { o = ld(w - 1 - x, y); }
            else if (m == 1) { o = ld(x, h - 1 - y); }
            else if (m == 2) { o = ld(y, h - 1 - x); }
            else { o = ld(x - i32(round(P(1) * f32(w))), y - i32(round(P(2) * f32(h)))); }
        }
        default: {}
    }
    return o;
}
