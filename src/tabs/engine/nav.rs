use glam::Vec3;
use std::time::Instant;

pub const PITCH_LIMIT: f32 = 1.55;
pub const MIN_DISTANCE: f32 = 0.5;
pub const MAX_DISTANCE: f32 = 2000.0;

pub type Cam3 = [f32; 6];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guide {
    pub vertical: bool,
    pub at: f32,
}

#[derive(Clone, PartialEq)]
pub struct HostView {
    pub ortho: bool,
    pub shade: u8,
    pub grid: bool,
    pub gizmos: bool,
    pub scene_env: bool,
    pub look: String,
    pub sun: [f32; 3],
    pub quad: bool,
    pub tool: bool,
    pub quad_view: u8,
    pub persp_saved: [f32; 6],
    pub two: bool,
    pub two_view: u8,
    pub side_shade: [u8; 4],
    pub side_helpers: [bool; 4],
    pub cinematic: bool,
    pub pip: String,
}

pub struct Nav {
    pub fly_speed: f32,
    pub speed_toast: Option<Instant>,
    pub ortho: bool,
    pub shade: u8,
    pub grid: bool,
    pub gizmos: bool,
    pub scene_env: bool,
    pub sun: [f32; 3],
    pub quad: bool,
    pub tool: bool,
    pub quad_view: u8,
    pub persp_saved: [f32; 6],
    pub persp_ortho: bool,
    pub two: bool,
    pub two_view: u8,
    pub side_shade: [u8; 4],
    pub side_helpers: [bool; 4],
    pub cinematic: bool,
    pub preview: bool,
    pub show_origin: bool,
    pub show_frame: bool,
    pub rulers: bool,
    pub look_through: String,
    pub bookmarks: Vec<(String, Cam3)>,
    pub guides: Vec<Guide>,
    pub drawing_guide: Option<Guide>,
    pub sent: Option<HostView>,
    pub busy_since: Instant,
    pub velocity: [f32; 3],
    pub inertia: bool,
}

impl Default for Nav {
    fn default() -> Self {
        Nav {
            fly_speed: 1.0,
            speed_toast: None,
            ortho: false,
            shade: 0,
            grid: true,
            gizmos: true,
            scene_env: false,
            sun: [-0.9, 0.6, 1.0],
            quad: false,
            tool: true,
            quad_view: 0,
            persp_saved: [0.6, 0.5, 8.0, 0.0, 0.0, 0.0],
            persp_ortho: false,
            two: false,
            two_view: 1,
            side_shade: [0; 4],
            side_helpers: [true; 4],
            cinematic: false,
            preview: true,
            show_origin: true,
            show_frame: true,
            rulers: true,
            look_through: String::new(),
            bookmarks: Vec::new(),
            guides: Vec::new(),
            drawing_guide: None,
            sent: None,
            busy_since: Instant::now(),
            velocity: [0.0, 0.0, 0.0],
            inertia: true,
        }
    }
}

impl Nav {
    pub fn wanted(&self) -> HostView {
        HostView {
            ortho: self.ortho,
            shade: self.shade,
            grid: self.grid,
            gizmos: self.gizmos,
            scene_env: self.scene_env,
            look: self.look_through.clone(),
            sun: self.sun,
            quad: self.quad,
            tool: self.tool,
            quad_view: self.quad_view,
            persp_saved: self.persp_saved,
            two: self.two,
            two_view: self.two_view,
            side_shade: self.side_shade,
            side_helpers: self.side_helpers,
            cinematic: self.cinematic,
            pip: String::new(),
        }
    }

    pub fn touch(&mut self) {
        self.busy_since = Instant::now();
    }

    pub fn is_busy(&self) -> bool {
        self.busy_since.elapsed().as_millis() < 500
    }

    pub fn change_speed(&mut self, wheel: f32) {
        let factor: f32 = if wheel > 0.0 { 1.15 } else { 1.0 / 1.15 };
        self.fly_speed = (self.fly_speed * factor).clamp(0.05, 40.0);
        self.speed_toast = Some(Instant::now());
    }
}

