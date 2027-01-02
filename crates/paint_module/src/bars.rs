//! What stands beside the panels while the user is in Paint: the bar of the tool in use, and the column of tools.
use crate::actions::{ACTIONS, BIGGER, RESIZE, SMALLER};
use crate::kit::{Kit, OPACITIES, SIZES, Tool};
use crate::module::Paint;
use crate::moving::box_values;
use egui::{Context, Ui};
use kiln_brushes::settings::{Key, key};
use kiln_controls::choice::{self, Choice};
use kiln_controls::{Button, Slider};
use kiln_look::Icon;
use kiln_nodes::board::Place;
use kiln_panels::bar;
use kiln_window::Requests;
use std::ops::RangeInclusive;

/// How much of a shaky hand a brush can take out, in percent: with all of it, it would not move.
const STEADY: RangeInclusive<f32> = 0.0..=95.0;
/// How many pixels across the picker can take the mean of.
const ACROSS: [(i32, &str, &str); 3] =
    [(1, "1 × 1", "One pixel"), (3, "3 × 3", "The mean of 3 × 3 pixels"), (5, "5 × 5", "The mean of 5 × 5 pixels")];

impl Paint {
    /// Draws them at the edges of what is left in `ui`.
    pub(crate) fn bars(&mut self, ui: &mut Ui, canvas: Option<Place>, kiln: &mut Requests) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (ctx, tool) = (ui.ctx().clone(), self.kit.tool());
        // Nothing waits for Apply in these tools.
        let panels = self.arranged.here(ui, kiln);
        let menu = |ui: &mut Ui| {
            let button = Button::icon(Icon::Docks, "Panels").tip("Shows and hides panels, and keeps ways to work");
            button.menu_that_stays(ui, |ui| panels.menu(ui));
        };
        let bar = bar::Tool::new(tool.icon(), tool.action().name);
        _ = bar
            .values(|ui| match tool {
                Tool::Move => box_values(ui, canvas.and_then(|canvas| self.canvases.get_mut(&canvas))),
                _ => values(ui, &mut self.kit),
            })
            .view(menu)
            .show(ui, "paint_tool");
        let mut picked = None;
        self.tools.show(ui, "paint_tools", |column| {
            for one in Tool::ALL {
                let action = one.action();
                let button = Button::tool(one.icon(), action.name).chosen(one == tool).keys(ACTIONS.keys(&ctx, action.id)).tip(action.tip);
                if column.add(|ui| button.show(ui)).clicked() {
                    picked = Some(one);
                }
            }
        });
        if let Some(tool) = picked {
            self.take_tool(tool);
        }
    }
}

/// The values of the tool in use.
fn values(ui: &mut Ui, kit: &mut Kit) {
    let ctx = ui.ctx().clone();
    if kit.tool() == Tool::Picker {
        choice::row(ui, &mut kit.pick_size, &ACROSS.map(|(across, name, tip)| Choice::new(across, name).tip(tip)));
        layers(ui, &mut kit.picks_all, ["Takes the colour of the current layer alone", "Takes the colour that shows"]);
    } else {
        sliders(ui, &ctx, kit);
        if kit.copies() {
            layers(ui, &mut kit.copies_all, ["Copies the current layer alone", "Copies the picture as it shows"]);
            let along = "Each stroke goes on from where the last one stopped";
            Button::icon(Icon::Link, "Source goes along").tip(along).switches(&mut kit.copies_along).show(ui);
        }
    }
}

fn sliders(ui: &mut Ui, ctx: &Context, kit: &mut Kit) {
    let keys = |id| ACTIONS.keys(ctx, id);
    let size = format!(
        "How wide the brush is: {} and {}, or hold {} and move. Alt and right-drag changes the opacity too",
        keys(SMALLER),
        keys(BIGGER),
        keys(RESIZE)
    );
    let Some(brush) = kit.brush_mut() else { return };
    let mut slide = |id: Key, name: &str, range: RangeInclusive<f32>, unit: &str, tip: &str| {
        let mut value = brush.num(id);
        let slider = Slider::new(&mut value, range, name).unit(unit).most_decimals(usize::from(id == key::SIZE));
        let slider = if id == key::SIZE { slider.logarithmic() } else { slider };
        if slider.tip(tip).show(ui).changed() {
            brush.values.set(id, value);
        }
    };
    slide(key::SIZE, "Size", SIZES, " px", &size);
    slide(key::OPACITY, "Opacity", OPACITIES, " %", "The most that one stroke covers. The keys 1 to 0 set it");
    slide(key::FLOW, "Flow", OPACITIES, " %", "How fast the paint builds up within a stroke");
    slide(key::STEADY, "Stabiliser", STEADY, " %", "Smooths out a shaky hand");
}

/// Whether something is about the current layer or about all of them. `tips` say what each does.
fn layers(ui: &mut Ui, all: &mut bool, [one, every]: [&str; 2]) {
    let choices = [Choice::icon(false, Icon::Pixels, "This layer").tip(one), Choice::icon(true, Icon::Layers, "All layers").tip(every)];
    choice::row(ui, all, &choices);
}
