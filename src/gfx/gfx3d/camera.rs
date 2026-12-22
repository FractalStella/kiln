use glam::camera::rh::{
    proj::directx::{orthographic as ortho, perspective as persp},
    view::look_at_mat4 as look_at,
};
use glam::{Mat4, Vec2, Vec3, Vec4};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewName {
    Persp,
    Top,
    Bottom,
    Front,
    Back,
    Left,
    Right,
}
impl ViewName {
    pub fn label(self) -> &'static str {
        match self {
            ViewName::Persp => "Perspective",
            ViewName::Top => "Top",
            ViewName::Bottom => "Bottom",
            ViewName::Front => "Front",
            ViewName::Back => "Back",
            ViewName::Left => "Left",
            ViewName::Right => "Side",
        }
    }
    pub fn basis(self) -> (Vec3, Vec3) {
        match self {
            ViewName::Persp => (Vec3::Z, Vec3::Y),
            ViewName::Top => (Vec3::Y, -Vec3::Z),
            ViewName::Bottom => (-Vec3::Y, Vec3::Z),
            ViewName::Front => (Vec3::Z, Vec3::Y),
            ViewName::Back => (-Vec3::Z, Vec3::Y),
            ViewName::Right => (Vec3::X, Vec3::Y),
            ViewName::Left => (-Vec3::X, Vec3::Y),
        }
    }
    #[cfg(test)]
    pub fn axis(self) -> usize {
        match self {
            ViewName::Top | ViewName::Bottom => 1,
            ViewName::Front | ViewName::Back => 2,
            ViewName::Left | ViewName::Right => 0,
            _ => 1,
        }
    }
}

