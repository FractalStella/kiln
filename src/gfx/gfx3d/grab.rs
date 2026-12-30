//! Moving, turning and scaling with the mouse, with an axis to keep to and numbers to type: what G, R and S start, and
//! what a drag on a handle does. It says how far things go, not what goes.
use super::{
    GizmoMode,
    camera::Cam,
    gizmo::{self, AXIS_NAMES, GView, Handle},
    pick::Ray,
    transform::{push_operator, type_number, typed_value},
};
use eframe::egui::Key;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

/// Nearer to the middle than this, in points, the mouse says nothing about a size or an angle.
const NEAREST: f32 = 4.0;
/// How much slower things go while Shift is held.
const FINE: f32 = 0.1;

/// A view of `size` points that shows what the camera sees.
#[derive(Clone, Copy)]
pub struct Eye<'a> {
    pub cam: &'a Cam,
    pub size: Vec2,
}
impl Eye<'_> {
    /// What lies under a place in the view, from its top left.
    pub fn ray(&self, at: Vec2) -> Ray {
        let share = at / self.size;
        self.cam.ray(Vec2::new(share.x * 2.0 - 1.0, 1.0 - share.y * 2.0), self.size.x / self.size.y)
    }
    /// Where something is seen, or None when it lies behind the eye.
    pub fn place_of(&self, p: Vec3) -> Option<Vec2> {
        let (at, _, seen) = self.cam.project(p, self.size);
        seen.then_some(at)
    }
}

/// Three axes at right angles.
pub type Axes = [Vec3; 3];
pub const WORLD: Axes = [Vec3::X, Vec3::Y, Vec3::Z];

/// How things go somewhere else, apart from the point they turn and grow about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    Move(Vec3),
    /// By an angle in radians.
    Turn {
        axis: Vec3,
        angle: f32,
    },
    /// Along each of the axes.
    Scale {
        by: Vec3,
        axes: Axes,
    },
}
impl Change {
    pub fn matrix(&self, about: Vec3) -> Mat4 {
        let around = |m: Mat4| Mat4::from_translation(about) * m * Mat4::from_translation(-about);
        match *self {
            Change::Move(by) => Mat4::from_translation(by),
            Change::Turn { axis, angle } => around(Mat4::from_quat(Quat::from_axis_angle(axis.try_normalize().unwrap_or(Vec3::Y), angle))),
            Change::Scale { by, axes } => {
                let to = Mat3::from_cols(axes[0], axes[1], axes[2]);
                around(Mat4::from_mat3(to * Mat3::from_diagonal(by) * to.transpose()))
            }
        }
    }
    /// A part of it, for what soft falloff takes along.
    pub fn part(&self, share: f32) -> Change {
        match *self {
            Change::Move(by) => Change::Move(by * share),
            Change::Turn { axis, angle } => Change::Turn { axis, angle: angle * share },
            Change::Scale { by, axes } => Change::Scale { by: Vec3::ONE.lerp(by, share), axes },
        }
    }
    pub fn is_nothing(&self) -> bool {
        match *self {
            Change::Move(by) => by == Vec3::ZERO,
            Change::Turn { angle, .. } => angle == 0.0,
            Change::Scale { by, .. } => by == Vec3::ONE,
        }
    }
}

/// What it keeps to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lock {
    #[default]
    Free,
    Along(usize),
    /// Every way but this one.
    Across(usize),
}

/// What it catches on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Catch {
    Nothing,
    /// Whole steps: metres, radians or a share of the size.
    Steps(f32),
    /// Takes this move, as far as the lock lets it.
    Place(Vec3),
}

