use gilrs::{Axis, Button, EventType, Gilrs};
use std::sync::mpsc;

#[derive(Clone, Debug, PartialEq)]
pub enum PadEv { Button(i32, i32, bool), Axis(i32, i32, f32) }

pub fn button_index(b: Button) -> Option<i32> {
    Some(match b { Button::South => 0, Button::East => 1, Button::West => 2, Button::North => 3, Button::Select => 4, Button::Mode => 5, Button::Start => 6, Button::LeftThumb => 7, Button::RightThumb => 8, Button::LeftTrigger => 9, Button::RightTrigger => 10, Button::DPadUp => 11, Button::DPadDown => 12, Button::DPadLeft => 13, Button::DPadRight => 14, _ => return None })
}
pub fn axis_index(a: Axis) -> Option<(i32, f32)> { Some(match a { Axis::LeftStickX => (0, 1.0), Axis::LeftStickY => (1, -1.0), Axis::RightStickX => (2, 1.0), Axis::RightStickY => (3, -1.0), Axis::LeftZ => (4, 1.0), Axis::RightZ => (5, 1.0), _ => return None }) }

pub fn from_press(dev: i32, b: Button, down: bool) -> Option<PadEv> { button_index(b).map(|i| PadEv::Button(dev, i, down)) }
pub fn from_axis(dev: i32, a: Axis, v: f32) -> Option<PadEv> { axis_index(a).map(|(i, s)| PadEv::Axis(dev, i, v * s)) }
pub fn from_change(dev: i32, b: Button, v: f32) -> Option<PadEv> { match b { Button::LeftTrigger2 => Some(PadEv::Axis(dev, 4, v)), Button::RightTrigger2 => Some(PadEv::Axis(dev, 5, v)), _ => None } }

pub fn translate(dev: i32, e: &EventType) -> Option<PadEv> {
    match e { EventType::ButtonPressed(b, _) => from_press(dev, *b, true), EventType::ButtonReleased(b, _) => from_press(dev, *b, false), EventType::ButtonChanged(b, v, _) => from_change(dev, *b, *v), EventType::AxisChanged(a, v, _) => from_axis(dev, *a, *v), _ => None }
}

pub fn spawn(ctx: eframe::egui::Context) -> Option<mpsc::Receiver<PadEv>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new().name("kiln-gamepad".into()).spawn(move || {
        let Ok(mut g) = Gilrs::new() else { return };
        loop {
            while let Some(ev) = g.next_event_blocking(Some(std::time::Duration::from_millis(200))) { let dev = usize::from(ev.id) as i32; if let Some(p) = translate(dev, &ev.event) { if tx.send(p).is_err() { return; } ctx.request_repaint(); } }
            if tx.send(PadEv::Axis(-1, -1, 0.0)).is_err() { return; }
        }
    }).ok()?;
    Some(rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn maps_to_godot_indices() {
        assert_eq!(from_press(0, Button::South, true), Some(PadEv::Button(0, 0, true)));
        assert_eq!(from_press(1, Button::DPadLeft, false), Some(PadEv::Button(1, 13, false)));
        assert_eq!(from_axis(0, Axis::LeftStickY, 0.5), Some(PadEv::Axis(0, 1, -0.5)));
        assert_eq!(from_change(0, Button::RightTrigger2, 0.7), Some(PadEv::Axis(0, 5, 0.7)));
        assert_eq!(translate(0, &EventType::Connected), None); assert_eq!(from_press(0, Button::C, true), None);
    }
}
