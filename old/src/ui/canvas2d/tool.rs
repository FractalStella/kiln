use eframe::egui::{Pos2, Vec2};

#[derive(Clone, Copy, Debug)]
pub enum ToolEvent {
    Press { image: Vec2, screen: Pos2, button: u8 },
    Drag { image: Vec2, screen: Pos2, delta: Vec2 },
    Release { image: Vec2, screen: Pos2 },
    Hover { image: Vec2, screen: Pos2 },
}

pub trait Tool {
    fn name(&self) -> &str;
    fn event(&mut self, ev: ToolEvent) -> bool;
    fn cursor(&self) -> Option<eframe::egui::CursorIcon> {
        None
    }
}

pub trait UndoHook {
    fn begin(&mut self, label: &str);
    fn commit(&mut self);
    fn undo(&mut self) -> bool;
    fn redo(&mut self) -> bool;
}