pub struct Grab {
    mode: GizmoMode,
    lock: Lock,
    /// The middle it all goes about.
    pivot: Vec3,
    /// The axes chosen in the bar, and those of a second press on the same axis key.
    spaces: [Axes; 2],
    second: bool,
    /// It keeps to an axis that the tool chose: the first press of an axis key starts from the beginning.
    given: bool,
    typed: [String; 3],
    /// Which of the three is typed now.
    field: usize,
    start: Vec2,
    /// Where the mouse would be if Shift had not slowed it down.
    at: Vec2,
    mouse: Vec2,
    turned: f32,
}
impl Grab {
    pub fn new(mode: GizmoMode, pivot: Vec3, spaces: [Axes; 2], mouse: Vec2) -> Grab {
        Grab {
            mode,
            lock: Lock::Free,
            pivot,
            spaces,
            second: false,
            given: false,
            typed: Default::default(),
            field: 0,
            start: mouse,
            at: mouse,
            mouse,
            turned: 0.0,
        }
    }
    /// The same from a handle that is dragged.
    pub fn by_handle(mut self, handle: Handle) -> Grab {
        self.lock = match handle {
            Handle::Axis(i) | Handle::Ring(i) => Lock::Along(i),
            Handle::Plane(i) => Lock::Across(i),
            Handle::Uniform => Lock::Free,
        };
        self
    }
    /// Keeps to one of the second axes until an axis key is pressed: what a tool makes goes out of the surface.
    pub fn start_along(mut self, axis: usize) -> Grab {
        (self.lock, self.second, self.given) = (Lock::Along(axis), true, true);
        self
    }
    pub fn mode(&self) -> GizmoMode {
        self.mode
    }
    pub fn lock(&self) -> Lock {
        self.lock
    }
    pub fn pivot(&self) -> Vec3 {
        self.pivot
    }
    pub fn axes(&self) -> Axes {
        self.spaces[usize::from(self.second)]
    }
    /// Another of the three from here on; what was typed is for the old one.
    pub fn become_mode(&mut self, mode: GizmoMode) {
        *self = Grab { lock: self.lock, second: self.second, ..Grab::new(mode, self.pivot, self.spaces, self.mouse) };
    }
    /// The key of an axis: keeps to it, then to that of the other axes, then lets go.
    pub fn press_axis(&mut self, lock: Lock) {
        // Another lock can have fewer numbers to type.
        self.field = 0;
        if self.lock != lock || std::mem::take(&mut self.given) {
            (self.lock, self.second, self.given) = (lock, false, false);
        } else if self.second || self.spaces[0] == self.spaces[1] {
            (self.lock, self.second) = (Lock::Free, false);
        } else {
            self.second = true;
        }
    }
    pub fn mouse_to(&mut self, mouse: Vec2, eye: Eye, fine: bool) {
        let by = (mouse - self.mouse) * if fine { FINE } else { 1.0 };
        self.mouse = mouse;
        if let Some(middle) = eye.place_of(self.pivot) {
            let (old, new) = (self.at - middle, self.at + by - middle);
            if old.length() > NEAREST && new.length() > NEAREST {
                // Up is less in a view, so the angle grows with the clock.
                self.turned -= old.perp_dot(new).atan2(old.dot(new));
            }
        }
        self.at += by;
    }

