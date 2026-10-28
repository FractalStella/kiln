// Procedural texture generators. `uv` is the pixel centre in tile space (0..1). Every generator wraps its lattices, so output tiles.
// Lengths written "in px" in the original (mortar, bars, highlights) are expressed on a 64-unit reference grid (Q = uv*64).

fn hs(x: i32, y: i32, k: i32) -> f32 { return hash4(x, y, k, u.ids.x); }
fn vn(x: f32, y: f32, px: i32, py: i32, k: i32) -> f32 { return vnoise4(x, y, px, py, k, u.ids.x); }
fn fbm(uv: vec2<f32>, cx: i32, oct: i32, gain: f32, k: i32, ridge: bool) -> f32 {
    var sum = 0.0; var amp = 1.0; var f = 1; var norm = 0.0;
    for (var o = 0; o < min(oct, 8); o++) {
        var n = vn(uv.x * f32(cx * f), uv.y * f32(cx * f), cx * f, cx * f, k + o * 17);
        if (ridge) { n = 1.0 - abs(n * 2.0 - 1.0); }
        sum += amp * n; norm += amp; amp *= gain; f *= 2;
    }
    return sum / norm;
}
fn nz(uv: vec2<f32>, cx: i32, cy: i32, oct: i32, k: i32) -> f32 {
    var sum = 0.0; var amp = 0.5; var f = 1; var norm = 0.0;
    for (var o = 0; o < min(oct, 8); o++) {
        sum += amp * vn(uv.x * f32(cx * f), uv.y * f32(cy * f), cx * f, cy * f, k + o * 17);
        norm += amp; amp *= 0.5; f *= 2;
    }
    return sum / norm;
}
fn vor_s(uv: vec2<f32>, n: i32, seed: u32) -> vec3<f32> {
    let p = uv * f32(n); let ix = i32(floor(p.x)); let iy = i32(floor(p.y));
    var f1 = 9.0; var f2 = 9.0; var vid = 0.0;
    for (var j = -1; j <= 1; j++) { for (var i = -1; i <= 1; i++) {
        let cx = ix + i; let cy = iy + j; let wx = wrapi(cx, n); let wy = wrapi(cy, n);
        let dx = f32(cx) + hash4(wx, wy, 1, seed) - p.x; let dy = f32(cy) + hash4(wx, wy, 2, seed) - p.y;
        let d = sqrt(dx * dx + dy * dy);
        if (d < f1) { f2 = f1; f1 = d; vid = hash4(wx, wy, 3, seed); } else if (d < f2) { f2 = d; }
    } }
    return vec3<f32>(f1, f2, vid);
}
fn vor(uv: vec2<f32>, n: i32) -> vec3<f32> { return vor_s(uv, n, u.ids.x); }
fn ctr(v: f32, c: f32, b: f32) -> f32 { return c01((v - 0.5) * c + 0.5 + b); }
fn ramp3(t: f32) -> vec3<f32> { if (t < 0.5) { return mix(CL(0), CL(1), t * 2.0); } return mix(CL(1), CL(2), (t - 0.5) * 2.0); }
fn steps(t: f32, n: f32) -> f32 { if (n > 1.0) { return floor(t * n * 0.9999) / (n - 1.0); } return t; }
fn fine_n() -> f32 { return min(f32(u.ids.z), 256.0); }
fn fcell(uv: vec2<f32>) -> vec2<i32> { return vec2<i32>(floor(uv * fine_n())); }

