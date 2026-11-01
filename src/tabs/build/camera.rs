//! Editor camera: orbit (perspective) and the six orthographic axis views.
use glam::{Mat4, Vec2, Vec3, Vec4};
use glam::camera::rh::{proj::directx::{orthographic as ortho, perspective as persp}, view::look_at_mat4 as look_at};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewName { Persp, Top, Bottom, Front, Back, Left, Right }
impl ViewName {
    pub fn label(self) -> &'static str { match self { ViewName::Persp => "3D", ViewName::Top => "Top", ViewName::Bottom => "Bottom", ViewName::Front => "Front", ViewName::Back => "Back", ViewName::Left => "Left", ViewName::Right => "Side" } }
    /// Direction from the target towards the camera, and the camera's up vector.
    pub fn basis(self) -> (Vec3, Vec3) {
        match self { ViewName::Persp => (Vec3::Z, Vec3::Y), ViewName::Top => (Vec3::Y, -Vec3::Z), ViewName::Bottom => (-Vec3::Y, Vec3::Z), ViewName::Front => (Vec3::Z, Vec3::Y),
            ViewName::Back => (-Vec3::Z, Vec3::Y), ViewName::Right => (Vec3::X, Vec3::Y), ViewName::Left => (-Vec3::X, Vec3::Y) }
    }
    /// Index (0=x,1=y,2=z) of the axis the view looks along.
    #[cfg(test)] pub fn axis(self) -> usize { match self { ViewName::Top | ViewName::Bottom => 1, ViewName::Front | ViewName::Back => 2, ViewName::Left | ViewName::Right => 0, _ => 1 } }
}