    /// Whether the key belongs to a number that is typed.
    pub fn press(&mut self, key: Key) -> bool {
        let digit = key.name().parse::<u8>().is_ok_and(|n| n < 10);
        let typing = !self.typed[self.field].is_empty();
        if key == Key::Tab && (typing || self.field > 0) {
            self.field = (self.field + 1) % self.fields().len();
            return true;
        }
        if digit || matches!(key, Key::Period | Key::Minus) || (key == Key::Backspace && typing) {
            type_number(&mut self.typed[self.field], key);
            return true;
        }
        false
    }
    /// Text from the keyboard: the signs of a sum.
    pub fn text(&mut self, text: &str) {
        push_operator(&mut self.typed[self.field], text);
    }
    /// The axes that a typed number can go along.
    fn fields(&self) -> &'static [usize] {
        match (self.mode, self.lock) {
            (GizmoMode::Rotate, _) => &[0],
            (_, Lock::Along(i)) => &[[0], [1], [2]][i],
            (_, Lock::Across(i)) => &[[1, 2], [0, 2], [0, 1]][i],
            _ => &[0, 1, 2],
        }
    }
    /// The numbers typed so far, by axis.
    fn numbers(&self) -> Option<[Option<f32>; 3]> {
        let mut numbers = [None; 3];
        for (field, axis) in self.fields().iter().enumerate() {
            let text = &self.typed[field];
            numbers[*axis] = (!text.is_empty()).then(|| typed_value(text).unwrap_or(0.0));
        }
        numbers.iter().any(Option::is_some).then_some(numbers)
    }

    pub fn change(&self, eye: Eye, catch: Catch) -> Change {
        let axes = self.axes();
        match self.mode {
            GizmoMode::Translate => Change::Move(match self.numbers() {
                Some(numbers) => (0..3).map(|i| axes[i] * numbers[i].unwrap_or(0.0)).sum(),
                None => self.moved(eye, catch),
            }),
            GizmoMode::Rotate => {
                let axis = match self.lock {
                    Lock::Along(i) | Lock::Across(i) => axes[i],
                    Lock::Free => -eye.cam.forward(),
                };
                // Seen from behind, an axis turns the other way.
                let side = if axis.dot(eye.cam.eye() - self.pivot) < 0.0 && self.lock != Lock::Free { -1.0 } else { 1.0 };
                let angle = match (self.numbers(), catch) {
                    (Some(numbers), _) => numbers[0].unwrap_or(0.0).to_radians(),
                    (None, Catch::Steps(step)) => in_steps(self.turned * side, step),
                    (None, _) => self.turned * side,
                };
                Change::Turn { axis, angle }
            }
            GizmoMode::Scale => {
                let by = match self.numbers() {
                    // One number for all three, as long as only one is typed.
                    Some([Some(all), None, None]) if self.lock == Lock::Free => Vec3::splat(all),
                    Some(numbers) => Vec3::from(numbers.map(|n| n.unwrap_or(1.0))),
                    None => {
                        let size = self.size(eye);
                        let size = if let Catch::Steps(step) = catch { in_steps(size, step) } else { size };
                        let goes = |i| match self.lock {
                            Lock::Free => true,
                            Lock::Along(k) => k == i,
                            Lock::Across(k) => k != i,
                        };
                        Vec3::from([0, 1, 2].map(|i| if goes(i) { size } else { 1.0 }))
                    }
                };
                Change::Scale { by, axes }
            }
        }
    }
    fn moved(&self, eye: Eye, catch: Catch) -> Vec3 {
        let axes = self.axes();
        let kept = |by: Vec3| match self.lock {
            Lock::Free => by,
            Lock::Along(i) => axes[i] * by.dot(axes[i]),
            Lock::Across(i) => by - axes[i] * by.dot(axes[i]),
        };
        if let Catch::Place(by) = catch {
            return kept(by);
        }
        let (handle, basis) = match self.lock {
            Lock::Free => (Handle::Plane(2), [eye.cam.right(), eye.cam.up(), eye.cam.forward()]),
            Lock::Along(i) => (Handle::Axis(i), axes),
            Lock::Across(i) => (Handle::Plane(i), axes),
        };
        let view = GView { cam: eye.cam, size: eye.size, origin: self.pivot, basis };
        let drag = gizmo::begin(GizmoMode::Translate, handle, &view, eye.ray(self.start), self.start);
        let by = match gizmo::update(&drag, eye.ray(self.at), self.at, 0.0) {
            Some(gizmo::Delta::Translate(by)) if by.is_finite() => by,
            _ => Vec3::ZERO,
        };
        match catch {
            Catch::Steps(step) => kept(axes.iter().map(|a| *a * in_steps(by.dot(*a), step)).sum()),
            _ => by,
        }
    }
    /// How many times as far from the middle the mouse is as at the start; below zero on the other side of it.
    fn size(&self, eye: Eye) -> f32 {
        let Some(middle) = eye.place_of(self.pivot) else { return 1.0 };
        let (start, now) = (self.start - middle, self.at - middle);
        let size = now.length() / start.length().max(NEAREST);
        if start.dot(now) < 0.0 { -size } else { size }
    }

    /// What it does now, for the line at the bottom: "Move along X 1.250 m".
    pub fn words(&self, change: &Change) -> String {
        let name = |i: usize| match self.second {
            true => format!("its own {}", AXIS_NAMES[i]),
            false => AXIS_NAMES[i].to_string(),
        };
        let keeps = match (self.lock, self.mode) {
            (Lock::Free, _) => String::new(),
            (Lock::Along(i) | Lock::Across(i), GizmoMode::Rotate) => format!(" about {}", name(i)),
            (Lock::Along(i), _) => format!(" along {}", name(i)),
            (Lock::Across(i), _) => format!(" across {}", name(i)),
        };
        let axes = self.axes();
        let shown = |values: [f32; 3], digits: usize| {
            let part = |(field, axis): (usize, &usize)| match self.typed[field].as_str() {
                "" => format!("{:.digits$}", values[*axis]),
                typed => typed.to_string(),
            };
            self.fields().iter().enumerate().map(part).collect::<Vec<_>>().join(", ")
        };
        match *change {
            Change::Move(by) => format!("Move{keeps} {} m", shown(axes.map(|a| by.dot(a)), 3)),
            Change::Turn { angle, .. } => format!("Rotate{keeps} {}°", shown([angle.to_degrees(); 3], 1)),
            Change::Scale { by, .. } if self.lock == Lock::Free && by.x == by.y && by.y == by.z && self.field == 0 => {
                let typed = &self.typed[0];
                format!("Scale {}", if typed.is_empty() { format!("{:.3}", by.x) } else { typed.clone() })
            }
            Change::Scale { by, .. } => format!("Scale{keeps} {}", shown(by.to_array(), 3)),
        }
    }
}

fn in_steps(value: f32, step: f32) -> f32 {
    if step > 0.0 { (value / step).round() * step } else { value }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/grab/tests.rs"]
mod tests;