// ---------------------------------------------------------------- noise family
fn g_clouds(uv: vec2<f32>) -> vec3<f32> { return ramp3(steps(ctr(fbm(uv, PI_(0), PI_(1), P(2), 3, false), P(3), P(4)), P(5))); }
fn g_marble(uv: vec2<f32>) -> vec3<f32> {
    let n = fbm(uv, PI_(0), PI_(4), 0.55, 8, false);
    let v = abs(sin((uv.x * P(1) + (n - 0.5) * P(2)) * PI));
    let t = pow(1.0 - v, P(3));
    let cl = fbm(uv, PI_(0) * 2, 3, 0.5, 40, false);
    return mix(CL(0), CL(1), c01(t + (cl - 0.5) * P(5)));
}
fn g_cells(uv: vec2<f32>) -> vec3<f32> {
    let v = vor(uv, PI_(0));
    let e = v.y - v.x + (fbm(uv, 16, 2, 0.5, 70, false) - 0.5) * P(5) * 0.3;
    let edge = 1.0 - smooth_(P(1) * 0.6, P(1) * 0.6 + 0.08, e);
    let sty = PI_(4);
    if (sty == 1) { return mix(shade(CL(0), 0.9 + v.z * 0.2), CL(1), edge); }
    if (sty == 2) { return shade(CL(0), (1.0 - P(2) * 0.5 + v.z * P(2)) * (1.0 - v.x * P(3) * 0.9)); }
    return mix(shade(CL(0), (1.0 - P(2) * 0.5 + v.z * P(2)) * (1.0 - v.x * P(3) * 0.7)), CL(1), edge);
}
fn g_lava(uv: vec2<f32>) -> vec3<f32> {
    let wx = (fbm(uv, PI_(0), 3, 0.5, 5, false) - 0.5) * P(1) * 0.25;
    let wy = (fbm(uv, PI_(0), 3, 0.5, 9, false) - 0.5) * P(1) * 0.25;
    let n = fbm(uv + vec2<f32>(wx, wy), PI_(0), PI_(2), 0.55, 20, true);
    return ramp3(c01(pow(max(n, 0.0), P(3) * 2.2) * 1.8 - P(4) * 0.6));
}
fn g_wood(uv: vec2<f32>) -> vec3<f32> {
    var knot = 0.0; if (vor(uv, 3).x < 0.18) { knot = P(4) * 0.25; }
    let wob = (fbm(uv, 3, 3, 0.5, 4, false) - 0.5) * P(1) + knot;
    let d = fr(uv.x * P(0) + wob);
    let t = pow(abs(d * 2.0 - 1.0), P(3));
    let g = (nz(uv, 32, 2, 3, 12) - 0.5) * P(2);
    return mix(CL(0), CL(1), c01(t * 0.8 + g + 0.1));
}
fn g_camo(uv: vec2<f32>) -> vec3<f32> {
    let n1 = fbm(uv, PI_(0), PI_(3), 0.5, 31, false); let n2 = fbm(uv, PI_(0) + 1, PI_(3), 0.5, 77, false);
    let e = P(4) + 0.001;
    let a = smooth_(P(1) - e, P(1) + e, n1); let b = smooth_(P(2) - e, P(2) + e, n2);
    return mix(mix(CL(0), CL(1), a), CL(2), b * (1.0 - a * 0.5));
}
fn g_static(uv: vec2<f32>) -> vec3<f32> {
    let n = max(1.0, round(fine_n() / P(1))); let g = vec2<i32>(floor(uv * n));
    let r = hs(g.x, g.y, 1);
    var gg = r; var bb = r; if (P(2) < 0.5) { gg = hs(g.x, g.y, 2); bb = hs(g.x, g.y, 3); }
    let base = mix(CL(0), CL(1), P(3)); let k = P(0) * 2.0;
    var sl = 1.0; if ((g.y & 1) == 1) { sl = 1.0 - P(4) * 0.4; }
    return clamp(base + (vec3<f32>(r, gg, bb) - 0.5) * k, vec3<f32>(0.0), vec3<f32>(1.0)) * sl;
}
fn g_plasma(uv: vec2<f32>) -> vec3<f32> {
    let n = fbm(uv, PI_(2), 4, 0.5, 13, false) - 0.5;
    let F = P(0) * 2.0 * PI; let F2 = f32(max(1, (PI_(0) + 1) / 2)) * 2.0 * PI;
    let t = (sin(uv.x * F + n * P(1) * 6.0 + P(3)) + sin(uv.y * F + n * P(1) * 6.0) + sin((uv.x + uv.y) * F2 + n * P(1) * 4.0)) / 6.0 + 0.5;
    return ramp3(steps(c01(t), P(4)));
}
fn g_contour(uv: vec2<f32>) -> vec3<f32> {
    let n = fbm(uv, PI_(0), PI_(1), 0.5, 51, false); let l = n * P(2); let f = l - floor(l);
    var tt = n; if (P(4) > 0.5) { tt = floor(l) / P(2); }
    let base = mix(CL(0), CL(1), tt);
    if (f < P(3) || f > 1.0 - P(3) * 0.3) { return mix(base, CL(2), 0.85); }
    return base;
}
fn g_rock(uv: vec2<f32>) -> vec3<f32> {
    let v = vor(uv, PI_(0));
    let e = v.y - v.x + (fbm(uv, 12, 3, 0.5, 61, false) - 0.5) * 0.25;
    let s = fbm(uv, 8, PI_(3), 0.55, 5, false);
    let col = mix(CL(1), CL(0), c01(s * (1.0 + P(2)) * 0.9 + (v.z - 0.5) * P(4)));
    if (e < P(1)) { return mix(col, CL(2), smooth_(P(1), 0.0, e)); }
    return col;
}
fn g_dirt_noise(uv: vec2<f32>) -> vec3<f32> {
    let n = ctr(fbm(uv, PI_(0), PI_(4), 0.55, 2, false), P(3), 0.0);
    var col = mix(CL(1), CL(0), n);
    let cn = max(1.0, round(fine_n() / P(2))); let g = vec2<i32>(floor(uv * cn));
    let r = hs(g.x, g.y, 5);
    if (r < P(1)) { col = mix(col, CL(2), 0.5 + r / P(1) * 0.4); }
    return col;
}
fn g_psx(uv: vec2<f32>) -> vec3<f32> {
    let n = fbm(uv, PI_(0), PI_(1), 0.5, 17, false) + P(2);
    let fc = fcell(uv);
    var th = bayer(fc.x, fc.y); if (P(4) > 0.5) { th = hs(fc.x, fc.y, 9); }
    let t = n + (th - 0.5) * P(3) * 0.8;
    if (t > 0.5) { return CL(1); } return CL(0);
}
fn g_bark(uv: vec2<f32>) -> vec3<f32> {
    let v = nz(uv, PI_(0), 2, 4, 2); let d = nz(uv, PI_(0) * 2, 5, 3, 9);
    var col = ramp3(ctr(v * (1.0 - P(2) * 0.4) + d * P(2) * 0.4, P(1), 0.0));
    let mo = fbm(uv, 4, 3, 0.5, 33, false);
    if (P(3) > 0.0 && mo > 0.62 - P(3) * 0.2) { col = mix(col, vec3<f32>(60.0, 100.0, 40.0) / 255.0, 0.6); }
    return col;
}

