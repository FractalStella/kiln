//! The menu with what is done to a selection and to a whole canvas.
use crate::actions::{
    ACTIONS, BORDER, COPY, COPY_CANVAS, CROP_TO_SELECTION, CUT, DESELECT, ERASE_SELECTION, FILL_SELECTION, GROW, INVERT, MIRROR_CANVAS,
    MIRROR_CANVAS_DOWN, MIX_LIGHT, PASTE, RESIZE_CANVAS, RESTORE_CANVAS, SELECT_ALL, SELECT_PIXELS, SHRINK, SOFTEN, STROKE_SELECTION,
    TRANSFORM, TRIM, TURN_CANVAS, TURN_CANVAS_BACK,
};
use crate::module::Paint;
use egui::Ui;
use kiln_commands::Fixed;
use kiln_controls::menu::Item;
use kiln_look::Icon;
use kiln_nodes::board::Place;
use kiln_window::{Module, Now};

/// The rows, with a line between those of another kind.
const EDITS: [&[&str]; 2] = [&[COPY, CUT, PASTE, COPY_CANVAS], &[TRANSFORM, FILL_SELECTION, STROKE_SELECTION, ERASE_SELECTION]];
/// Under "Selection" and under "Canvas".
const SELECTS: &[&str] = &[SELECT_ALL, DESELECT, INVERT, SELECT_PIXELS, GROW, SHRINK, SOFTEN, BORDER];
const CANVAS: [&[&str]; 3] = [
    &[RESIZE_CANVAS, CROP_TO_SELECTION, TRIM],
    &[MIRROR_CANVAS, MIRROR_CANVAS_DOWN, TURN_CANVAS, TURN_CANVAS_BACK],
    &[MIX_LIGHT, RESTORE_CANVAS],
];

/// What can be done now, taken before the bar is drawn.
pub(crate) type Facts = Vec<(&'static str, Now)>;

impl Paint {
    pub(crate) fn edit_facts(&self, canvas: Option<Place>) -> Facts {
        let all = EDITS.iter().chain([&SELECTS]).chain(&CANVAS).copied().flatten().copied();
        all.map(|id| (id, self.now(id, canvas))).collect()
    }
}

/// Draws the menu. Gives the action that was asked for.
pub(crate) fn show(ui: &mut Ui, facts: &Facts) -> Option<&'static str> {
    let (ctx, mut asked) = (ui.ctx().clone(), None);
    let mut row = |ui: &mut Ui, id: &'static str| {
        let (about, off) = (ACTIONS.get(id), facts.iter().find(|row| row.0 == id).and_then(|(_, now)| now.off.clone()));
        // egui hears these by itself, in every part of Kiln.
        let keys = match id {
            COPY => Fixed::Copy.keys(),
            CUT => Fixed::Cut.keys(),
            PASTE => Fixed::Paste.keys(),
            _ => ACTIONS.keys(&ctx, id),
        };
        let mut on = facts.iter().find(|row| row.0 == id).and_then(|(_, now)| now.on);
        let item = match &mut on {
            Some(on) => Item::tick(on, about.name),
            None => Item::new(about.name).icon(about.icon.unwrap_or(Icon::Edit)),
        };
        if item.keys(keys).tip(about.tip).on_if(off.is_none()).why_off(off.unwrap_or_default()).show(ui).clicked() {
            asked = Some(id);
            ui.close();
        }
    };
    let mut groups = |ui: &mut Ui, groups: &[&[&'static str]]| {
        for (n, group) in groups.iter().enumerate() {
            if n > 0 {
                ui.separator();
            }
            group.iter().for_each(|id| row(ui, id));
        }
    };
    groups(ui, &EDITS);
    ui.separator();
    Item::new("Selection").icon(Icon::SelectBox).sub(ui, |ui| groups(ui, &[SELECTS]));
    Item::new("Canvas").icon(Icon::Crop).sub(ui, |ui| groups(ui, &CANVAS));
    asked
}
