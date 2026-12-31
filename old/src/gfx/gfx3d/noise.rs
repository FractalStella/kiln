//! Soft random hills, the same for the same place and seed.
use super::transform::noise;
use glam::Vec3;

fn value_noise(p: Vec3, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let s = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let corner = |x: i32, y: i32, z: i32| {
        let h = ((cell.x as i32 + x).wrapping_mul(73856093)
            ^ (cell.y as i32 + y).wrapping_mul(19349663)
            ^ (cell.z as i32 + z).wrapping_mul(83492791)) as u32;
        noise(seed, h, 1)
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(lerp(corner(0, 0, 0), corner(1, 0, 0), s.x), lerp(corner(0, 1, 0), corner(1, 1, 0), s.x), s.y),
        lerp(lerp(corner(0, 0, 1), corner(1, 0, 1), s.x), lerp(corner(0, 1, 1), corner(1, 1, 1), s.x), s.y),
        s.z,
    )
}
/// Several layers of it, each half as large and half as strong. `detail`: how many.
pub fn fractal_noise(p: Vec3, detail: u32, seed: u32) -> f32 {
    let (mut sum, mut weight, mut scale) = (0.0, 0.0, 1.0);
    for o in 0..detail.clamp(1, 8) {
        let w = 0.5f32.powi(o as i32);
        sum += value_noise(p * scale, seed + o) * w;
        weight += w;
        scale *= 2.0;
    }
    sum / weight
}