// ---------------------------------------------------------------- foliage (alpha cutouts, drawn on a 64x64 card)
fn over(acc: vec4<f32>, col: vec3<f32>, a: f32) -> vec4<f32> {
    let ao = a + acc.a * (1.0 - a);
    if (ao <= 0.0) { return acc; }
    return vec4<f32>((col * a + acc.rgb * acc.a * (1.0 - a)) / ao, ao);
}
fn aa_px() -> f32 { return 64.0 / f32(u.ids.z); }
fn cov(sd: f32) -> f32 { return clamp(0.5 - sd / aa_px(), 0.0, 1.0); }
fn ell_sd(p: vec2<f32>, c: vec2<f32>, rx0: f32, ry0: f32, rot: f32) -> f32 {
    let rx = max(rx0, 0.5); let ry = max(ry0, 0.5);
    let d = p - c; let cs = cos(rot); let sn = sin(rot);
    let q = vec2<f32>(cs * d.x + sn * d.y, -sn * d.x + cs * d.y);
    let k = length(q / vec2<f32>(rx, ry));
    return (k - 1.0) * min(rx, ry);
}
fn seg_d(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ba = b - a; let t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0); return length(p - a - ba * t);
}
fn qbez(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, t: f32) -> vec2<f32> { let s = 1.0 - t; return s * s * a + 2.0 * s * t * b + t * t * c; }

