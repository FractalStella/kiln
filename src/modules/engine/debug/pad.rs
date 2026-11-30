use gilrs::{Axis, Button, EventType, Gilrs};
use std::collections::VecDeque;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum PadEv {
    Button(i32, i32, bool),
    Axis(i32, i32, f32),
}

pub fn button_index(b: Button) -> Option<i32> {
    Some(match b {
        Button::South => 0,
        Button::East => 1,
        Button::West => 2,
        Button::North => 3,
        Button::Select => 4,
        Button::Mode => 5,
        Button::Start => 6,
        Button::LeftThumb => 7,
        Button::RightThumb => 8,
        Button::LeftTrigger => 9,
        Button::RightTrigger => 10,
        Button::DPadUp => 11,
        Button::DPadDown => 12,
        Button::DPadLeft => 13,
        Button::DPadRight => 14,
        _ => return None,
    })
}
pub fn axis_index(a: Axis) -> Option<(i32, f32)> {
    Some(match a {
        Axis::LeftStickX => (0, 1.0),
        Axis::LeftStickY => (1, -1.0),
        Axis::RightStickX => (2, 1.0),
        Axis::RightStickY => (3, -1.0),
        Axis::LeftZ => (4, 1.0),
        Axis::RightZ => (5, 1.0),
        _ => return None,
    })
}

pub fn from_press(dev: i32, b: Button, down: bool) -> Option<PadEv> {
    button_index(b).map(|i| PadEv::Button(dev, i, down))
}
pub fn from_axis(dev: i32, a: Axis, v: f32) -> Option<PadEv> {
    axis_index(a).map(|(i, s)| PadEv::Axis(dev, i, v * s))
}
pub fn from_change(dev: i32, b: Button, v: f32) -> Option<PadEv> {
    match b {
        Button::LeftTrigger2 => Some(PadEv::Axis(dev, 4, v)),
        Button::RightTrigger2 => Some(PadEv::Axis(dev, 5, v)),
        _ => None,
    }
}

pub fn translate(dev: i32, e: &EventType) -> Option<PadEv> {
    match e {
        EventType::ButtonPressed(b, _) => from_press(dev, *b, true),
        EventType::ButtonReleased(b, _) => from_press(dev, *b, false),
        EventType::ButtonChanged(b, v, _) => from_change(dev, *b, *v),
        EventType::AxisChanged(a, v, _) => from_axis(dev, *a, *v),
        _ => None,
    }
}

static QUEUE: Mutex<VecDeque<PadEv>> = Mutex::new(VecDeque::new());
static LAST: Mutex<Option<(PadEv, Instant)>> = Mutex::new(None);
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static STARTED: AtomicBool = AtomicBool::new(false);
static WORKS: AtomicBool = AtomicBool::new(false);

pub fn press_of(e: &PadEv) -> bool {
    match e {
        PadEv::Button(_, _, down) => *down,
        PadEv::Axis(_, a, v) => *a >= 0 && v.abs() > 0.6,
    }
}

pub fn ensure(ctx: &eframe::egui::Context) {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("kiln-gamepad".into()).spawn(move || {
        let Ok(mut g) = Gilrs::new() else { return };
        WORKS.store(true, Ordering::Release);
        let names = |g: &Gilrs| -> Vec<String> { g.gamepads().map(|(_, p)| p.name().to_string()).collect() };
        if let Ok(mut n) = NAMES.lock() {
            *n = names(&g);
        }
        loop {
            while let Some(ev) = g.next_event_blocking(Some(std::time::Duration::from_millis(200))) {
                if matches!(ev.event, EventType::Connected | EventType::Disconnected) {
                    if let Ok(mut n) = NAMES.lock() {
                        *n = names(&g);
                    }
                    ctx.request_repaint();
                }
                let dev = usize::from(ev.id) as i32;
                if let Some(p) = translate(dev, &ev.event) {
                    if press_of(&p) {
                        if let Ok(mut l) = LAST.lock() {
                            *l = Some((p.clone(), Instant::now()));
                        }
                        ctx.request_repaint();
                    }
                    if let Ok(mut q) = QUEUE.lock() {
                        if q.len() > 512 {
                            q.pop_front();
                        }
                        q.push_back(p);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
pub fn inject(e: PadEv) {
    STARTED.store(true, Ordering::Release);
    if press_of(&e) {
        if let Ok(mut l) = LAST.lock() {
            *l = Some((e.clone(), Instant::now()));
        }
    }
    if let Ok(mut q) = QUEUE.lock() {
        q.push_back(e);
    }
}

pub fn drain() -> Vec<PadEv> {
    QUEUE.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default()
}
pub fn take_press() -> Option<PadEv> {
    let mut l = LAST.lock().ok()?;
    match l.take() {
        Some((p, t)) if t.elapsed() < Duration::from_secs(3) => Some(p),
        _ => None,
    }
}
pub fn forget_presses() {
    if let Ok(mut l) = LAST.lock() {
        *l = None;
    }
}
pub fn working() -> bool {
    WORKS.load(Ordering::Acquire)
}
pub fn started() -> bool {
    STARTED.load(Ordering::Acquire)
}
pub fn names() -> Vec<String> {
    NAMES.lock().map(|n| n.clone()).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/pad/tests.rs"]
mod tests;
