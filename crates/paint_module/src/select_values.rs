//! The values of the tools that select, fill and cut, in the bar.
use crate::kit::{Kit, OPACITIES, STEADY, Tool};
use crate::picks::{Ends, Look, PIXELS, Picks};
use egui::Ui;
use kiln_base::gradient::{Shape, evenly};
use kiln_brushes::settings::key;
use kiln_controls::choice::{self, Choice};
use kiln_controls::tip::group_on_if;
use kiln_controls::{Button, Number, Slider};
use kiln_look::Icon;
use kiln_look::sizes::gap;
use kiln_selections::Join;
use kiln_selections::find::MOST_REACH;
use kiln_work::gradient::{Editor, ready_made};

/// How wide the menu of the colours of a gradient is.
const STOPS: f32 = 270.0;

/// Draws them for the tool in use.
pub(crate) fn show(ui: &mut Ui, kit: &mut Kit) {
    let tool = kit.tool();
    match tool {
        Tool::Select => {
            let shapes = [Choice::icon(false, Icon::Rect, "Rectangle"), Choice::icon(true, Icon::Ellipse, "Ellipse")];
            choice::row(ui, &mut kit.picks.ellipse, &shapes);
        }
        Tool::Lasso => lasso(ui, kit),
        Tool::Wand => {
            tolerance(ui, &mut kit.picks, "How different a colour may be and still be selected");
            gaps(ui, &mut kit.picks);
            looks(ui, &mut kit.picks.wand, 2);
        }
        Tool::ColourRange => {
            tolerance(ui, &mut kit.picks, "How different a colour may be and still be selected");
            looks(ui, &mut kit.picks.range, 4);
        }
        Tool::Fill => {
            tolerance(ui, &mut kit.picks, "How different a colour may be and still be filled");
            gaps(ui, &mut kit.picks);
            let tip = "Spreads the fill so far past its area, so that it lies under the lines";
            Slider::new(&mut kit.picks.grow, 0..=MOST_REACH, "Grow").unit(" px").tip(tip).show(ui);
            looks(ui, &mut kit.picks.fill, 2);
        }
        Tool::Gradient => gradient(ui, kit),
        _ => {}
    }
    if tool.selects() {
        let is_off = tool == Tool::Lasso && kit.picks.fills;
        group_on_if(ui, !is_off, "It fills its loop now", |ui| joins(ui, &mut kit.picks.join));
    }
}

fn joins(ui: &mut Ui, join: &mut Join) {
    let choices = [
        Choice::icon(Join::Replace, Icon::SelectBox, "Replace").tip("A new selection takes the place of the one that is there"),
        Choice::icon(Join::Add, Icon::Plus, "Add").tip("It is added to the one that is there. Or hold Shift"),
        Choice::icon(Join::Take, Icon::Minus, "Take away").tip("It is cut out of the one that is there. Or hold Alt"),
        Choice::icon(Join::Both, Icon::Mask, "Overlap").tip("Only what both have stays. Or hold Shift and Alt"),
    ];
    choice::row(ui, join, &choices);
}

fn lasso(ui: &mut Ui, kit: &mut Kit) {
    let ways = [
        Choice::icon(false, Icon::Lasso, "Freehand").tip("Drag round it"),
        Choice::icon(true, Icon::Polygon, "Polygon").tip("Click from corner to corner. Enter or a click on the first one closes it"),
    ];
    choice::row(ui, &mut kit.picks.polygon, &ways);
    let tip = "Fills the loop while it is drawn, instead of selecting what is in it";
    Button::icon(Icon::Bucket, "Fill the loop").tip(tip).switches(&mut kit.picks.fills).show(ui);
    group_on_if(ui, kit.picks.fills, "Only when it fills the loop", |ui| {
        let brush = kit.own_brush_mut();
        for (id, range, name) in [(key::OPACITY, OPACITIES, "Opacity"), (key::STEADY, STEADY, "Stabiliser")] {
            let mut value = brush.num(id);
            if Slider::new(&mut value, range, name).unit(" %").decimals(0).tip("Shared with the brush").show(ui).changed() {
                brush.values.set(id, value);
            }
        }
        Button::icon(Icon::Blend, "Smooth").tip("Soft edges. Off, it fills whole pixels").switches(&mut kit.plain.smooth).show(ui);
    });
}

