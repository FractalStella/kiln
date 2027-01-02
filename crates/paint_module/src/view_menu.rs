//! The menu with everything that helps to lay a picture out: rulers, guides, grids, snapping, page lines and drawing rulers.
use crate::actions::{
    ACTIONS, CLEAR_GUIDES, FOLLOW_RULERS, GO_ROUND, GUIDES, HARD_PIXELS, LAYOUT_GRID, PAGE_LINES, PIXEL_GRID, REPEATED, RULERS, SNAP,
};
use crate::module::{MOST_MM, Paint};
use egui::Ui;
use kiln_controls::Number;
use kiln_controls::menu::Item;
use kiln_layers::rulers::Kind;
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
    has_rulers: bool,
}

/// What the user asked for in it.
#[derive(Default)]
pub(crate) struct Asked {
    actions: Vec<&'static str>,
    layout: Option<Layout>,
    ruler: Option<(Kind, usize)>,
    clears_rulers: bool,
}

impl Paint {
    pub(crate) fn view_facts(&self, canvas: Option<Place>) -> Facts {
        let all = ROWS.iter().copied().flatten().chain([&CLEAR_GUIDES]);
        let held = canvas.and_then(|canvas| self.canvases.get(&canvas)?.held());
        Facts {
            now: all.map(|action| (*action, self.now(action, canvas))).collect(),
            layout: canvas.map(|canvas| self.layout(canvas.document)),
            has_rulers: held.is_some_and(|(_, rulers)| !rulers.list.is_empty()),
        }
    }

    /// Does what was asked for in the menu.
    pub(crate) fn view_asked(&mut self, asked: Asked, canvas: Option<Place>, kiln: &mut Requests) {
        for action in asked.actions {
            self.run(ACTIONS.get(action), canvas, kiln);
        }
        let Some(canvas) = canvas else { return };
        if let Some(layout) = asked.layout {
            self.lay_out(canvas, layout, "Layout of the drawing", kiln);
        }
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        if let Some((kind, points)) = asked.ruler {
            self.aids.follows = true;
            sheets.add_ruler(kind, points);
        }
        if asked.clears_rulers {
            sheets.change_rulers(None, |rulers| rulers.list.clear());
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
            if on
                && [LAYOUT_GRID, PAGE_LINES].contains(action)
                && let Some(layout) = facts.layout
            {
                numbers(ui, action, layout, asked);
            }
        }
    }
    rulers(ui, facts, asked);
    ui.separator();
    let (about, off) = (ACTIONS.get(CLEAR_GUIDES), now(CLEAR_GUIDES).and_then(|now| now.off.clone()));
    let row = Item::new(about.name).icon(Icon::Clear).tip(about.tip).on_if(off.is_none()).why_off(off.unwrap_or_default());
    if row.show(ui).clicked() {
        asked.actions.push(CLEAR_GUIDES);
        ui.close();
    }
}

/// The numbers of a switch that is on. They are kept in the drawing, for everyone who works on it.
fn numbers(ui: &mut Ui, action: &str, layout: Layout, asked: &mut Asked) {
    // One step for a whole drag of a number: it is kept here until the hand rests.
    let key = ui.scope_id().with(("layout", action));
    let held: Option<Layout> = ui.data(|data| data.get_temp(key));
    let was = held.unwrap_or(layout);
    let mut new = was;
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
    if new != was {
        ui.data_mut(|data| data.insert_temp(key, new));
    } else if let Some(held) = held.filter(|_| rests(ui.ctx())) {
        ui.data_mut(|data| data.remove::<Layout>(key));
        asked.layout = Some(held);
    }
}

fn rulers(ui: &mut Ui, facts: &Facts, asked: &mut Asked) {
    let off = if facts.layout.is_none() { "Click in a canvas first" } else { "" };
    Item::new("Add a drawing ruler").icon(Icon::Plus).on_if(off.is_empty()).why_off(off).sub(ui, |ui| {
        for (kind, points, icon, name) in [
            (Kind::Line, 2, Icon::Line, "Line"),
            (Kind::Curve, 3, Icon::Curve, "Curve"),
            (Kind::Ellipse, 3, Icon::Ellipse, "Ellipse"),
            (Kind::Perspective, 1, Icon::Cube, "Perspective with 1 point"),
            (Kind::Perspective, 2, Icon::Cube, "Perspective with 2 points"),
            (Kind::Perspective, 3, Icon::Cube, "Perspective with 3 points"),
        ] {
            let tip = "It goes on a layer of rulers. Its handles show while that is the current layer";
            if Item::new(name).icon(icon).tip(tip).show(ui).clicked() {
                asked.ruler = Some((kind, points));
                ui.close();
            }
        }
    });
    let clear = Item::new("Clear drawing rulers").icon(Icon::Clear).tip("Those of the current layer");
    if clear.on_if(facts.has_rulers).why_off("Pick a layer with drawing rulers first").show(ui).clicked() {
        asked.clears_rulers = true;
        ui.close();
    }
}
