//! How the user looks at the board, or at the canvas in full screen: zoom, mirrored, turned. Nothing of it changes what
//! is drawn.
use super::actions::{self, ACTUAL, FIT, FLIP, LARGER, SMALLER, TURN_LEFT, TURN_RIGHT, UPRIGHT};
use super::view::{BoardView, Frame};
use crate::canvas::{RULER, TURN_STEP, ZOOM_STEP, ZoomKeys, zoom_buttons};
use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, vec2};
use kiln_controls::{Button, by_hand};
use kiln_look::Icon;
use kiln_look::colours::BAR;
use kiln_look::sizes::{CONTROL, ROUND, gap};

/// How far the name and the buttons are from the edges: a module can have its rulers there.
pub(super) const BESIDE: f32 = RULER + gap::S;
/// Room for "-180°".
const ANGLE: f32 = 44.0;

impl BoardView {
    /// Does one of the actions that change the view.
    pub(super) fn change_view(&mut self, action: &str) {
        let canvas = self.canvas();
        let (zoom, turn) = (canvas.zoom(), canvas.turn());
        match action {
            LARGER => canvas.zoom_to(zoom * ZOOM_STEP),
            SMALLER => canvas.zoom_to(zoom / ZOOM_STEP),
            ACTUAL => canvas.zoom_to(1.0),
            FIT => canvas.fit(),
            TURN_LEFT => canvas.turn_to(turn - TURN_STEP),
            TURN_RIGHT => canvas.turn_to(turn + TURN_STEP),
            UPRIGHT => canvas.turn_to(0.0),
            FLIP => {
                if let Some(open) = self.open.filter(|open| !self.flipped.remove(open)) {
                    self.flipped.insert(open);
                }
            }
            _ => {}
        }
    }

    /// The zoom, and what mirrors and turns the canvas the user is in, at the lower left of the work area.
    pub(super) fn view_buttons(&mut self, ui: &mut Ui, frame: &Frame) {
        let room = frame.area.shrink(BESIDE);
        let id = frame.id.with("view buttons");
        // They are as wide as they were in the last frame.
        let was = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(room.width());
        let width = was.min(room.width());
        let at = Rect::from_min_max(room.left_bottom() - vec2(0.0, CONTROL + gap::S), room.left_bottom() + vec2(width, 0.0));
        ui.painter().rect_filled(at, ROUND, BAR);
        // What lies between the buttons is not the canvas.
        by_hand::at(ui, at, id.with("under"), Sense::click_and_drag(), "View");
        let inside = UiBuilder::new().max_rect(at.shrink2(vec2(gap::S, 0.0))).id_salt("view").layout(Layout::left_to_right(Align::Center));
        let mut row = ui.new_child(inside);
        let keys = [SMALLER, LARGER, ACTUAL, FIT].map(|action| actions::keys(row.ctx(), action));
        let [smaller, larger, actual, fit] = &keys;
        zoom_buttons(&mut row, self.canvas(), true, ZoomKeys { smaller, larger, actual, fit });
        let is_flipped = self.open.is_some_and(|open| self.flipped.contains(&open));
        // With nothing added, a little less than 0 would be "-0".
        let turn = self.canvas().turn().to_degrees().round() + 0.0;
        let angle = Button::quiet(format!("{turn}°")).width(ANGLE).tip("Turns the view upright");
        for (button, action) in [
            (Button::icon(Icon::Mirror, "Flip the view").chosen(is_flipped).tip("Nothing of the canvas changes"), FLIP),
            (Button::icon(Icon::RotateLeft, "Turn the view left"), TURN_LEFT),
            (angle, UPRIGHT),
            (Button::icon(Icon::Rotate, "Turn the view right"), TURN_RIGHT),
        ] {
            let off = self.off(action);
            let button = button.keys(actions::keys(row.ctx(), action)).on_if(off.is_none()).why_off(off.unwrap_or_default());
            if button.show(&mut row).clicked() {
                self.change_view(action);
            }
        }
        let used = row.min_rect().width() + 2.0 * gap::S;
        if used != was {
            ui.data_mut(|data| data.insert_temp(id, used));
            ui.ctx().request_repaint();
        }
    }
}