pub const SHADING_NAMES: [&str; 22] = ["Shaded", "Unlit", "Wireframe", "Normals", "Overdraw", "Lighting only", "Shadow atlas", "Directional shadow atlas", "Shadow cascade splits", "Ambient occlusion (SSAO)", "Indirect light (SSIL)", "Scene luminance", "Decal atlas", "Global illumination (SDFGI)", "SDFGI probes", "GI buffer", "Motion vectors", "Internal buffer", "Disable mesh LOD", "Omni light clusters", "Spot light clusters", "Occluders"];
pub const BASIC_SHADING: usize = 5;

pub fn direction(c: &Cam3) -> Vec3 {
    let (yaw, pitch) = (c[0], c[1]);
    Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
}

pub fn target(c: &Cam3) -> Vec3 {
    Vec3::new(c[3], c[4], c[5])
}

pub fn eye(c: &Cam3) -> Vec3 {
    target(c) + direction(c) * c[2]
}

pub fn forward(c: &Cam3) -> Vec3 {
    -direction(c)
}

pub fn right(c: &Cam3) -> Vec3 {
    forward(c).cross(Vec3::Y).normalize_or_zero()
}

pub fn up(c: &Cam3) -> Vec3 {
    right(c).cross(forward(c)).normalize_or_zero()
}

fn set_target(c: &mut Cam3, t: Vec3) {
    c[3] = t.x;
    c[4] = t.y;
    c[5] = t.z;
}

pub fn orbit(c: &mut Cam3, dx: f32, dy: f32) {
    c[0] -= dx * 0.008;
    c[1] = (c[1] + dy * 0.008).clamp(-PITCH_LIMIT, PITCH_LIMIT);
}

pub fn look(c: &mut Cam3, dx: f32, dy: f32) {
    let old_eye: Vec3 = eye(c);
    c[0] -= dx * 0.005;
    c[1] = (c[1] + dy * 0.005).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    let t: Vec3 = old_eye - direction(c) * c[2];
    set_target(c, t);
}

pub fn pan(c: &mut Cam3, dx: f32, dy: f32) {
    let scale: f32 = c[2] * 0.0016;
    let t: Vec3 = target(c) + (-right(c) * dx + up(c) * dy) * scale;
    set_target(c, t);
}

pub fn dolly(c: &mut Cam3, scroll: f32) {
    let travel: f32 = c[2] * scroll * 0.002;
    let next: f32 = c[2] - travel;
    if next >= MIN_DISTANCE {
        c[2] = next.min(MAX_DISTANCE);
        return;
    }
    let new_eye: Vec3 = eye(c) + forward(c) * travel;
    c[2] = MIN_DISTANCE;
    let t: Vec3 = new_eye + forward(c) * MIN_DISTANCE;
    set_target(c, t);
}

pub fn zoom_drag(c: &mut Cam3, dy: f32) {
    dolly(c, -dy * 1.5);
}

pub fn fly_speed_base(c: &Cam3) -> f32 {
    (c[2] * 0.9).max(2.0)
}

pub fn fly(c: &mut Cam3, dt: f32, forward_axis: f32, right_axis: f32, up_axis: f32, speed: f32) {
    let step: f32 = fly_speed_base(c) * speed * dt;
    let motion: Vec3 = forward(c) * forward_axis * step + right(c) * right_axis * step + Vec3::Y * up_axis * step;
    let t: Vec3 = target(c) + motion;
    set_target(c, t);
}

pub fn look_along(c: &mut Cam3, axis: Vec3) {
    let unit: Vec3 = axis.normalize_or_zero();
    if unit == Vec3::ZERO {
        return;
    }
    c[0] = unit.x.atan2(unit.z);
    c[1] = unit.y.clamp(-1.0, 1.0).asin().clamp(-PITCH_LIMIT, PITCH_LIMIT);
}

pub fn project_axis(c: &Cam3, axis: Vec3) -> (f32, f32, f32) {
    let r: Vec3 = right(c);
    let u: Vec3 = up(c);
    let depth: f32 = axis.dot(forward(c));
    (axis.dot(r), -axis.dot(u), depth)
}

