// Tileable parametric patterns defined on continuous tile coordinates (period 1). Randomness hashes WRAPPED cell indices.
// (STAMP_* and MEANDER/MAZE constants are prepended by the host.)

fn hp(x: i32, y: i32, k: i32, seed: i32) -> f32 { return hash4(x, y, k, u32(seed)); }
fn trw(x: f32) -> f32 { return abs(fr(x) * 2.0 - 1.0); }
fn vnp(u: f32, v: f32, cells: i32, k: i32, seed: i32) -> f32 { return vnoise4(u * f32(cells), v * f32(cells), cells, cells, k, u32(seed)); }
fn mod_(a: i32, n: i32) -> i32 { return wrapi(a, n); }

const DIRS = array<vec2<f32>, 8>(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(2.0, 1.0), vec2<f32>(1.0, 2.0), vec2<f32>(2.0, -1.0), vec2<f32>(1.0, -2.0));

fn p_stripes(u_: f32, v_: f32) -> vec3<f32> { let d = DIRS[u32(clamp(PI_(1), 0, 7))]; if (fr(P(0) * (d.x * u_ + d.y * v_)) < P(2)) { return CL(0); } return CL(1); }
fn p_checker(u_: f32, v_: f32) -> vec3<f32> { let n = P(0); if (((i32(floor(n * u_)) + i32(floor(n * v_))) & 1) == 1) { return CL(1); } return CL(0); }
fn plaid_band(t: f32) -> vec3<f32> {
    if (t < 0.35) { return CL(0); } if (t < 0.45) { return CL(2); } if (t < 0.8) { return CL(1); } if (t < 0.8 + P(1)) { return CL(3); } return CL(0);
}
fn p_plaid(u_: f32, v_: f32) -> vec3<f32> {
    let n = P(0); let hv = plaid_band(fr(n * u_)); let hh = plaid_band(fr(n * v_));
    let w = (i32(floor(u_ * n * 16.0)) + i32(floor(v_ * n * 16.0))) & 1;
    var k = 0.86; if (w == 1) { k = 1.0; }
    return mix(hv, hh, 0.5) * k;
}
fn p_hound(u_: f32, v_: f32) -> vec3<f32> {
    let x = i32(floor(fr(P(0) * u_) * 8.0)); let y = i32(floor(fr(P(0) * v_) * 8.0));
    var dark = 0; if (((x + y) & 3) < 2) { dark = (x >> 2) & 1; } else { dark = (y >> 2) & 1; }
    if (dark == 1) { return CL(1); } return CL(0);
}
fn p_chevron(u_: f32, v_: f32) -> vec3<f32> { if (fr(P(0) * v_ + P(2) * 2.0 * trw(P(1) * u_)) < P(3)) { return CL(0); } return CL(1); }
fn p_herring(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let zig = PI_(1); let len = PI_(2);
    let s = P(0) * v_ + P(4) * 2.0 * trw(P(1) * u_); let r = i32(floor(s));
    let a = f32(zig * len) * u_ + f32(r & 1) * 0.5;
    if (fr(s) < P(3) || fr(a) < P(3) * 1.5) { return CL(2); }
    if (hp(mod_(i32(floor(a)), zig * len), mod_(r, n), 3, 1) < 0.5) { return CL(0); } return CL(1);
}
fn p_basket(u_: f32, v_: f32) -> vec3<f32> {
    let n = P(0); let bx = i32(floor(n * u_)); let by = i32(floor(n * v_)); let o = (bx + by) & 1;
    var tt = fr(n * u_); var along = fr(n * v_); if (o == 1) { tt = fr(n * v_); along = fr(n * u_); }
    let w = fr(tt * P(1));
    if (w < P(2)) { return CL(2); }
    var c = CL(1); if (o == 1) { c = CL(0); }
    return c * (0.85 + 0.3 * abs(sin(along * PI)));
}
fn p_argyle(u_: f32, v_: f32) -> vec3<f32> {
    let n = P(0); let fu = fr(n * u_) - 0.5; let fv = fr(n * v_) - 0.5; let d = abs(fu) + abs(fv);
    var par = 0; if (P(2) > 0.5 && (PI_(0) % 2) == 0) { par = (i32(floor(n * u_)) + i32(floor(n * v_))) & 1; }
    if (P(3) > 0.0 && (abs(fu - fv) < P(3) || abs(fu + fv) < P(3)) && d < 0.5 * P(1) + 0.15) { return CL(3); }
    if (d < 0.5 * P(1)) { if (par == 1) { return CL(2); } return CL(1); }
    return CL(0);
}
struct Lat { f1: f32, f2: f32, id: vec2<i32> };
fn p_hex(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let m = max(2, 2 * i32(round(f32(n) / 0.866 / 2.0)));
    let X = u_ * f32(n); let Y = v_ * f32(m) * 0.866; let i0 = i32(floor(u_ * f32(n))); let j0 = i32(floor(v_ * f32(m)));
    var f1 = 9.0; var f2 = 9.0; var id = vec2<i32>(0, 0);
    for (var j = j0 - 1; j <= j0 + 1; j++) { for (var i = i0 - 1; i <= i0 + 1; i++) {
        var off = 0.0; if ((mod_(j, m) & 1) == 1) { off = 0.5; }
        let cx = f32(i) + 0.5 + off; let cy = (f32(j) + 0.5) * 0.866; let d = length(vec2<f32>(X - cx, Y - cy));
        if (d < f1) { f2 = f1; f1 = d; id = vec2<i32>(mod_(i, n), mod_(j, m)); } else if (d < f2) { f2 = d; }
    } }
    if (f2 - f1 < P(1)) { return CL(1); }
    if (hp(id.x, id.y, 5, 1) < P(2)) { return CL(2); } return CL(0);
}
fn p_scales(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let m = PI_(1); let X = u_ * f32(n); let Y = v_ * f32(m) * 0.5;
    var found = false; var bj = 0; var bi = 0; var bd = 0.0;
    for (var j = i32(floor(Y * 2.0)) - 3; j <= i32(floor(Y * 2.0)) + 2; j++) { for (var i = i32(floor(X)) - 1; i <= i32(floor(X)) + 1; i++) {
        var off = 0.0; if ((mod_(j, m) & 1) == 1) { off = 0.5; }
        let cx = f32(i) + 0.5 + off; let cy = f32(j) * 0.5 + 0.5; let d = length(vec2<f32>(X - cx, Y - cy));
        if (d >= 0.5) { continue; }
        var better = !found; if (found) { if (P(3) > 0.5) { better = j < bj; } else { better = j > bj; } }
        if (better) { found = true; bj = j; bi = i; bd = d; }
    } }
    if (!found) { return CL(1); }
    let t = bd / 0.5; if (t > 1.0 - P(2)) { return CL(1); }
    var base = CL(0); if (hp(mod_(bi, n), mod_(bj, m), 7, 1) < P(4)) { base = base * 1.18; }
    return mix(base, CL(2), max(0.0, 0.5 - t) * 0.8);
}
fn p_waves(u_: f32, v_: f32) -> vec3<f32> { if (fr(P(0) * v_ + P(2) * sin(2.0 * PI * P(1) * u_)) < P(3)) { return CL(0); } return CL(1); }
fn p_polka(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let X = u_ * f32(n); let Y = v_ * f32(n); let i0 = i32(floor(X)); let j0 = i32(floor(Y));
    let offrows = P(3) > 0.5 && (n % 2) == 0;
    for (var j = j0 - 1; j <= j0 + 1; j++) { for (var i = i0 - 1; i <= i0 + 1; i++) {
        let wi = mod_(i, n); let wj = mod_(j, n);
        var off = 0.0; if (offrows && (wj & 1) == 1) { off = 0.5; }
        let cx = f32(i) + 0.5 + off + (hp(wi, wj, 1, 1) - 0.5) * P(2) * 2.0; let cy = f32(j) + 0.5 + (hp(wi, wj, 2, 1) - 0.5) * P(2) * 2.0;
        if (length(vec2<f32>(X - cx, Y - cy)) < P(1)) { if (hp(wi, wj, 3, 1) < P(4)) { return CL(2); } return CL(1); }
    } }
    return CL(0);
}
fn p_tris(u_: f32, v_: f32) -> vec3<f32> {
    let n = P(0); let fu = fr(n * u_); let fv = fr(n * v_); let t = fu + fv >= 1.0;
    let q = (i32(floor(n * u_)) + i32(floor(n * v_))) & 1;
    if (q == 0) { if (t) { return CL(1); } return CL(0); }
    if (t) { return CL(3); } return CL(2);
}
fn p_meander(u_: f32, v_: f32) -> vec3<f32> {
    let n = P(0); var on = false;
    if (P(1) > 0.5) { let y = u32(floor(fr(n * v_) * 8.0)); let x = u32(floor(fr(n * u_) * 8.0)); on = ((MAZE[y] >> x) & 1u) == 1u; }
    else { let y = u32(floor(fr(n * v_) * 6.0)); let x = u32(floor(fr(n * u_) * 6.0)); on = ((MEANDER[y] >> x) & 1u) == 1u; }
    if (on) { return CL(1); } return CL(0);
}
fn p_bricks(u_: f32, v_: f32) -> vec3<f32> {
    let R = PI_(1); let n = PI_(0); let y = v_ * f32(R); let row = i32(floor(y));
    var off = 0.0; if ((mod_(row, R) & 1) == 1) { off = 0.5; }
    let x = u_ * f32(n) + off; let bx = i32(floor(x)); let fx = fr(x); let fy = fr(y);
    if (fy < P(2) || fx < P(2) * f32(n) / f32(R)) { return CL(2); }
    let h = hp(mod_(bx, n), mod_(row, R), 9, 1);
    var c = CL(1); if (h < 0.5) { c = CL(0); }
    return c * (1.0 - P(3) * 0.25 + h * P(3) * 0.25);
}
fn seg2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 { let d = b - a; let t = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0); return length(p - a - d * t); }
fn p_circuit(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let sd = PI_(3); let i = i32(floor(u_ * f32(n))); let j = i32(floor(v_ * f32(n)));
    let p = vec2<f32>(fr(u_ * f32(n)), fr(v_ * f32(n))); let h = hp(mod_(i, n), mod_(j, n), 1, sd); let w = P(1);
    var d = 9.0;
    if (h < 0.25) { d = seg2(p, vec2<f32>(0.0, 0.5), vec2<f32>(1.0, 0.5)); }
    else if (h < 0.5) { d = seg2(p, vec2<f32>(0.5, 0.0), vec2<f32>(0.5, 1.0)); }
    else if (h < 0.65) { d = seg2(p, vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0)); }
    else if (h < 0.8) { d = seg2(p, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0)); }
    else if (h < 0.92) { d = min(seg2(p, vec2<f32>(0.5, 0.0), vec2<f32>(0.5, 0.5)), seg2(p, vec2<f32>(0.5, 0.5), vec2<f32>(1.0, 0.5))); }
    if (hp(mod_(i, n), mod_(j, n), 2, sd) < P(2)) { let dp = length(p - vec2<f32>(0.5)); if (dp < w * 1.8) { if (dp < w * 0.8) { return CL(0); } return CL(2); } }
    if (d < w) { return CL(1); } return CL(0);
}
fn p_truchet(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let sd = PI_(3); let i = i32(floor(u_ * f32(n))); let j = i32(floor(v_ * f32(n)));
    let x = fr(u_ * f32(n)); let y = fr(v_ * f32(n)); let o = hp(mod_(i, n), mod_(j, n), 1, sd) < 0.5;
    var d1 = length(vec2<f32>(x - 1.0, y)); var d2 = length(vec2<f32>(x, y - 1.0));
    if (o) { d1 = length(vec2<f32>(x, y)); d2 = length(vec2<f32>(x - 1.0, y - 1.0)); }
    let d = min(d1, d2);
    if (P(2) > 0.5) { if (d < 0.5) { return CL(1); } return CL(0); }
    if (abs(d1 - 0.5) < P(1) / 2.0 || abs(d2 - 0.5) < P(1) / 2.0) { return CL(1); } return CL(0);
}
fn p_dither(u_: f32, v_: f32, px: vec2<i32>) -> vec3<f32> {
    var s = 0.0; var amp = 1.0; var norm = 0.0; var f = 1;
    for (var o = 0; o < min(PI_(1), 4); o++) { s += amp * vnp(u_, v_, PI_(0) * f, o * 13, PI_(3)); norm += amp; amp *= 0.5; f *= 2; }
    let t = s / norm + (bayer(px.x, px.y) - 0.5) * P(2) * 0.5;
    if (t < 0.45) { return CL(0); } if (t < 0.6) { return CL(1); } return CL(2);
}
fn stamp_at(s: i32, fx: f32, fy: f32) -> u32 {
    let x = i32(floor(fx)); let y = i32(floor(fy)); let wh = STAMP_WH[u32(s)];
    if (x < 0 || y < 0 || x >= i32(wh.x) || y >= i32(wh.y)) { return 0u; }
    return (STAMP_ROWS[u32(s * 9 + y)] >> u32(x * 2)) & 3u;
}
fn p_scatter(u_: f32, v_: f32) -> vec3<f32> {
    let n = PI_(0); let sz = P(1); let sd = PI_(6); let X = u_ * f32(n); let Y = v_ * f32(n);
    let i0 = i32(floor(X)); let j0 = i32(floor(Y)); let rad = i32(ceil(sz * 0.75)) + 1;
    var out = CL(0);
    for (var j = j0 - rad; j <= j0 + rad; j++) { for (var i = i0 - rad; i <= i0 + rad; i++) {
        let wi = mod_(i, n); let wj = mod_(j, n);
        if (hp(wi, wj, 1, sd) > P(2)) { continue; }
        let cx = f32(i) + 0.5 + (hp(wi, wj, 2, sd) - 0.5) * P(3) * 2.0; let cy = f32(j) + 0.5 + (hp(wi, wj, 3, sd) - 0.5) * P(3) * 2.0;
        let dx = (X - cx) / sz; let dy = (Y - cy) / sz;
        if (abs(dx) > 0.75 || abs(dy) > 0.75) { continue; }
        let r = hp(wi, wj, 4, sd); var ang = 0.0;
        if (PI_(4) == 2) { ang = r * PI * 2.0; } else if (PI_(4) == 1) { ang = floor(r * 4.0) * PI / 2.0; }
        let c = cos(-ang); let s = sin(-ang); let rx = dx * c - dy * s; let ry = dx * s + dy * c;
        var st = i32(floor(hp(wi, wj, 5, sd) * f32(NSTAMP))); if (PI_(5) > 0) { st = (PI_(5) - 1) % NSTAMP; }
        let wh = STAMP_WH[u32(st)];
        let k = stamp_at(st, (rx + 0.5) * f32(wh.x), (ry + 0.5) * f32(wh.y));
        if (k == 0u) { continue; }
        if (k == 2u) { out = CL(2); } else if (hp(wi, wj, 6, sd) < 0.35) { out = CL(3); } else { out = CL(1); }
    } }
    return out;
}