fn g_grass(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 64.0; var acc = vec4<f32>(CL(0), 0.0);
    for (var i = 0; i < min(PI_(0), 70); i++) {
        let x = hs(i, 0, 1) * 64.0; let hh = 64.0 * (1.0 - P(3) * hs(i, 0, 2) * 0.75) * 0.97;
        let lean = (hs(i, 0, 3) - 0.5) * P(2) * 64.0; let bw = max(0.8, P(1) * (0.6 + hs(i, 0, 4) * 0.8) / 2.0); let t = hs(i, 0, 5) * P(4);
        let sy = 64.0 - q.y; let s = clamp(sy / hh, 0.0, 1.0);
        let bx = x + lean * (2.0 * (1.0 - s) * s * 0.15 + s * s);
        let sd = max(abs(q.x - bx) - bw * (1.0 - s), sy - hh);
        let a = cov(sd);
        if (a > 0.0) { acc = over(acc, mix(shade(CL(0), 0.75 + t * 0.5), mix(CL(0), CL(1), 0.45 + t * 0.55), s), a); }
    }
    return acc;
}
fn g_leaves(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 64.0; var acc = vec4<f32>(CL(0), 0.0);
    let smax = P(1) * 1.3 * 1.6;
    for (var i = 0; i < min(PI_(0), 400); i++) {
        let c = vec2<f32>(hs(i, 0, 1), hs(i, 0, 2)) * 64.0;
        var d = q - c; d = d - 64.0 * round(d / 64.0);
        if (abs(d.x) > smax || abs(d.y) > smax) { continue; }
        let rot = hs(i, 0, 3) * 6.283; let sz = P(1) * (0.7 + hs(i, 0, 4) * 0.6);
        let t = hs(i, 0, 5) * P(3) + (c.y / 64.0) * (1.0 - P(3)) * 0.4;
        let a = cov(ell_sd(d, vec2<f32>(0.0), sz, sz * P(2) * 1.2, rot));
        if (a > 0.0) { acc = over(acc, mix(CL(0), CL(1), c01(t)), a); }
        if (P(4) > 0.5) {
            let dir = vec2<f32>(cos(rot), sin(rot)) * sz * 0.8;
            let va = cov(seg_d(d, -dir, dir) - 0.5);
            if (va > 0.0) { acc = over(acc, shade(CL(0), 0.8), va * step(0.01, a)); }
        }
    }
    return acc;
}
fn fern_pt(t: f32) -> vec2<f32> {
    let cv = P(1);
    return qbez(vec2<f32>(32.0, 64.0), vec2<f32>(32.0 - cv * 6.4, 32.0), vec2<f32>(32.0 + cv * 22.4, 2.56), t);
}
fn g_fern(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 64.0; var acc = vec4<f32>(CL(0), 0.0);
    var dm = 1e9;
    for (var i = 0; i < 20; i++) { dm = min(dm, seg_d(q, fern_pt(f32(i) / 20.0), fern_pt(f32(i + 1) / 20.0))); }
    acc = over(acc, CL(0), cov(dm - P(4) * 0.5));
    let np = PI_(0);
    for (var i = 1; i <= min(np, 22); i++) {
        let t = 0.08 + 0.9 * f32(i) / f32(np); let p = fern_pt(t); let q2 = fern_pt(min(1.0, t + 0.02));
        let ang = atan2(q2.y - p.y, q2.x - p.x); let L = P(2) * (1.15 - t * 0.85) * 2.0;
        if (length(q - p) > L * 1.3 + 2.0) { continue; }
        let col = mix(CL(0), CL(1), 0.35 + t * 0.6 + hs(i, 0, 1) * 0.1);
        for (var s = 0; s < 2; s++) {
            let sdn = f32(s * 2 - 1); let a = ang + sdn * P(3);
            let c = p + vec2<f32>(cos(a), sin(a)) * L * 0.55;
            acc = over(acc, col, cov(ell_sd(q, c, L * 0.55, max(0.9, L * 0.16), a)));
        }
    }
    return acc;
}
fn g_flowers(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 64.0; var acc = vec4<f32>(CL(0), 0.0); let n = PI_(0);
    for (var i = 0; i < min(n, 8); i++) {
        let x = (f32(i) + 0.5) / f32(n) * 64.0 + (hs(i, 0, 1) - 0.5) * 6.4; let hy = 64.0 * (0.15 + hs(i, 0, 2) * 0.35); let lean = (hs(i, 0, 3) - 0.5) * 9.6;
        var dm = 1e9;
        for (var k = 0; k < 12; k++) {
            dm = min(dm, seg_d(q, qbez(vec2<f32>(x, 64.0), vec2<f32>(x, (64.0 + hy) / 2.0), vec2<f32>(x + lean, hy), f32(k) / 12.0), qbez(vec2<f32>(x, 64.0), vec2<f32>(x, (64.0 + hy) / 2.0), vec2<f32>(x + lean, hy), f32(k + 1) / 12.0)));
        }
        acc = over(acc, CL(0), cov(dm - P(3) * 0.5));
        if (P(4) > 0.5) {
            let lc = shade(CL(0), 1.1);
            acc = over(acc, lc, cov(ell_sd(q, vec2<f32>(x + 4.0, 51.2), 4.0, 1.6, -0.5)));
            acc = over(acc, lc, cov(ell_sd(q, vec2<f32>(x - 4.0, 44.8), 4.0, 1.6, 0.5)));
        }
        let hx = x + lean; let pc = shade(CL(1), 0.85 + hs(i, 0, 4) * 0.3); let sz = P(2);
        for (var k = 0; k < PI_(1); k++) {
            let a = f32(k) / f32(PI_(1)) * 6.283;
            acc = over(acc, pc, cov(ell_sd(q, vec2<f32>(hx + cos(a) * sz * 0.55, hy + sin(a) * sz * 0.55), sz * 0.5, sz * 0.3, a)));
        }
        acc = over(acc, CL(2), cov(length(q - vec2<f32>(hx, hy)) - sz * 0.32));
    }
    return acc;
}
fn g_vine(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 64.0; var acc = vec4<f32>(CL(0), 0.0); let ns = PI_(0);
    for (var s = 0; s < min(ns, 9); s++) {
        let x0 = (f32(s) + 0.5) / f32(ns) * 64.0 + (hs(s, 0, 1) - 0.5) * 6.4; let L = 64.0 * P(4) * (0.6 + hs(s, 0, 2) * 0.4);
        let ph = hs(s, 0, 3) * 6.0; let frq = 3.0 + hs(s, 0, 4) * 3.0; let wig = P(3) * 5.12;
        let xo = x0 + sin(q.y / 64.0 * frq + ph) * wig;
        let slope = cos(q.y / 64.0 * frq + ph) * wig * frq / 64.0;
        let sdv = max(abs(q.x - xo) / sqrt(1.0 + slope * slope) - 0.6, q.y - L);
        acc = over(acc, CL(0), cov(sdv));
        let nl = PI_(1);
        for (var i = 0; i < min(nl, 24); i++) {
            let y = (f32(i) + 0.5) / f32(nl) * L;
            if (abs(q.y - y) > P(2) * 1.6) { continue; }
            var sd = -1.0; if ((i & 1) == 1) { sd = 1.0; }
            let sz = P(2) * (0.7 + hs(s, i, 5) * 0.6);
            let xc = x0 + sin(y / 64.0 * frq + ph) * wig;
            let col = mix(CL(0), CL(1), 0.4 + hs(s, i, 6) * 0.6);
            acc = over(acc, col, cov(ell_sd(q, vec2<f32>(xc + sd * sz * 0.8, y), sz, sz * 0.6, sd * 0.5 + (hs(s, i, 7) - 0.5) * 0.6)));
        }
    }
    return acc;
}

