use super::vpaint::Blend;
use glam::{Vec2, Vec3};

#[derive(Clone, Copy)]
pub struct Tri { pub uv: [Vec2; 3], pub at: [Vec3; 3] }

pub struct Canvas<'a> { pub w: u32, pub h: u32, pub px: &'a mut [u8] }

impl Canvas<'_> {
    pub fn texels(&self, tri: &Tri, mut visit: impl FnMut(usize, Vec3)) {
        let size = Vec2::new(self.w as f32, self.h as f32);
        let p = tri.uv.map(|u| Vec2::new(u.x, 1.0 - u.y) * size);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]); if area.abs() < 1e-6 { return; }
        let lo = p[0].min(p[1]).min(p[2]).floor(); let hi = p[0].max(p[1]).max(p[2]).ceil();
        let (x0, y0) = (lo.x.max(0.0) as u32, lo.y.max(0.0) as u32);
        let (x1, y1) = ((hi.x.max(0.0) as u32).min(self.w), (hi.y.max(0.0) as u32).min(self.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let b = (c - p[0]).perp_dot(p[2] - p[0]) / area; let g = (p[1] - p[0]).perp_dot(c - p[0]) / area; let a = 1.0 - b - g;
                let slack = -0.02;
                if a < slack || b < slack || g < slack { continue; }
                visit((y * self.w + x) as usize * 4, tri.at[0] * a + tri.at[1] * b + tri.at[2] * g);
            }
        }
    }
    pub fn read(&self, i: usize) -> [f32; 3] { [0, 1, 2].map(|k| f32::from(self.px[i + k]) / 255.0) }
    pub fn lay(&mut self, i: usize, blend: Blend, colour: [f32; 3], amount: f32) {
        if amount <= 0.0 { return; }
        let amount = amount.min(1.0);
        let under = self.read(i); let was = f32::from(self.px[i + 3]) / 255.0;
        let mixed = blend.apply(under, colour, 1.0);
        let out = amount + was * (1.0 - amount); if out <= 0.0 { return; }
        for k in 0..3 { self.px[i + k] = (((mixed[k] * amount + under[k] * was * (1.0 - amount)) / out).clamp(0.0, 1.0) * 255.0).round() as u8; }
        self.px[i + 3] = (out * 255.0).round() as u8;
    }
}

pub fn gradient(canvas: &mut Canvas, tris: &[Tri], blend: Blend, ends: ([f32; 3], [f32; 3]), strength: f32, along: impl Fn(Vec3) -> f32) {
    for tri in tris {
        let mut spots = vec![]; canvas.texels(tri, |i, p| spots.push((i, p)));
        for (i, p) in spots { let t = along(p).clamp(0.0, 1.0); canvas.lay(i, blend, [0, 1, 2].map(|k| ends.0[k] + (ends.1[k] - ends.0[k]) * t), strength); }
    }
}

pub struct Stencil<'a> { pub w: u32, pub h: u32, pub px: &'a [u8] }
impl Stencil<'_> {
    pub fn at(&self, u: f32, v: f32) -> Option<[f32; 4]> {
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) || self.w == 0 || self.h == 0 { return None; }
        let (x, y) = (((u * self.w as f32) as u32).min(self.w - 1), ((v * self.h as f32) as u32).min(self.h - 1));
        let i = ((y * self.w + x) * 4) as usize;
        Some([0, 1, 2, 3].map(|k| f32::from(self.px.get(i + k).copied().unwrap_or(0)) / 255.0))
    }
}

pub fn brush(canvas: &mut Canvas, tris: &[Tri], centre: Vec3, radius: f32, strength: f32, colour_at: impl Fn(Vec3, usize) -> Option<([f32; 3], f32)>, blend: Blend, done: &mut std::collections::HashMap<usize, f32>) -> usize {
    let mut touched = 0;
    for tri in tris {
        let mid = (tri.at[0] + tri.at[1] + tri.at[2]) / 3.0; let reach = tri.at.iter().map(|p| p.distance(mid)).fold(0.0, f32::max);
        if mid.distance(centre) > radius + reach { continue; }
        let mut spots = vec![]; canvas.texels(tri, |i, p| { if p.distance(centre) < radius { spots.push((i, p)); } });
        for (i, p) in spots {
            let t = 1.0 - p.distance(centre) / radius.max(1e-6); let soft = (t * 2.0).min(1.0);
            let Some((colour, cover)) = colour_at(p, i) else { continue };
            let want = soft * strength * cover; let had = done.get(&i).copied().unwrap_or(0.0);
            if want <= had { continue; }
            let step = (want - had) / (1.0 - had).max(1e-3);
            canvas.lay(i, blend, colour, step); done.insert(i, want); touched += 1;
        }
    }
    touched
}

pub fn bleed(canvas: &mut Canvas, painted: &std::collections::HashMap<usize, f32>, covered: &[bool]) {
    let (w, h) = (canvas.w as usize, canvas.h as usize);
    let mut writes = vec![];
    for &i in painted.keys() {
        let p = i / 4; let (x, y) = (p % w, p / w);
        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy); if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { continue; }
            let n = ny as usize * w + nx as usize;
            if !covered.get(n).copied().unwrap_or(true) { writes.push((n * 4, i)); }
        }
    }
    writes.sort_unstable();
    for (to, from) in writes { let c: [u8; 4] = [canvas.px[from], canvas.px[from + 1], canvas.px[from + 2], canvas.px[from + 3]]; canvas.px[to..to + 4].copy_from_slice(&c); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square() -> Vec<Tri> {
        let uv = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let at = uv.map(|u| Vec3::new(u.x * 2.0, u.y * 2.0, 0.0));
        vec![Tri { uv: [uv[0], uv[1], uv[2]], at: [at[0], at[1], at[2]] }, Tri { uv: [uv[0], uv[2], uv[3]], at: [at[0], at[2], at[3]] }]
    }
    #[test] fn a_gradient_runs_across_the_surface_and_v_points_up() {
        let mut px = vec![0u8; 16 * 16 * 4]; for p in px.chunks_exact_mut(4) { p[3] = 255; }
        let mut c = Canvas { w: 16, h: 16, px: &mut px };
        gradient(&mut c, &square(), Blend::Mix, ([0.0; 3], [1.0; 3]), 1.0, |p| p.y / 2.0);
        assert!(c.px[0] > 230, "the top row of the picture is the top of the surface: {}", c.px[0]); assert!(c.px[15 * 16 * 4] < 25);
    }
    #[test] fn a_brush_builds_up_to_its_strength_and_no_further() {
        let mut px = vec![0u8; 16 * 16 * 4]; for p in px.chunks_exact_mut(4) { p[3] = 255; }
        let mut c = Canvas { w: 16, h: 16, px: &mut px }; let mut done = Default::default();
        for _ in 0..5 { brush(&mut c, &square(), Vec3::new(1.0, 1.0, 0.0), 0.6, 0.5, |_, _| Some(([1.0; 3], 1.0)), Blend::Mix, &mut done); }
        let middle = (8 * 16 + 8) * 4; assert!((i32::from(c.px[middle]) - 128).abs() <= 2, "{}", c.px[middle]); assert_eq!(c.px[0], 0);
        let s = Stencil { w: 2, h: 1, px: &[255, 0, 0, 255, 0, 0, 0, 0] }; assert_eq!(s.at(0.2, 0.5), Some([1.0, 0.0, 0.0, 1.0])); assert_eq!(s.at(1.2, 0.5), None);
    }
}