pub const FIELD_OF_VIEW_DEGREES: f32 = 75.0;

pub fn ground_point(c: &Cam3, view_x: f32, view_y: f32, width: f32, height: f32, ortho: bool, ground_y: f32) -> Vec3 {
    let ndc_x: f32 = (view_x / width.max(1.0)) * 2.0 - 1.0;
    let ndc_y: f32 = 1.0 - (view_y / height.max(1.0)) * 2.0;
    let aspect: f32 = width.max(1.0) / height.max(1.0);
    let (origin, direction): (Vec3, Vec3) = if ortho {
        let half_height: f32 = c[2] * 1.53 * 0.5;
        (eye(c) + right(c) * ndc_x * aspect * half_height + up(c) * ndc_y * half_height, forward(c))
    } else {
        let tan_half: f32 = (FIELD_OF_VIEW_DEGREES.to_radians() * 0.5).tan();
        (eye(c), (right(c) * ndc_x * aspect * tan_half + up(c) * ndc_y * tan_half + forward(c)).normalize_or_zero())
    };
    if direction.y.abs() > 1e-4 {
        let t: f32 = (ground_y - origin.y) / direction.y;
        if t > 0.0 && t < 5000.0 {
            return origin + direction * t;
        }
    }
    origin + direction * c[2]
}