#[derive(Clone)]
pub struct Cam {
    pub view: ViewName, pub target: Vec3, pub yaw: f32, pub pitch: f32, pub dist: f32,
    /// Half-height of the orthographic view in metres.
    pub ortho: f32, pub fov: f32, pub near: f32, pub far: f32,
    /// When set, the editor looks through a scene camera: (view-from-world matrix override, projection override).
    pub through: Option<(Mat4, f32)>,
}
impl Default for Cam {
    fn default() -> Self {
        let (eye, t) = (Vec3::new(7.0, 6.0, 9.0), Vec3::new(0.0, 1.0, 0.0)); let d = eye - t;
        Cam { view: ViewName::Persp, target: t, yaw: d.x.atan2(d.z), pitch: (d.y / d.length()).asin(), dist: d.length(), ortho: 7.0, fov: 60f32.to_radians(), near: 0.05, far: 1000.0, through: None }
    }
}
impl Cam {
    pub fn eye(&self) -> Vec3 {
        if self.view == ViewName::Persp { self.target + self.dist * Vec3::new(self.pitch.cos() * self.yaw.sin(), self.pitch.sin(), self.pitch.cos() * self.yaw.cos()) }
        else { self.target + self.view.basis().0 * 500.0 }
    }
    pub fn forward(&self) -> Vec3 { (self.target - self.eye()).normalize_or_zero() }
    pub fn view_matrix(&self) -> Mat4 {
        if let Some((v, _)) = self.through { return v; }
        let up = if self.view == ViewName::Persp { Vec3::Y } else { self.view.basis().1 }; look_at(self.eye(), self.target, up)
    }
    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        if let Some((_, fov)) = self.through { return persp(fov, aspect, 0.05, 1000.0); }
        if self.view == ViewName::Persp { persp(self.fov, aspect, self.near, self.far) }
        else { let h = self.ortho; ortho(-h * aspect, h * aspect, -h, h, -2000.0, 2000.0) }
    }
    pub fn view_proj(&self, aspect: f32) -> Mat4 { self.proj_matrix(aspect) * self.view_matrix() }
    pub fn is_ortho(&self) -> bool { self.view != ViewName::Persp && self.through.is_none() }
    /// World ray through normalised device coords (x right, y up, both -1..1).
    pub fn ray(&self, ndc: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let inv = self.view_proj(aspect).inverse();
        let a = inv * Vec4::new(ndc.x, ndc.y, 0.0, 1.0); let b = inv * Vec4::new(ndc.x, ndc.y, 1.0, 1.0);
        let (a, b) = (a.truncate() / a.w, b.truncate() / b.w); (a, (b - a).normalize_or_zero())
    }
    /// Project a world point to pixels inside a viewport of `size` (origin top-left). `ok` = in front of the camera.
    pub fn project(&self, p: Vec3, size: Vec2) -> (Vec2, f32, bool) {
        let c = self.view_proj(size.x / size.y) * p.extend(1.0);
        if c.w.abs() < 1e-9 { return (Vec2::ZERO, 0.0, false); }
        let n = c.truncate() / c.w; (Vec2::new((n.x * 0.5 + 0.5) * size.x, (0.5 - n.y * 0.5) * size.y), n.z, c.w > 0.0 && n.z > 0.0 && n.z < 1.0)
    }
    /// World units per screen pixel at distance of `p` (used to keep gizmos a constant on-screen size).
    pub fn pixel_scale(&self, p: Vec3, height: f32) -> f32 {
        if self.is_ortho() { 2.0 * self.ortho / height } else { let d = (p - self.eye()).dot(self.forward()).max(0.01); let f = if let Some((_, f)) = self.through { f } else { self.fov }; 2.0 * (f * 0.5).tan() * d / height }
    }
    pub fn right(&self) -> Vec3 { self.forward().cross(if self.view == ViewName::Persp { Vec3::Y } else { self.view.basis().1 }).normalize_or_zero() }
    pub fn up(&self) -> Vec3 { self.right().cross(self.forward()).normalize_or_zero() }
    pub fn orbit(&mut self, dx: f32, dy: f32) { if self.view == ViewName::Persp { self.yaw -= dx * 0.006; self.pitch = (self.pitch + dy * 0.006).clamp(-1.54, 1.54); self.through = None; } }
    pub fn pan(&mut self, dx: f32, dy: f32, height: f32) { let s = self.pixel_scale(self.target, height); self.target += (-self.right() * dx + self.up() * dy) * s; self.through = None; }
    pub fn zoom(&mut self, notches: f32) {
        let f = (-notches * 0.0016).exp();
        if self.view == ViewName::Persp { self.dist = (self.dist * f).clamp(0.2, 400.0); } else { self.ortho = (self.ortho * f).clamp(0.2, 400.0); } self.through = None;
    }
    pub fn set_view(&mut self, v: ViewName) { if v != ViewName::Persp && self.view == ViewName::Persp { self.ortho = (self.dist * (self.fov * 0.5).tan()).clamp(0.5, 100.0); } self.view = v; self.through = None; }
    /// Frame a world box.
    pub fn frame(&mut self, mn: Vec3, mx: Vec3) {
        let (mn, mx) = if mn.x > mx.x { (Vec3::new(-5.0, 0.0, -5.0), Vec3::new(5.0, 3.0, 5.0)) } else { (mn, mx) };
        self.target = (mn + mx) * 0.5; let r = ((mx - mn).length() * 0.6).max(2.0); self.dist = (r * 1.8).clamp(0.5, 400.0); self.ortho = r.clamp(0.5, 200.0); self.through = None;
    }
    /// Move the eye (fly mode): `d` in camera space (x right, y up, z forward).
    pub fn fly(&mut self, d: Vec3) { let w = self.right() * d.x + Vec3::Y * d.y + self.forward() * d.z; self.target += w; }
    pub fn look_through(&mut self, world: Mat4, fov_deg: f32) {
        let (_, q, t) = world.to_scale_rotation_translation(); let fwd = q * -Vec3::Z; let up = q * Vec3::Y;
        self.view = ViewName::Persp; self.target = t + fwd * 4.0; self.dist = 4.0;
        self.yaw = (-fwd.x).atan2(-fwd.z); self.pitch = (-fwd.y).clamp(-1.0, 1.0).asin(); let _ = up;
        self.through = Some((look_at(t, t + fwd, up), fov_deg.to_radians())); self.fov = fov_deg.to_radians();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn project_ray_roundtrip() {
        let c = Cam::default(); let size = Vec2::new(800.0, 600.0); let p = Vec3::new(1.0, 2.0, -1.0);
        let (s, _, ok) = c.project(p, size); assert!(ok);
        let ndc = Vec2::new(s.x / size.x * 2.0 - 1.0, 1.0 - s.y / size.y * 2.0); let (o, d) = c.ray(ndc, size.x / size.y);
        let t = (p - o).dot(d); assert!((o + d * t - p).length() < 1e-3);
    }
    #[test] fn ortho_ray_is_axis_aligned() { let mut c = Cam::default(); c.set_view(ViewName::Top); let (_, d) = c.ray(Vec2::new(0.3, -0.2), 1.5); assert!((d - Vec3::NEG_Y).length() < 1e-4); }
}