fn tolerance(ui: &mut Ui, picks: &mut Picks, tip: &str) {
    Slider::new(&mut picks.tolerance, 0.0..=100.0, "Tolerance").unit(" %").decimals(0).tip(tip).show(ui);
}

fn gaps(ui: &mut Ui, picks: &mut Picks) {
    let tip = "It does not run out through holes in the lines that are up to so wide";
    Slider::new(&mut picks.gap, 0..=MOST_REACH, "Close gaps").unit(" px").tip(tip).show(ui);
}

/// Whose colours count: the first `count` of the ways.
fn looks(ui: &mut Ui, look: &mut Look, count: usize) {
    let ways = [
        Choice::icon(Look::Layer, Icon::Pixels, "This layer").tip("Looks at the current layer alone. A reference layer counts more"),
        Choice::icon(Look::All, Icon::Layers, "All layers").tip("Looks at the picture as it shows. A reference layer counts more"),
        Choice::icon(Look::Folder, Icon::Folder, "Folder").tip("Looks at the folder that the current layer is in"),
        Choice::icon(Look::Picked, Icon::Check, "Picked").tip("Looks at the layers that are picked in the list"),
    ];
    choice::row(ui, look, &ways[..count]);
}

fn gradient(ui: &mut Ui, kit: &mut Kit) {
    let ends = evenly(&kit.fills());
    let picks = &mut kit.picks;
    let shapes = [
        Choice::icon(Shape::Linear, Icon::Gradient, "Straight").tip("From where the drag begins to where it ends"),
        Choice::icon(Shape::Radial, Icon::Ellipse, "Rings").tip("Round where the drag begins"),
        Choice::icon(Shape::Reflected, Icon::Mirror, "Mirrored").tip("Straight, to both sides"),
        Choice::icon(Shape::Diamond, Icon::Diamond, "Diamond").tip("Square rings round where the drag begins"),
        Choice::icon(Shape::Angle, Icon::Rotate, "Sweep").tip("Once round where the drag begins"),
    ];
    choice::row(ui, &mut picks.shape, &shapes);
    let has_own = picks.stops.len() > 1;
    let own = "It has colours of its own. Under Colours, \"Use the two colours\" takes them away";
    group_on_if(ui, !has_own, own, |ui| {
        let choices = [
            Choice::new(Ends::Both, "Both colours").tip("From the first colour to the second"),
            Choice::new(Ends::ToClear, "Fade out").tip("The first colour, and then nothing"),
            Choice::new(Ends::FromClear, "Fade in").tip("Nothing, and then the first colour"),
        ];
        choice::row(ui, &mut picks.ends, &choices);
    });
    let button = Button::quiet("Colours").with_icon(Icon::Gradient).chosen(has_own).tip("More colours than two, and ready-made gradients");
    button.menu_that_stays(ui, |ui| {
        ui.set_width(STOPS);
        ui.spacing_mut().item_spacing.y = gap::M;
        let stops = if has_own { picks.stops.clone() } else { ends };
        let editor = Editor { name: "Colours of the gradient", stops: &stops, colours: None, least: 2, ordered: false };
        if let Some(edit) = editor.show(ui) {
            let mut stops = stops.clone();
            edit.apply(&mut stops);
            picks.stops = stops;
        }
        if let Some(stops) = ready_made(ui) {
            picks.stops = stops;
        }
        let back = Button::quiet("Use the two colours").with_icon(Icon::Reset).on_if(has_own).why_off("It uses them already");
        if back.show(ui).clicked() {
            picks.stops.clear();
        }
    });
    Button::icon(Icon::PaintDots, "Dots").tip("Mixes the colours in a pattern of dots, for few colours").switches(&mut picks.dots).show(ui);
}

/// By how much a selection is softened, and by how much it grows or shrinks.
pub(crate) fn amounts(ui: &mut Ui, picks: &mut Picks) {
    Number::new(&mut picks.soft, "How wide the soft edge is").before("Soft ").unit(" px").range(PIXELS).show(ui);
    Number::new(&mut picks.by, "How far it grows or shrinks, and how wide its border is")
        .before("Grow ")
        .unit(" px")
        .range(PIXELS)
        .show(ui);
}