// ---------------------------------------------------------------- surfaces
fn g_brick(uv: vec2<f32>) -> vec3<f32> {
    let n0 = PI_(0); let rows = max(2, n0 - (n0 % 2)); let cols = max(1, PI_(1));
    let q = uv * 64.0; let bh = 64.0 / f32(rows); let bw = 64.0 / f32(cols); let mw = P(2);
    let row = i32(floor(q.y / bh));
    var xx = q.x + f32(row & 1) * bw * 0.5; xx = xx - 64.0 * floor(xx / 64.0);
    let bx = i32(floor(xx / bw)); let lx = xx - f32(bx) * bw; let ly = q.y - f32(row) * bh;
    let n = nz(uv, 16, 16, 2, 5) - 0.5;
    if (lx < mw || ly < mw) { return shade(CL(1), 1.0 + n * 0.5 * P(4)); }
    var col = shade(CL(0), 1.0 + (hs(bx, row, 9) - 0.5) * P(3) * 1.2 + n * P(4) * 0.6);
    if (lx < mw + 1.0 || ly < mw + 1.0) { col = col * 1.18; } else if (lx > bw - 2.0 || ly > bh - 2.0) { col = col * 0.8; }
    return col;
}
fn g_stone(uv: vec2<f32>) -> vec3<f32> {
    let rows = max(PI_(0), 1); let q = uv * 64.0; let rh = 64.0 / f32(rows); let r = min(rows - 1, i32(floor(q.y / rh)));
    let uu = uv.x; var t = 0.0; var en = 1.0; var bi = 0;
    for (var k = 0; k < 10; k++) {
        en = min(1.0, t + 0.18 + hs(r, k, 40) * 0.3);
        if (1.0 - en < 0.12) { en = 1.0; }
        bi = k; if (uu < en || en >= 1.0) { break; }
        t = en;
    }
    let lx = (uu - t) * 64.0; let ly = q.y - f32(r) * rh; let mw = P(1);
    let n = nz(uv, 12, 12, 3, 3) - 0.5;
    if (lx < mw || ly < mw) { return shade(CL(1), 1.0 + n * 0.4); }
    var col = shade(CL(0), 1.0 + (hs(bi, r, 4) - 0.5) * P(2) + n * 0.8);
    if (lx < mw + 1.0 || ly < mw + 1.0) { col = col * 1.2; } else if ((en - uu) * 64.0 < 2.0 || (f32(r + 1) * rh - q.y) < 2.0) { col = col * 0.75; }
    return col;
}
fn g_cobble(uv: vec2<f32>) -> vec3<f32> {
    let v = vor(uv, PI_(0)); let e = v.y - v.x;
    if (e < P(1)) { return mix(CL(1), CL(0), smooth_(0.0, P(1), e) * 0.5); }
    let dome = 1.1 - v.x * 0.5; let n = nz(uv, 20, 20, 2, 7) - 0.5;
    return shade(CL(0), dome * (1.0 + (v.z - 0.5) * P(2) + n * 0.4));
}
fn g_planks(uv: vec2<f32>) -> vec3<f32> {
    let vert = P(1) > 0.5; var a = uv.y; var b = uv.x; if (vert) { a = uv.x; b = uv.y; }
    let n = max(PI_(0), 1); let id = i32(floor(a * f32(n))); let la = (a * f32(n) - f32(id)) * 64.0 / f32(n);
    if (la < P(2)) { return shade(CL(1), 0.45); }
    let g = nz(vec2<f32>(a, b), 28, 3, 3, id * 31);
    let ring = (sin((g + hs(id, 0, 1)) * 18.0) * 0.5 + 0.5) * P(3);
    var col = mix(CL(0), CL(1), clamp(ring * 0.7 + (hs(id, 1, 2) - 0.5) * 0.3, 0.0, 1.0));
    if (la < P(2) + 1.0) { col = col * 1.15; }
    return col;
}
fn g_concrete(uv: vec2<f32>) -> vec3<f32> {
    let n = nz(uv, PI_(0), PI_(0), 4, 1); let st = nz(uv, 3, 3, 3, 9);
    var col = mix(CL(1), CL(0), n); col = col * (1.0 - st * P(2) * 0.25);
    let fc = fcell(uv); let r = hs(fc.x, fc.y, 77);
    if (r < P(1)) { col = col * 0.6; } else if (r > 1.0 - P(1)) { col = col * 1.25; }
    return col;
}
fn g_dirt(uv: vec2<f32>) -> vec3<f32> {
    let n = nz(uv, PI_(0), PI_(0), 5, 2); var col = mix(CL(1), CL(0), smooth_(0.2, 0.8, n));
    let fc = fcell(uv); let r = hs(fc.x >> 1, fc.y >> 1, 5);
    if (r < P(1)) { col = shade(mix(CL(0), vec3<f32>(150.0, 140.0, 125.0) / 255.0, 0.5), 0.8 + hs(fc.x, fc.y, 6) * 0.4); }
    return shade(col, 0.92 + hs(fc.x, fc.y, 8) * 0.16);
}
fn g_grating(uv: vec2<f32>) -> vec3<f32> {
    let cw = 64.0 / f32(max(PI_(0), 1)); let q = uv * 64.0;
    let lx = q.x - cw * floor(q.x / cw); let ly = q.y - cw * floor(q.y / cw);
    let fc = fcell(uv); let n = hs(fc.x, fc.y, 3) * 0.12; let bar = P(1);
    if (lx < bar || ly < bar) { var col = shade(CL(0), 0.95 + n); if (lx < 1.0 || ly < 1.0) { col = col * 1.3; } return col; }
    var k = 1.0; if (lx < bar + 1.0 || ly < bar + 1.0) { k = 2.5; }
    return shade(CL(1), k);
}
fn g_plate(uv: vec2<f32>) -> vec3<f32> {
    let q = uv * 64.0; let e = min(min(q.x, q.y), min(64.0 - q.x, 64.0 - q.y));
    let br = nz(uv, 2, 64, 2, 4); let fc = fcell(uv);
    var col = shade(CL(0), 1.0 + (br - 0.5) * P(2) * 0.5 + (hs(fc.x, fc.y, 2) - 0.5) * 0.05);
    if (e < 1.0) { col = CL(1); } else if (e < 2.0) { col = shade(CL(0), 1.35); } else if (e < 3.0) { col = shade(CL(0), 0.8); }
    let n = PI_(0); let rr = P(1); let ins = max(4.0, rr * 2.5);
    for (var i = 0; i < min(n, 8); i++) {
        var t = 0.5; if (n > 1) { t = f32(i) / f32(n - 1); }
        let pp = ins + t * (64.0 - 2.0 * ins);
        for (var s = 0; s < 4; s++) {
            var c = vec2<f32>(pp, ins);
            if (s == 1) { c = vec2<f32>(pp, 64.0 - ins - 1.0); } else if (s == 2) { c = vec2<f32>(ins, pp); } else if (s == 3) { c = vec2<f32>(64.0 - ins - 1.0, pp); }
            let d = length(q - c);
            if (d < rr + 1.0 && d >= rr) { col = shade(CL(1), 1.2); }
            else if (d < rr) { col = shade(CL(0), 1.15 + (-(q.x - c.x) - (q.y - c.y)) * 0.08); }
        }
    }
    return col;
}
fn g_checker(uv: vec2<f32>) -> vec3<f32> {
    let n = f32(max(PI_(0), 1));
    if (((i32(floor(uv.x * n)) + i32(floor(uv.y * n))) & 1) == 1) { return CL(1); } return CL(0);
}
fn g_tiles(uv: vec2<f32>) -> vec3<f32> {
    let n = f32(max(PI_(0), 1)); let cw = 64.0 / n; let tx = i32(floor(uv.x * n)); let ty = i32(floor(uv.y * n));
    let lx = (uv.x * n - f32(tx)) * cw; let ly = (uv.y * n - f32(ty)) * cw; let gr = P(1);
    if (lx < gr || ly < gr) { return CL(1); }
    var col = shade(CL(0), 1.0 + (hs(tx, ty, 4) - 0.5) * P(2) + (nz(uv, 8, 8, 2, 2) - 0.5) * 0.25);
    if (lx < gr + 1.0 || ly < gr + 1.0) { col = col * 1.2; } else if (lx > cw - 2.0 || ly > cw - 2.0) { col = col * 0.8; }
    return col;
}
fn g_moss(uv: vec2<f32>) -> vec4<f32> {
    let n = nz(uv, PI_(0), PI_(0), 5, 3); let a = smooth_(1.0 - P(1) - P(2), 1.0 - P(1) + P(2), n);
    let col = mix(CL(1), CL(0), nz(uv, 16, 16, 2, 8) * 1.2); let fc = fcell(uv);
    var al = 0.0; if (a > 0.5 + (hs(fc.x, fc.y, 1) - 0.5) * 0.5) { al = 1.0; }
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), al);
}
fn g_rust(uv: vec2<f32>) -> vec4<f32> {
    let n = nz(uv, PI_(0), PI_(0), 5, 11); let fc = fcell(uv);
    var al = 0.0; if (n > 1.0 - P(1)) { al = 1.0; }
    if (hs(fc.x, fc.y, 55) < P(2) * smooth_(0.3, 0.6, n)) { al = 1.0; }
    let col = mix(CL(1), CL(0), nz(uv, 12, 12, 3, 12) * 1.4);
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), al);
}
fn g_caustic(uv: vec2<f32>) -> vec3<f32> {
    let a = vor(uv, PI_(0)); let b = vor_s(uv, PI_(0) + 2, 991u);
    let l = (1.0 - smooth_(0.0, P(1), a.y - a.x)) + (1.0 - smooth_(0.0, P(1), b.y - b.x)) * 0.7;
    return mix(CL(0), CL(1), clamp(l, 0.0, 1.0) * 0.9 + nz(uv, 4, 4, 2, 0) * 0.1);
}
fn g_lavacells(uv: vec2<f32>) -> vec3<f32> {
    let v = vor(uv, PI_(0)); let e = v.y - v.x; let g = 1.0 - smooth_(0.0, P(1), e); let n = nz(uv, 10, 10, 3, 4);
    let crust = shade(CL(0), 0.7 + n * 0.8);
    return mix(crust, mix(vec3<f32>(230.0, 60.0, 10.0) / 255.0, CL(1), g), g);
}
fn g_scifi(uv: vec2<f32>) -> vec3<f32> {
    let cols = f32(max(PI_(0), 1)); let rows = f32(max(PI_(1), 1)); let cw = 64.0 / cols; let ch = 64.0 / rows;
    let tx = i32(floor(uv.x * cols)); let ty = i32(floor(uv.y * rows));
    let lx = (uv.x * cols - f32(tx)) * cw; let ly = (uv.y * rows - f32(ty)) * ch; let id = hs(tx, ty, 6);
    if (lx < 1.0 || ly < 1.0) { return shade(CL(0), 0.35); }
    if (lx < 2.0 || ly < 2.0) { return shade(CL(0), 1.35); }
    var col = shade(CL(0), 0.85 + id * 0.3);
    let ix = lx - cw * 0.25; let iy = ly - ch * 0.4;
    if (id < P(2) && ix > 0.0 && ix < cw * 0.5 && iy > 0.0 && iy < max(2.0, ch * 0.12)) { return CL(1); }
    if (id > 0.6 && ly > ch * 0.6 && ly < ch * 0.85 && lx > 4.0 && lx < cw - 4.0 && ((i32(ly) & 1) == 1)) { col = col * 0.6; }
    return col;
}