pub struct Mapper {
    pub origin_x: f32,
    pub origin_y: f32,
    pub k: f32,
    pub zoom: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl Mapper {
    pub fn to_screen(&self, wx: f32, wy: f32) -> (f32, f32) {
        (self.origin_x + (wx * self.zoom + self.offset_x) * self.k, self.origin_y + (wy * self.zoom + self.offset_y) * self.k)
    }

    pub fn to_world(&self, sx: f32, sy: f32) -> (f32, f32) {
        (((sx - self.origin_x) / self.k - self.offset_x) / self.zoom, ((sy - self.origin_y) / self.k - self.offset_y) / self.zoom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Cam3 {
        [0.6, 0.5, 8.0, 1.0, 2.0, 3.0]
    }

    #[test]
    fn freelook_keeps_the_eye_still() {
        let mut c: Cam3 = cam();
        let before: Vec3 = eye(&c);
        look(&mut c, 120.0, -40.0);
        assert!((eye(&c) - before).length() < 1e-4);
        assert!((c[0] - 0.6).abs() > 0.1);
    }

    #[test]
    fn orbit_keeps_the_target_still() {
        let mut c: Cam3 = cam();
        let before: Vec3 = target(&c);
        orbit(&mut c, 80.0, 30.0);
        assert!((target(&c) - before).length() < 1e-6);
    }

    #[test]
    fn dolly_passes_through_the_pivot() {
        let mut c: Cam3 = cam();
        let start: Vec3 = eye(&c);
        for _ in 0..400 {
            dolly(&mut c, 30.0);
        }
        assert!((c[2] - MIN_DISTANCE).abs() < 1e-3);
        assert!((eye(&c) - start).dot(forward(&c)) > 8.0);
    }

    #[test]
    fn dolly_out_grows_the_distance() {
        let mut c: Cam3 = cam();
        dolly(&mut c, -50.0);
        assert!(c[2] > 8.0);
    }

    #[test]
    fn fly_forward_moves_along_the_view() {
        let mut c: Cam3 = cam();
        let start: Vec3 = eye(&c);
        fly(&mut c, 0.5, 1.0, 0.0, 0.0, 1.0);
        let moved: Vec3 = eye(&c) - start;
        assert!(moved.normalize().dot(forward(&c)) > 0.999);
        assert!(moved.length() > 1.0);
    }

    #[test]
    fn fly_right_and_up_are_perpendicular_to_the_view() {
        let mut c: Cam3 = cam();
        let start: Vec3 = eye(&c);
        fly(&mut c, 0.5, 0.0, 1.0, 0.0, 1.0);
        let moved: Vec3 = eye(&c) - start;
        assert!(moved.dot(forward(&c)).abs() < 1e-3);
        fly(&mut c, 0.5, 0.0, 0.0, 1.0, 1.0);
        assert!((eye(&c) - start - moved).y > 0.5);
    }

    #[test]
    fn views_look_along_the_axes() {
        let mut c: Cam3 = cam();
        look_along(&mut c, Vec3::Z);
        assert!((direction(&c) - Vec3::Z).length() < 1e-5);
        look_along(&mut c, Vec3::X);
        assert!((direction(&c) - Vec3::X).length() < 1e-5);
        look_along(&mut c, Vec3::Y);
        assert!(direction(&c).y > 0.99);
    }

    #[test]
    fn projected_axes_match_the_view_basis() {
        let mut c: Cam3 = cam();
        look_along(&mut c, Vec3::Z);
        let (x, y, depth) = project_axis(&c, Vec3::X);
        assert!(x > 0.99 && y.abs() < 1e-3 && depth.abs() < 1e-3);
        let (_, up_y, _) = project_axis(&c, Vec3::Y);
        assert!(up_y < -0.99);
    }

    #[test]
    fn the_view_centre_hits_the_ground_under_the_target() {
        let mut c: Cam3 = [0.0, 1.0, 10.0, 3.0, 0.0, -2.0];
        let hit: Vec3 = ground_point(&c, 500.0, 300.0, 1000.0, 600.0, false, 0.0);
        assert!((hit - Vec3::new(3.0, 0.0, -2.0)).length() < 1e-3);
        c[1] = 0.6;
        let left: Vec3 = ground_point(&c, 100.0, 300.0, 1000.0, 600.0, false, 0.0);
        let right_side: Vec3 = ground_point(&c, 900.0, 300.0, 1000.0, 600.0, false, 0.0);
        assert!(right_side.x > left.x);
        let ortho_hit: Vec3 = ground_point(&c, 500.0, 300.0, 1000.0, 600.0, true, 0.0);
        assert!(ortho_hit.y.abs() < 1e-3);
    }

    #[test]
    fn mapper_round_trips() {
        let m: Mapper = Mapper { origin_x: 100.0, origin_y: 50.0, k: 0.8, zoom: 2.0, offset_x: 30.0, offset_y: -10.0 };
        let (sx, sy) = m.to_screen(12.5, -7.0);
        let (wx, wy) = m.to_world(sx, sy);
        assert!((wx - 12.5).abs() < 1e-4 && (wy + 7.0).abs() < 1e-4);
    }

    #[test]
    fn speed_wheel_scales_and_clamps() {
        let mut n: Nav = Nav::default();
        n.change_speed(1.0);
        assert!(n.fly_speed > 1.0 && n.speed_toast.is_some());
        for _ in 0..200 {
            n.change_speed(-1.0);
        }
        assert!((n.fly_speed - 0.05).abs() < 1e-6);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Affine {
    pub fn from_slice(values: &[f32]) -> Option<Affine> {
        if values.len() != 6 {
            return None;
        }
        Some(Affine { a: values[0], b: values[1], c: values[2], d: values[3], tx: values[4], ty: values[5] })
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.tx, self.b * x + self.d * y + self.ty)
    }

    pub fn inverse(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let det: f32 = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-9 {
            return None;
        }
        let (dx, dy): (f32, f32) = (x - self.tx, y - self.ty);
        Some(((self.d * dx - self.c * dy) / det, (-self.b * dx + self.a * dy) / det))
    }
}

pub fn drag_for(style: super::settings::NavStyle, primary: bool, secondary: bool, middle: bool, alt: bool, shift: bool, ctrl: bool, is3d: bool) -> Option<super::view::Drag> {
    use super::settings::NavStyle;
    use super::view::Drag;
    if !is3d {
        if secondary || middle || (primary && alt) {
            return Some(Drag::Pan);
        }
        return None;
    }
    if secondary && alt {
        return Some(Drag::ZoomDrag);
    }
    if secondary {
        return Some(Drag::Look);
    }
    match style {
        NavStyle::Unity => {
            if primary && alt {
                Some(Drag::Orbit)
            } else if middle {
                Some(Drag::PanScene)
            } else {
                None
            }
        }
        NavStyle::Godot => {
            if middle && shift {
                Some(Drag::PanScene)
            } else if middle || (primary && alt) {
                Some(Drag::Orbit)
            } else {
                None
            }
        }
        NavStyle::Blender => {
            if middle && ctrl {
                Some(Drag::ZoomDrag)
            } else if middle && shift {
                Some(Drag::PanScene)
            } else if middle {
                Some(Drag::Orbit)
            } else {
                None
            }
        }
    }
}

pub fn nearest_edge(points: &[(f32, f32)], at: (f32, f32), closed: bool) -> Option<(usize, f32, (f32, f32))> {
    let count: usize = points.len();
    if count < 2 {
        return None;
    }
    let segments: usize = if closed { count } else { count - 1 };
    let mut best: Option<(usize, f32, (f32, f32))> = None;
    for index in 0..segments {
        let (a, b): ((f32, f32), (f32, f32)) = (points[index], points[(index + 1) % count]);
        let (abx, aby): (f32, f32) = (b.0 - a.0, b.1 - a.1);
        let length_sq: f32 = abx * abx + aby * aby;
        let t: f32 = if length_sq < 1e-9 { 0.0 } else { (((at.0 - a.0) * abx + (at.1 - a.1) * aby) / length_sq).clamp(0.0, 1.0) };
        let foot: (f32, f32) = (a.0 + abx * t, a.1 + aby * t);
        let distance: f32 = ((at.0 - foot.0).powi(2) + (at.1 - foot.1).powi(2)).sqrt();
        if best.is_none_or(|current| distance < current.1) {
            best = Some((index + 1, distance, foot));
        }
    }
    best
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use super::super::settings::NavStyle;
    use super::super::view::Drag;

    #[test]
    fn affine_round_trips() {
        let m: Affine = Affine::from_slice(&[2.0, 0.0, 0.0, 2.0, 10.0, 20.0]).unwrap();
        let (x, y): (f32, f32) = m.apply(3.0, 4.0);
        assert_eq!((x, y), (16.0, 28.0));
        let (px, py): (f32, f32) = m.inverse(x, y).unwrap();
        assert!((px - 3.0).abs() < 1e-5 && (py - 4.0).abs() < 1e-5);
        assert!(Affine::from_slice(&[1.0, 2.0]).is_none());
    }

    #[test]
    fn navigation_styles_map_the_mouse() {
        assert!(drag_for(NavStyle::Unity, true, false, false, true, false, false, true) == Some(Drag::Orbit));
        assert!(drag_for(NavStyle::Unity, false, false, true, false, false, false, true) == Some(Drag::PanScene));
        assert!(drag_for(NavStyle::Godot, false, false, true, false, false, false, true) == Some(Drag::Orbit));
        assert!(drag_for(NavStyle::Godot, false, false, true, false, true, false, true) == Some(Drag::PanScene));
        assert!(drag_for(NavStyle::Blender, false, false, true, false, false, true, true) == Some(Drag::ZoomDrag));
        assert!(drag_for(NavStyle::Unity, false, true, false, false, false, false, true) == Some(Drag::Look));
        assert!(drag_for(NavStyle::Unity, false, true, false, true, false, false, true) == Some(Drag::ZoomDrag));
        assert!(drag_for(NavStyle::Unity, true, false, false, false, false, false, true).is_none());
        assert!(drag_for(NavStyle::Godot, false, true, false, false, false, false, false) == Some(Drag::Pan));
    }

    #[test]
    fn the_nearest_edge_wins() {
        let square: Vec<(f32, f32)> = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let (insert_at, distance, foot): (usize, f32, (f32, f32)) = nearest_edge(&square, (5.0, 1.0), true).unwrap();
        assert_eq!(insert_at, 1);
        assert!((distance - 1.0).abs() < 1e-5 && foot == (5.0, 0.0));
        let (last, _, _): (usize, f32, (f32, f32)) = nearest_edge(&square, (-1.0, 5.0), true).unwrap();
        assert_eq!(last, 4);
        assert!(nearest_edge(&square[..1], (0.0, 0.0), true).is_none());
    }
}
