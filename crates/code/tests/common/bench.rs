//! An editor on a pretended screen.
#[path = "../../../controls/tests/common/mod.rs"]
pub mod hands;

use egui::{Event, FullOutput, Id, Key, Modifiers, Pos2, Vec2, pos2, vec2};
use hands::Screen;
use kiln_code::letters::Place;
use kiln_code::{Editor, Look, Marks, Seen, Text};

pub const SIZE: Vec2 = vec2(800.0, 400.0);

pub struct Bench {
    pub screen: Screen,
    pub editor: Editor,
    pub text: Text,
    pub look: Look,
}

impl Bench {
    /// An editor that has the keyboard. `written` has its carets in it, as in [`super::text`].
    pub fn new(name: &str, written: &str) -> Self {
        Self::of(super::text(name, written))
    }
    pub fn of(text: Text) -> Self {
        let mut bench = Bench { screen: Screen::sized(SIZE), editor: Editor::default(), text, look: Look::default() };
        bench.editor.focus();
        bench.rest();
        bench
    }
    pub fn full(&mut self, events: Vec<Event>, marks: &Marks) -> (Seen, FullOutput) {
        let Bench { screen, editor, text, look } = self;
        screen.output(events, |ui| editor.show(ui, Id::unique("code"), text, look, marks))
    }
    pub fn send(&mut self, events: Vec<Event>) -> Seen {
        self.full(events, &Marks::default()).0
    }
    /// Draws until nothing moves any more.
    pub fn rest(&mut self) -> Seen {
        for _ in 0..3 {
            self.send(vec![]);
        }
        self.send(vec![])
    }
    pub fn key(&mut self, key: Key, modifiers: Modifiers) -> Seen {
        let key = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let seen = self.send(vec![Event::ModifiersChanged(modifiers), key]);
        self.send(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        seen
    }
    pub fn press(&mut self, key: Key) -> Seen {
        self.key(key, Modifiers::NONE)
    }
    pub fn types(&mut self, words: &str) -> Seen {
        self.send(vec![Event::Text(words.into())])
    }
    /// The middle of the left edge of a letter, for an editor that is not scrolled.
    pub fn point(&mut self, line: usize, column: usize) -> Pos2 {
        let (row, letter) = self.sizes();
        pos2(64.0 + 4.0 + letter * column as f32 + 1.0, row * (line as f32 + 0.5))
    }
    /// How high a row is and how wide a letter.
    pub fn sizes(&self) -> (f32, f32) {
        let font = egui::FontId::monospace(self.look.size);
        self.screen.ctx.fonts_mut(|fonts| (fonts.row_height(&font).ceil(), fonts.glyph_width(&font, '0')))
    }
    pub fn button(&mut self, at: Pos2, pressed: bool, modifiers: Modifiers) -> Seen {
        let button = Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers };
        let seen = self.send(vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(at), button]);
        self.send(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        seen
    }
    pub fn click(&mut self, line: usize, column: usize, modifiers: Modifiers) -> Seen {
        let at = self.point(line, column);
        self.send(vec![Event::PointerMoved(at)]);
        self.button(at, true, modifiers);
        self.button(at, false, modifiers)
    }
    pub fn drag(&mut self, from: (usize, usize), to: (usize, usize)) {
        let (from, to) = (self.point(from.0, from.1), self.point(to.0, to.1));
        self.send(vec![Event::PointerMoved(from)]);
        self.button(from, true, Modifiers::NONE);
        self.send(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        self.send(vec![Event::PointerMoved(to)]);
        self.button(to, false, Modifiers::NONE);
    }
    /// Long enough that the next click is not a double one.
    pub fn wait(&mut self) {
        for _ in 0..40 {
            self.send(vec![]);
        }
    }
    pub fn shown(&self) -> String {
        super::shown(&self.text)
    }
    pub fn caret(&self) -> Place {
        self.text.main().to
    }
}
