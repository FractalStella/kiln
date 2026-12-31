//! What goes on under the mouse until a click or Enter keeps it: G, R and S, and the tools whose size the mouse sets.
//! Each says at any time which action it stands for, so what is shown on the way is just what is kept.
use crate::{
    gfx::gfx3d::{
        grab::{Catch, Change, Eye, Grab},
        mesh::edit::{MOST_CUTS, bevel::MOST_SEGMENTS},
        transform::{push_operator, type_number, typed_value},
    },
    modules::model::act::{
        Action,
        mesh::MeshTool,
        objects::ObjectTool,
        transform::{Falloff, Pivot, Transform},
    },
    util::text::pl,
};
use eframe::egui::Key;
use glam::Vec2;

/// How much slower everything follows the mouse while Shift is held.
const FINE: f32 = 0.1;

/// What moves along with a `Grab`.
#[derive(Clone, PartialEq, Debug)]
pub enum Moves {
    /// What is selected.
    Selected { pivot: Pivot, falloff: Option<Falloff> },
    /// What the tool has just made: an extrusion or a copy.
    Made(Action),
}
impl Moves {
    pub fn action(&self, grab: &Grab, eye: Eye, catch: Catch) -> Action {
        let change = grab.change(eye, catch);
        let mut made = match self {
            Moves::Selected { pivot, falloff } => {
                let about = (*pivot != Pivot::Each).then_some(grab.pivot());
                return Action::Transform(Transform { change, about, falloff: *falloff });
            }
            Moves::Made(made) => made.clone(),
        };
        if let (Change::Move(way), Some(by)) = (change, moved_by(&mut made)) {
            *by = way;
        }
        made
    }
}
/// How far an action moves what it makes.
fn moved_by(action: &mut Action) -> Option<&mut glam::Vec3> {
    match action {
        Action::Mesh(MeshTool::Extrude { by, .. } | MeshTool::Duplicate { by }) => Some(by),
        Action::Object(ObjectTool::Duplicate { by, .. }) => Some(by),
        _ => None,
    }
}

/// How the mouse sets a size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Follow {
    /// By how much further it is from the middle than at the start. `scale` is what one point of the view is worth; below
    /// zero the size grows towards the middle.
    Middle { middle: Vec2, scale: f32 },
    /// By how far it went along this way, whose whole length is worth 1.
    Way(Vec2),
}

/// A tool with one size that follows the mouse.
pub struct Pull {
    pub tool: MeshTool,
    follow: Follow,
    start: Vec2,
    /// Where the mouse would be if Shift had not slowed it down.
    at: Vec2,
    mouse: Vec2,
    typed: String,
    /// Inset: the mouse sets the depth now, not the width.
    deep: bool,
}
impl Pull {
    pub fn new(tool: MeshTool, follow: Follow, mouse: Vec2) -> Pull {
        let mut pull = Pull { tool, follow, start: mouse, at: mouse, mouse, typed: String::new(), deep: false };
        pull.follow_mouse();
        pull
    }
    /// `deep`: Ctrl is held.
    pub fn mouse_to(&mut self, mouse: Vec2, fine: bool, deep: bool) {
        self.at += (mouse - self.mouse) * if fine { FINE } else { 1.0 };
        self.mouse = mouse;
        if deep != self.deep && matches!(self.tool, MeshTool::Inset { .. }) {
            // The other size stays as it is, and this one goes on from what it was.
            self.deep = deep;
            self.start = self.at;
            self.typed.clear();
            return;
        }
        self.follow_mouse();
    }
    pub fn press(&mut self, key: Key) -> bool {
        let digit = key.name().parse::<u8>().is_ok_and(|n| n < 10);
        let is_number = digit || matches!(key, Key::Period | Key::Minus) || (key == Key::Backspace && !self.typed.is_empty());
        if is_number {
            type_number(&mut self.typed, key);
            self.follow_mouse();
        }
        is_number
    }
    pub fn text(&mut self, text: &str) {
        push_operator(&mut self.typed, text);
        self.follow_mouse();
    }
    /// The wheel: more segments or cuts. False for a tool without any.
    pub fn wheel(&mut self, steps: i32) -> bool {
        let (count, most) = match &mut self.tool {
            MeshTool::Bevel { how, .. } => (&mut how.segments, MOST_SEGMENTS),
            MeshTool::LoopCut { cuts, .. } => (cuts, MOST_CUTS),
            _ => return false,
        };
        *count = count.saturating_add_signed(steps).clamp(1, most);
        true
    }
    fn follow_mouse(&mut self) {
        let value = match self.follow {
            _ if !self.typed.is_empty() => typed_value(&self.typed).unwrap_or(0.0),
            Follow::Middle { middle, scale } => (self.at.distance(middle) - self.start.distance(middle)) * scale,
            Follow::Way(way) => (self.at - self.start).dot(way) / way.length_squared().max(1.0),
        };
        match &mut self.tool {
            MeshTool::Inset { depth, .. } if self.deep => *depth = value,
            MeshTool::Inset { width, .. } => *width = value.max(0.0),
            MeshTool::Bevel { how, .. } => how.width = value.max(0.0),
            MeshTool::LoopCut { slide: share, .. } | MeshTool::Slide { share } => *share = value.clamp(-1.0, 1.0),
            _ => {}
        }
    }
    /// What it does now, for the line at the bottom: "Bevel 0.120 m, 2 segments".
    pub fn words(&self) -> String {
        let shown = |value: f32, unit: &str| match self.typed.as_str() {
            "" => format!("{value:.3}{unit}"),
            typed => format!("{typed}{unit}"),
        };
        let size = match &self.tool {
            MeshTool::Inset { width, depth, .. } if self.deep => format!("{width:.3} m, depth {}", shown(*depth, " m")),
            MeshTool::Inset { width, depth, .. } if *depth != 0.0 => format!("{}, depth {depth:.3} m", shown(*width, " m")),
            MeshTool::Inset { width, .. } => shown(*width, " m"),
            MeshTool::Bevel { how, .. } => pl(format!("{}, {} segment(s)", shown(how.width, " m"), how.segments)),
            MeshTool::LoopCut { cuts, slide, .. } => pl(format!("{cuts} cut(s), slide {}", shown(*slide, ""))),
            MeshTool::Slide { share } => shown(*share, ""),
            _ => String::new(),
        };
        format!("{} {size}", self.tool.label())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/held/tests.rs"]
mod tests;
