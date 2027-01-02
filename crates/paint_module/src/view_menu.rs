//! The menu with everything that helps to lay a picture out: rulers, guides, grids, snapping, page lines and drawing rulers.
use crate::actions::{
    ACTIONS, ADD_RULERS, CLEAR_GUIDES, CLEAR_RULERS, FOLLOW_RULERS, GO_ROUND, GUIDES, HARD_PIXELS, LAYOUT_GRID, PAGE_LINES, PIXEL_GRID,
    REPEATED, RULERS, SNAP,
};
use crate::module::{MOST_MM, Paint};
use egui::{Context, Ui};
use kiln_controls::Number;
use kiln_controls::menu::Item;
use kiln_controls::tip::group_on_if;
use kiln_look::Icon;
use kiln_look::sizes::gap;
use kiln_nodes::board::Place;
use kiln_paint::Layout;
use kiln_window::{Module, Now, Requests};
use kiln_work::hand::rests;

/// The switches, with a line between those of another kind. What belongs to one in numbers stands under it.
const ROWS: [&[&str]; 3] =
    [&[RULERS, GUIDES, LAYOUT_GRID, SNAP, PAGE_LINES], &[PIXEL_GRID, HARD_PIXELS, REPEATED, GO_ROUND], &[FOLLOW_RULERS]];
/// The widest step of the layout grid.
const MOST_STEP: u32 = 8192;

/// What the menu shows, taken before the bar is drawn.
pub(crate) struct Facts {
    now: Vec<(&'static str, Now)>,
    /// None when the user is in no canvas.
    layout: Option<Layout>,
}

/// What the user asked for in it.
#[derive(Default)]
pub(crate) struct Asked {
    actions: Vec<&'static str>,
    layout: Option<Layout>,
}

impl Paint {
    pub(crate) fn view_facts(&self, canvas: Option<Place>) -> Facts {
        let all = ROWS.iter().copied().flatten().chain([&CLEAR_GUIDES, &CLEAR_RULERS]).copied().chain(ADD_RULERS.map(|row| row.0));
        Facts {
            now: all.map(|action| (action, self.now(action, canvas))).collect(),
            layout: canvas.map(|canvas| match self.laying {
                Some((of, layout, _)) if of.document == canvas.document => layout,
                _ => self.layout(canvas.document),
            }),
        }
    }

    /// Does what was asked for in the menu.
    pub(crate) fn view_asked(&mut self, asked: Asked, ctx: &Context, canvas: Option<Place>, kiln: &mut Requests) {
        let window = ctx.viewport_id();
        if let (Some(layout), Some(canvas)) = (asked.layout, canvas) {
            self.laying = Some((canvas, layout, window));
        }
        // Also when the menu has closed meanwhile.
        if self.laying.is_some_and(|(.., of)| of == window) && rests(ctx) {
            self.end_layout(kiln);
        }
        for action in asked.actions {
            self.run(ACTIONS.get(action), canvas, kiln);
        }
    }
}

/// Draws the menu.
pub(crate) fn show(ui: &mut Ui, facts: &Facts, asked: &mut Asked) {
    let ctx = ui.ctx().clone();
    let now = |action: &str| facts.now.iter().find(|row| row.0 == action).map(|row| &row.1);
    for (n, rows) in ROWS.iter().enumerate() {
        if n > 0 {
            ui.separator();
        }
        for action in *rows {
            let (about, Some(now)) = (ACTIONS.get(action), now(action)) else { continue };
            let mut on = now.on.unwrap_or_default();
            let row = Item::tick(&mut on, about.name).keys(ACTIONS.keys(&ctx, action)).tip(about.tip);
            if row.on_if(now.off.is_none()).why_off(now.off.clone().unwrap_or_default()).show(ui).changed() {
                asked.actions.push(action);
            }
            if [LAYOUT_GRID, PAGE_LINES].contains(action) {
                let why = if facts.layout.is_none() { "Click in a canvas first" } else { "Turn it on first" };
                let layout = facts.layout.unwrap_or_default();
                group_on_if(ui, on && facts.layout.is_some(), why, |ui| numbers(ui, action, layout, asked));
            }
        }
    }
    let mut item = |ui: &mut Ui, action: &'static str| {
        let (about, off) = (ACTIONS.get(action), now(action).and_then(|now| now.off.clone()));
        let row = Item::new(about.name).icon(about.icon.unwrap_or(Icon::Clear)).tip(about.tip);
        if row.on_if(off.is_none()).why_off(off.unwrap_or_default()).show(ui).clicked() {
            asked.actions.push(action);
            ui.close();
        }
    };
    Item::new("Add a drawing ruler").icon(Icon::Plus).sub(ui, |ui| ADD_RULERS.iter().for_each(|row| item(ui, row.0)));
    item(ui, CLEAR_RULERS);
    ui.separator();
    item(ui, CLEAR_GUIDES);
}

/// The numbers of a switch. They are kept in the drawing, for everyone who works on it.
fn numbers(ui: &mut Ui, action: &str, layout: Layout, asked: &mut Asked) {
    let mut new = layout;
    ui.horizontal(|ui| {
        ui.add_space(gap::XXL);
        match action {
            LAYOUT_GRID => {
                Number::new(&mut new.grid_step, "Step of the layout grid").range(1..=MOST_STEP).before("Every ").unit(" px").show(ui);
            }
            PAGE_LINES => {
                let mut number = |value: &mut f32, before: &str, name: &str| {
                    Number::new(value, name).range(0.0..=MOST_MM).before(before).unit(" mm").most_decimals(1).show(ui);
                };
                number(&mut new.bleed_mm, "Bleed ", "Bleed, which is cut off");
                number(&mut new.margin_mm, "Safe ", "Safe area, from the cut");
            }
            _ => {}
        }
    });
    if new != layout {
        asked.layout = Some(new);
    }
}