#[derive(Clone)]
pub struct Cam {
    pub view: ViewName,
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub ortho: f32,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    pub through: Option<(Mat4, f32)>,
    pub flat: bool,
}
impl Default for Cam {
    fn default() -> Self {
        let (eye, t) = (Vec3::new(7.0, 6.0, 9.0), Vec3::new(0.0, 1.0, 0.0));
        let d = eye - t;
        Cam {
            view: ViewName::Persp,
            target: t,
            yaw: d.x.atan2(d.z),
            pitch: (d.y / d.length()).asin(),
            dist: d.length(),
            ortho: 7.0,
            fov: 60f32.to_radians(),
            near: 0.05,
            far: 1000.0,
            through: None,
            flat: false,
        }
    }
}
impl Cam {
    pub fn orbit_about(target: Vec3, yaw: f32, pitch: f32, dist: f32, fov: f32, near: f32, far: f32) -> Cam {
        Cam { target, yaw, pitch, dist, fov, near, far, ..Cam::default() }
    }
    pub fn from_orbit_array(c: &[f32; 6], fov: f32, ortho: bool) -> Cam {
        Cam { flat: ortho, ..Cam::orbit_about(Vec3::new(c[3], c[4], c[5]), c[0], c[1], c[2], fov, 0.05, 100000.0) }
    }
    pub fn eye(&self) -> Vec3 {
        if self.view == ViewName::Persp {
            self.target + self.dist * Vec3::new(self.pitch.cos() * self.yaw.sin(), self.pitch.sin(), self.pitch.cos() * self.yaw.cos())
        } else {
            self.target + self.view.basis().0 * 500.0
        }
    }
    pub fn forward(&self) -> Vec3 {
        (self.target - self.eye()).normalize_or_zero()
    }
    pub fn view_matrix(&self) -> Mat4 {
        if let Some((v, _)) = self.through {
            return v;
        }
        let up = if self.view == ViewName::Persp { Vec3::Y } else { self.view.basis().1 };
        look_at(self.eye(), self.target, up)
    }
    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        if let Some((_, fov)) = self.through {
            return persp(fov, aspect, 0.05, 1000.0);
        }
        if self.view == ViewName::Persp && !self.flat {
            persp(self.fov, aspect, self.near, self.far)
        } else {
            let h = self.half_height();
            ortho(-h * aspect, h * aspect, -h, h, -2000.0, 2000.0)
        }
    }
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj_matrix(aspect) * self.view_matrix()
    }
    /// Top, Front, Side and their opposites, as opposed to the free view or a scene camera.
    pub fn is_axis_view(&self) -> bool {
        self.view != ViewName::Persp && self.through.is_none()
    }
    pub fn is_ortho(&self) -> bool {
        (self.view != ViewName::Persp || self.flat) && self.through.is_none()
    }
    pub fn half_height(&self) -> f32 {
        if self.view == ViewName::Persp { self.dist * (self.fov * 0.5).tan() } else { self.ortho }
    }
    pub fn free(&mut self) {
        if self.view != ViewName::Persp {
            let d = self.view.basis().0;
            self.yaw = d.x.atan2(d.z);
            self.pitch = d.y.clamp(-1.0, 1.0).asin().clamp(-1.54, 1.54);
            self.view = ViewName::Persp;
        }
    }
    pub fn ray(&self, ndc: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let inv = self.view_proj(aspect).inverse();
        let a = inv * Vec4::new(ndc.x, ndc.y, 0.0, 1.0);
        let b = inv * Vec4::new(ndc.x, ndc.y, 1.0, 1.0);
        let (a, b) = (a.truncate() / a.w, b.truncate() / b.w);
        (a, (b - a).normalize_or_zero())
    }
    pub fn project(&self, p: Vec3, size: Vec2) -> (Vec2, f32, bool) {
        let c = self.view_proj(size.x / size.y) * p.extend(1.0);
        if c.w.abs() < 1e-9 {
            return (Vec2::ZERO, 0.0, false);
        }
        let n = c.truncate() / c.w;
        (Vec2::new((n.x * 0.5 + 0.5) * size.x, (0.5 - n.y * 0.5) * size.y), n.z, c.w > 0.0 && n.z > 0.0 && n.z < 1.0)
    }
    pub fn pixel_scale(&self, p: Vec3, height: f32) -> f32 {
        if self.is_ortho() {
            2.0 * self.half_height() / height
        } else {
            let d = (p - self.eye()).dot(self.forward()).max(0.01);
            let f = if let Some((_, f)) = self.through { f } else { self.fov };
            2.0 * (f * 0.5).tan() * d / height
        }
    }
    pub fn right(&self) -> Vec3 {
        self.forward().cross(if self.view == ViewName::Persp { Vec3::Y } else { self.view.basis().1 }).normalize_or_zero()
    }
    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward()).normalize_or_zero()
    }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        if self.view == ViewName::Persp {
            self.yaw -= dx * 0.006;
            self.pitch = (self.pitch + dy * 0.006).clamp(-1.54, 1.54);
            self.through = None;
        }
    }
    pub fn pan(&mut self, dx: f32, dy: f32, height: f32) {
        let s = self.pixel_scale(self.target, height);
        self.target += (-self.right() * dx + self.up() * dy) * s;
        self.through = None;
    }
    pub fn zoom(&mut self, notches: f32) {
        if !notches.is_finite() {
            return;
        }
        let f = (-notches * 0.0016).exp();
        if self.view == ViewName::Persp {
            self.dist = (self.dist * f).clamp(0.2, 400.0);
        } else {
            self.ortho = (self.ortho * f).clamp(0.2, 400.0);
        }
        self.through = None;
    }
    pub fn set_view(&mut self, v: ViewName) {
        if v != ViewName::Persp && self.view == ViewName::Persp {
            self.ortho = (self.dist * (self.fov * 0.5).tan()).clamp(0.5, 100.0);
        }
        self.view = v;
        self.through = None;
    }
    pub fn frame(&mut self, mn: Vec3, mx: Vec3) {
        let (mn, mx) = if mn.x > mx.x { (Vec3::new(-5.0, 0.0, -5.0), Vec3::new(5.0, 3.0, 5.0)) } else { (mn, mx) };
        self.target = (mn + mx) * 0.5;
        let r = ((mx - mn).length() * 0.6).max(2.0);
        self.dist = (r * 1.8).clamp(0.5, 400.0);
        self.ortho = r.clamp(0.5, 200.0);
        self.through = None;
    }
    pub fn fly(&mut self, d: Vec3) {
        let w = self.right() * d.x + Vec3::Y * d.y + self.forward() * d.z;
        self.target += w;
    }
    pub fn look_through(&mut self, world: Mat4, fov_deg: f32) {
        let (_, q, t) = world.to_scale_rotation_translation();
        let fwd = q * -Vec3::Z;
        let up = q * Vec3::Y;
        self.view = ViewName::Persp;
        self.target = t + fwd * 4.0;
        self.dist = 4.0;
        self.yaw = (-fwd.x).atan2(-fwd.z);
        self.pitch = (-fwd.y).clamp(-1.0, 1.0).asin();
        let _ = up;
        self.through = Some((look_at(t, t + fwd, up), fov_deg.to_radians()));
        self.fov = fov_deg.to_radians();
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pinhole {
    pub eye: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub f: f32,
}
impl Pinhole {
    pub fn look(eye: Vec3, at: Vec3, f: f32, mirror: bool) -> Pinhole {
        let d = eye - at;
        let len = d.length().max(1e-6);
        let cam = Cam::orbit_about(at, d.x.atan2(d.z), (d.y / len).clamp(-1.0, 1.0).asin(), len, 2.0 * (1.0 / f).atan(), 0.05, 1000.0);
        let fwd = cam.forward();
        let r = cam.right();
        let r = if r == Vec3::ZERO { Vec3::X } else { r };
        if mirror { Pinhole { eye, fwd, right: -r, up: fwd.cross(-r), f } } else { Pinhole { eye, fwd, right: r, up: r.cross(fwd), f } }
    }
    pub fn orbit(target: Vec3, yaw_deg: f32, pitch_deg: f32, dist: f32, fov_deg: f32, mirror: bool) -> Pinhole {
        let (y, p) = (yaw_deg.to_radians(), pitch_deg.to_radians());
        let eye = target + Vec3::new(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()) * dist;
        Pinhole::look(eye, target, 1.0 / (fov_deg.to_radians() * 0.5).tan(), mirror)
    }
    pub fn view(&self, p: Vec3) -> Vec3 {
        let q = p - self.eye;
        Vec3::new(q.dot(self.right), q.dot(self.up), q.dot(self.fwd))
    }
    pub fn ray(&self, u: f32, v: f32, aspect: f32) -> Vec3 {
        (self.fwd + self.right * ((u * 2.0 - 1.0) * aspect / self.f) - self.up * ((v * 2.0 - 1.0) / self.f)).normalize()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/camera/tests.rs"]
mod tests;
