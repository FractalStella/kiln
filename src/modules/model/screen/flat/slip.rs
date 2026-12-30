//! G, R and S in the flat view: how far the mouse or a typed number has moved what is chosen there.
use crate::{
    gfx::gfx3d::{
        GizmoMode,
        transform::{push_operator, type_number, typed_value},
    },
    modules::model::act::uv::Shift,
};
use eframe::egui::Key;
use glam::Vec2;

/// How much slower everything follows the mouse while Shift is held.
const FINE: f32 = 0.1;

/// The steps that things snap to: shares of the sheet, radians, and shares of a size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Steps {
    pub place: f32,
    pub turn: f32,
    pub size: f32,
}

/// All places are UVs.
pub struct Slip {
    pub mode: GizmoMode,
    /// Only along U (0) or V (1).
    lock: Option<usize>,
    about: Vec2,
    start: Vec2,
    /// Where the mouse would be if Shift had not slowed it down.
    at: Vec2,
    mouse: Vec2,
    typed: String,
}
impl Slip {
    pub fn new(mode: GizmoMode, about: Vec2, mouse: Vec2) -> Slip {
        Slip { mode, lock: None, about, start: mouse, at: mouse, mouse, typed: String::new() }
    }
    pub fn mouse_to(&mut self, mouse: Vec2, fine: bool) {
        self.at += (mouse - self.mouse) * if fine { FINE } else { 1.0 };
        self.mouse = mouse;
    }
    pub fn press(&mut self, key: Key) {
        let digit = key.name().parse::<u8>().is_ok_and(|n| n < 10);
        match key {
            Key::X | Key::Y => {
                let axis = usize::from(key == Key::Y);
                self.lock = (self.lock != Some(axis)).then_some(axis);
            }
            Key::G | Key::R | Key::S => {
                let mode = match key {
                    Key::G => GizmoMode::Translate,
                    Key::R => GizmoMode::Rotate,
                    _ => GizmoMode::Scale,
                };
                *self = Slip { lock: self.lock, ..Slip::new(mode, self.about, self.mouse) };
            }
            _ if digit || matches!(key, Key::Period | Key::Minus | Key::Backspace) => type_number(&mut self.typed, key),
            _ => {}
        }
    }
    pub fn text(&mut self, text: &str) {
        push_operator(&mut self.typed, text);
    }
    /// What was typed: a share of the sheet in percent, degrees, or how many times as large.
    fn number(&self) -> Option<f32> {
        if self.typed.is_empty() { None } else { Some(typed_value(&self.typed).unwrap_or(0.0)) }
    }
    /// `steps`: what it snaps to.
    pub fn shift(&self, steps: Option<Steps>) -> Shift {
        let mut shift = Shift::new(self.about);
        let snapped = |value: f32, of: fn(Steps) -> f32| steps.map_or(value, |s| (value / of(s)).round() * of(s));
        let locked = |all: Vec2, rest: f32| match self.lock {
            Some(0) => Vec2::new(all.x, rest),
            Some(_) => Vec2::new(rest, all.y),
            None => all,
        };
        match self.mode {
            GizmoMode::Rotate => {
                let [from, to] = [self.start, self.at].map(|p| p - self.about);
                let turned = if from.length().min(to.length()) > 0.0 { from.angle_to(to) } else { 0.0 };
                shift.turn = self.number().map_or_else(|| snapped(turned, |s| s.turn), f32::to_radians);
            }
            GizmoMode::Scale => {
                let grown = self.at.distance(self.about) / self.start.distance(self.about).max(1e-6);
                shift.scale = locked(Vec2::splat(self.number().unwrap_or_else(|| snapped(grown, |s| s.size))), 1.0);
            }
            _ => {
                let by = self.at - self.start;
                let by = Vec2::new(snapped(by.x, |s| s.place), snapped(by.y, |s| s.place));
                // Without a lock a number goes to the right.
                let typed = |n: f32| if self.lock.is_some() { Vec2::splat(n / 100.0) } else { Vec2::new(n / 100.0, 0.0) };
                shift.by = locked(self.number().map_or(by, typed), 0.0);
            }
        }
        shift
    }
    /// For the line at the bottom: "Move 12.5 % right, 0 % up".
    pub fn words(&self, shift: &Shift) -> String {
        let along = self.lock.map_or("", |axis| [" along U", " along V"][axis]);
        let typed = |unit: &str| (!self.typed.is_empty()).then(|| format!("{}{unit}", self.typed));
        match self.mode {
            GizmoMode::Rotate => format!("Rotate {}", typed("°").unwrap_or_else(|| format!("{:.1}°", shift.turn.to_degrees()))),
            GizmoMode::Scale => {
                let size = if self.lock == Some(1) { shift.scale.y } else { shift.scale.x };
                format!("Scale {}{along}", typed("").unwrap_or_else(|| format!("{size:.3}")))
            }
            _ => {
                let by = shift.by * 100.0;
                format!("Move {}{along}", typed(" %").unwrap_or_else(|| format!("{:.1} % right, {:.1} % up", by.x, by.y)))
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/flat/slip/tests.rs"]
mod tests;
