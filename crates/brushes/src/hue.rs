//! A colour a little off, as the hairs of a real brush are.

/// A colour with its hue, saturation and brightness moved by these amounts.
pub fn hsv_jitter(c: [f32; 3], dh: f32, ds: f32, dv: f32) -> [f32; 3] {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    if dh == 0.0 && ds == 0.0 {
        // Only lighter or darker, as a bristle's hairs are: the same colour, scaled.
        let v = (mx + dv).clamp(0.0, 1.0);
        return if mx > 0.0 { c.map(|c| c * v / mx) } else { [v; 3] };
    }
    let d = mx - mn;
    let mut h = if d < 1e-5 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    let mut s = if mx > 0.0 { d / mx } else { 0.0 };
    let mut v = mx;
    h = (h + dh).rem_euclid(1.0);
    s = (s + ds).clamp(0.0, 1.0);
    v = (v + dv).clamp(0.0, 1.0);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}