@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / vec2<f32>(f32(u.ids.z), f32(u.ids.w));
    var o = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    switch u.ids.y {
        case 0u: { o = vec4<f32>(g_clouds(uv), 1.0); }
        case 1u: { o = vec4<f32>(g_marble(uv), 1.0); }
        case 2u: { o = vec4<f32>(g_cells(uv), 1.0); }
        case 3u: { o = vec4<f32>(g_lava(uv), 1.0); }
        case 4u: { o = vec4<f32>(g_wood(uv), 1.0); }
        case 5u: { o = vec4<f32>(g_camo(uv), 1.0); }
        case 6u: { o = vec4<f32>(g_static(uv), 1.0); }
        case 7u: { o = vec4<f32>(g_plasma(uv), 1.0); }
        case 8u: { o = vec4<f32>(g_contour(uv), 1.0); }
        case 9u: { o = vec4<f32>(g_rock(uv), 1.0); }
        case 10u: { o = vec4<f32>(g_dirt_noise(uv), 1.0); }
        case 11u: { o = vec4<f32>(g_psx(uv), 1.0); }
        case 12u: { o = g_grass(uv); }
        case 13u: { o = g_leaves(uv); }
        case 14u: { o = g_fern(uv); }
        case 15u: { o = g_flowers(uv); }
        case 16u: { o = g_vine(uv); }
        case 17u: { o = vec4<f32>(g_bark(uv), 1.0); }
        case 18u: { o = vec4<f32>(g_brick(uv), 1.0); }
        case 19u: { o = vec4<f32>(g_stone(uv), 1.0); }
        case 20u: { o = vec4<f32>(g_cobble(uv), 1.0); }
        case 21u: { o = vec4<f32>(g_planks(uv), 1.0); }
        case 22u: { o = vec4<f32>(g_concrete(uv), 1.0); }
        case 23u: { o = vec4<f32>(g_dirt(uv), 1.0); }
        case 24u: { o = vec4<f32>(g_grating(uv), 1.0); }
        case 25u: { o = vec4<f32>(g_plate(uv), 1.0); }
        case 26u: { o = vec4<f32>(g_checker(uv), 1.0); }
        case 27u: { o = vec4<f32>(g_tiles(uv), 1.0); }
        case 28u: { o = g_moss(uv); }
        case 29u: { o = g_rust(uv); }
        case 30u: { o = vec4<f32>(g_caustic(uv), 1.0); }
        case 31u: { o = vec4<f32>(g_lavacells(uv), 1.0); }
        case 32u: { o = vec4<f32>(g_scifi(uv), 1.0); }
        default: {}
    }
    return vec4<f32>(clamp(o.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), o.a);
}