@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / vec2<f32>(f32(u.ids.z), f32(u.ids.w));
    let px = vec2<i32>(floor(pos.xy));
    var o = vec3<f32>(0.0);
    switch u.ids.y {
        case 0u: { o = p_stripes(uv.x, uv.y); }
        case 1u: { o = p_checker(uv.x, uv.y); }
        case 2u: { o = p_plaid(uv.x, uv.y); }
        case 3u: { o = p_hound(uv.x, uv.y); }
        case 4u: { o = p_chevron(uv.x, uv.y); }
        case 5u: { o = p_herring(uv.x, uv.y); }
        case 6u: { o = p_basket(uv.x, uv.y); }
        case 7u: { o = p_argyle(uv.x, uv.y); }
        case 8u: { o = p_hex(uv.x, uv.y); }
        case 9u: { o = p_scales(uv.x, uv.y); }
        case 10u: { o = p_waves(uv.x, uv.y); }
        case 11u: { o = p_polka(uv.x, uv.y); }
        case 12u: { o = p_tris(uv.x, uv.y); }
        case 13u: { o = p_meander(uv.x, uv.y); }
        case 14u: { o = p_bricks(uv.x, uv.y); }
        case 15u: { o = p_circuit(uv.x, uv.y); }
        case 16u: { o = p_truchet(uv.x, uv.y); }
        case 17u: { o = p_dither(uv.x, uv.y, px); }
        case 18u, 19u: { o = p_scatter(uv.x, uv.y); }
        default: {}
    }
    return vec4<f32>(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
