//! Kiln's controls drawn without a window, and what is on the picture.
// Each test file uses its own part of this.
#![allow(dead_code)]
pub mod seen;

use egui::{Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Ui, Vec2, vec2};
use egui_kittest::Harness;

/// The size of the pretended screen.
pub const SCREEN: Vec2 = vec2(1024.0, 700.0);

/// A screen where a test says what comes in each frame. For everything else use [`harness`].
pub struct Screen {
    pub ctx: Context,
    pub size: Vec2,
    /// How many frames were drawn.
    pub frame: usize,
}

impl Screen {
    pub fn new() -> Self {
        let mut screen = Self { ctx: Context::default(), size: SCREEN, frame: 0 };
        kiln_look::apply(&screen.ctx);
        // egui has the fonts from the second frame on.
        screen.draw(vec![], |_| ());
        screen
    }

    pub fn sized(size: Vec2) -> Self {
        Self { size, ..Self::new() }
    }

    /// Draws a frame with these events: what `add` answered, and all egui gives back.
    pub fn output<R>(&mut self, events: Vec<Event>, mut add: impl FnMut(&mut Ui) -> R) -> (R, FullOutput) {
        self.frame += 1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.frame as f64 / 60.0),
            events,
            ..Default::default()
        };
        let mut answer = None;
        let mut out = self.ctx.run_ui(input, |ui| {
            // A frame may be laid out twice: the first time has the keys.
            let now = add(ui);
            answer.get_or_insert(now);
        });
        // Nothing shows the pictures here, and egui refuses pictures that nobody took.
        out.textures_delta.clear();
        (answer.expect("the frame was drawn"), out)
    }

    pub fn draw<R>(&mut self, events: Vec<Event>, add: impl FnMut(&mut Ui) -> R) -> R {
        self.output(events, add).0
    }

    /// Draws until everything stands still, and gives the last answer.
    pub fn settle<R>(&mut self, mut add: impl FnMut(&mut Ui) -> R) -> R {
        for _ in 0..5 {
            self.draw(vec![], &mut add);
        }
        self.draw(vec![], add)
    }

    /// The shapes of `add` once it stands still.
    pub fn shapes(&mut self, mut add: impl FnMut(&mut Ui)) -> Vec<Shape> {
        self.settle(&mut add);
        seen::flat(&self.output(vec![], add).1)
    }

    /// Presses and lets go at a place.
    pub fn click<R>(&mut self, at: Pos2, mut add: impl FnMut(&mut Ui) -> R) -> R {
        self.draw(vec![Event::PointerMoved(at)], &mut add);
        self.draw(vec![button(at, true)], &mut add);
        self.draw(vec![button(at, false)], add)
    }
}

pub fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

pub fn press(key: Key) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
}

pub fn typed(text: &str) -> Vec<Event> {
    vec![Event::Text(text.into())]
}

/// A screen with controls that a test finds by their names, as a screen reader does.
pub fn harness<'a, S: 'a>(size: Vec2, state: S, add: impl FnMut(&mut Ui, &mut S) + 'a) -> Harness<'a, S> {
    let mut harness = Harness::builder().with_size(size).with_step_dt(0.05).with_context_setup(kiln_look::apply).build_ui_state(add, state);
    harness.run_steps(5);
    harness
}
