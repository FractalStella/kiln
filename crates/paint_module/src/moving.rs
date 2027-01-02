//! The Move tool: the box round a layer that came by a wire, its handles on screen, and its values in the bar.
use crate::hand::Does;
use crate::kit::Tool;
use crate::layer_acts::{Act, NO_PICTURE};
use crate::module::{Paint, Sheets};
use crate::place::{self, CORNERS, GRAB, Grip, HANDLES, Keys, TURN_OUT, grip_at, stands};
use egui::{Id as WidgetId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, pos2};
use kiln_controls::{Button, Number, by_hand};
use kiln_layers::received::Lies;
use kiln_layers::{Edit, Kind};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, BACKGROUND, TEXT};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_work::Pointer;
use kiln_work::board::Sheet;

/// The line of the box, and the dark one under it, so that it shows on any picture.
const LINE: f32 = 2.0;
const UNDER: f32 = 4.0;
/// Half a side of a handle, and how round one to turn with is.
const HANDLE: f32 = 4.0;
const TURN: f32 = 6.0;

/// Where a layer that is dragged was, and by what it is held.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moving {
    layer: Id,
    was: Lies,
    grip: Grip,
    from: [f32; 2],
}

impl Sheets {
    /// The current layer and where it lies, when the Move tool can move it. Otherwise why not.
    fn placing(&self) -> Result<(Id, Lies), &'static str> {
        let layers = self.painting.layers();
        let layer = self.layer().and_then(|id| layers.get(id)).ok_or("This canvas has no layer")?;
        if let Some(why) = layers.why_not(Edit::Transform, layer.id, false) {
            return Err(why);
        }
        match &layer.kind {
            _ if !layer.shown => Err("This layer is hidden: show it to move it"),
            Kind::Received(received) if received.lies().is_waiting() => Err(NO_PICTURE),
            Kind::Received(received) => Ok((layer.id, received.lies())),
            _ => Err("This version moves only layers that come from another canvas"),
        }
    }

    /// The same without the reason.
    pub fn placed(&self) -> Option<(Id, Lies)> {
        self.placing().ok()
    }

    /// Takes hold of the current layer. None when the press is beside it.
    pub fn hold(&self, at: [f32; 2], zoom: f32) -> Result<Option<Moving>, &'static str> {
        let (layer, was) = self.placing()?;
        Ok(grip_at(&was, at, zoom).map(|grip| Moving { layer, was, grip, from: at }))
    }

    /// Lays the layer where the pointer drags it. This is no step yet.
    pub fn drag_to(&mut self, moving: &Moving, at: [f32; 2], keys: Keys) {
        let lies = place::dragged(&moving.was, moving.grip, moving.from, at, keys);
        if self.placed() != Some((moving.layer, lies)) {
            self.painting.change(false, |layers| layers.place_received(moving.layer, lies));
        }
    }

    /// Puts it back where it was.
    pub fn put_back(&mut self, moving: &Moving) {
        self.painting.change(false, |layers| layers.place_received(moving.layer, moving.was));
    }
}

impl Paint {
    /// What the Move tool would take hold of at a place on screen, or holds.
    pub(crate) fn grip(&self, canvas: Place, sheet: &Sheet, at: Pos2) -> Option<Grip> {
        if let Some(Does::Move(moving)) = self.drag.as_ref().filter(|drag| drag.canvas == canvas).map(|drag| &drag.does) {
            return Some(moving.grip);
        }
        let to = sheet.view.to_picture(at);
        grip_at(&self.canvases.get(&canvas)?.placed()?.1, [to.x, to.y], sheet.view.zoom)
    }

    /// The part of the box that is outside the canvas takes the pointer too, or a layer that is larger than its canvas could not
    /// be made smaller. Only what is under the pointer does, so that everything else there can still be used.
    pub(crate) fn outside(&self, ui: &mut Ui, canvas: Place, sheet: &Sheet) -> Option<Response> {
        let window = ui.ctx().viewport_id();
        let (at, tool) = (Pointer::of(ui.ctx()).pos?, sheet.tool.as_ref()?);
        let is_held = self.has_hand_on(canvas, window);
        let room = sheet.view.rect;
        if !is_held && (tool.interact_rect.contains(at) || !room.contains(at)) {
            return None;
        }
        let is_on = if let Some(boxed) = self.boxed.as_ref().filter(|boxed| boxed.canvas == canvas) {
            boxed.takes(&sheet.view, at)
        } else if let Some(frame) = self.frame_on(canvas) {
            frame.handle_at(&sheet.view, at).is_some()
        } else if self.kit.tool() == Tool::Move {
            self.takes_layer(canvas, sheet, at)
        } else {
            return None;
        };
        if !is_on && !is_held {
            return None;
        }
        let mut all = ui.new_child(UiBuilder::new().max_rect(room).id_salt((canvas, "outside")));
        all.set_clip_rect(room);
        let under = Rect::from_center_size(at, Vec2::splat(GRAB));
        Some(by_hand::at(&all, under, WidgetId::unique((canvas, "box", window)), Sense::click_and_drag(), "Box of the layer"))
    }

    /// Whether the Move tool takes hold of the box of the current layer there, beside the canvas.
    fn takes_layer(&self, canvas: Place, sheet: &Sheet, at: Pos2) -> bool {
        let Some((_, lies)) = self.canvases.get(&canvas).and_then(Sheets::placed) else { return false };
        match self.grip(canvas, sheet, at) {
            Some(Grip::Move | Grip::Scale(_)) => true,
            // Not the whole way round it: a click beside the canvas leaves it.
            Some(Grip::Turn) => CORNERS.into_iter().any(|corner| {
                let [x, y] = place::turn_handle(&lies, corner, TURN_OUT / sheet.view.zoom);
                sheet.view.to_screen(pos2(x, y)).distance(at) <= GRAB
            }),
            None => false,
        }
    }

    /// Draws the box round the current layer.
    pub(crate) fn draw_box(&self, ui: &Ui, canvas: Place, sheet: &Sheet) {
        if self.kit.tool() != Tool::Move || !sheet.is_open || self.boxed_on(canvas) {
            return;
        }
        let Some((_, lies)) = self.canvases.get(&canvas).and_then(Sheets::placed) else { return };
        // It goes past the edge of the canvas, where `ui` shows nothing.
        let p = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(sheet.view.rect);
        let on_screen = |[x, y]: [f32; 2]| sheet.view.to_screen(pos2(x, y));
        let corners: Vec<Pos2> = lies.corners.map(on_screen).into();
        let turns = CORNERS.map(|corner| on_screen(place::turn_handle(&lies, corner, TURN_OUT / sheet.view.zoom)));
        draw_handles(&p, corners, &HANDLES.map(|way| on_screen(place::handle(&lies, way))), &turns);
    }
}

/// Draws the outline of a box, the handles to pull it at, and those to turn it with.
pub(crate) fn draw_handles(p: &Painter, outline: Vec<Pos2>, handles: &[Pos2], turns: &[Pos2]) {
    for (width, ink) in [(UNDER, BACKGROUND), (LINE, ACCENT)] {
        p.add(Shape::closed_line(outline.clone(), Stroke::new(width, ink)));
    }
    for at in handles {
        let at = Rect::from_center_size(*at, Vec2::splat(2.0 * HANDLE));
        p.rect_filled(at.expand(1.0), 0.0, BACKGROUND);
        p.rect_filled(at, 0.0, TEXT);
    }
    for at in turns {
        p.circle_filled(*at, TURN + 1.0, BACKGROUND);
        p.circle_filled(*at, TURN, TEXT);
    }
}

/// Worked out from the corners of a box, a whole number comes out a hair beside it and would show as "-15.0": to a thousandth.
pub(crate) fn tidy(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0
}

/// Where the layer lies, in numbers, and what else can be done with its box. All of it stays there when nothing can be moved, and
/// says why.
pub(crate) fn box_values(ui: &mut Ui, mut sheets: Option<&mut Sheets>) {
    let placing = sheets.as_ref().map_or(Err("Click in a canvas first"), |sheets| sheets.placing());
    let (is_on, why) = (placing.is_ok(), placing.err().unwrap_or_default());
    // Any size will do to show what is off.
    let lies = placing.map_or_else(|_| Lies::plain([1, 1]), |(_, lies)| lies);
    let pixels = lies.size.map(|side| side as f32);
    let now = stands(&lies);
    let corner = [0, 1].map(|n| tidy(now.middle[n] - now.size[n] / 2.0));
    let (mut at, mut percent, mut turn) = (corner, [0, 1].map(|n| tidy(now.size[n] / pixels[n] * 100.0)), tidy(now.turn));
    let was = turn;
    let mut new = None;
    let value = |ui: &mut Ui, value: &mut f32, before: &str, unit: &str, name: &str| {
        Number::new(value, name).before(before).unit(unit).most_decimals(1).on_if(is_on).why_off(why).show(ui).changed()
    };
    let is_moved = value(ui, &mut at[0], "X ", "", "Left edge, in pixels") | value(ui, &mut at[1], "Y ", "", "Top edge, in pixels");
    if is_moved {
        new = Some(place::moved(&lies, [at[0] - corner[0], at[1] - corner[1]]));
    }
    if value(ui, &mut percent[0], "W ", " %", "Width, of that of the picture")
        | value(ui, &mut percent[1], "H ", " %", "Height, of that of the picture")
    {
        new = Some(place::sized(&lies, [0, 1].map(|n| percent[n] / 100.0 * pixels[n])));
    }
    if value(ui, &mut turn, "Turn ", "°", "Turn, in degrees") {
        new = Some(place::turned(&lies, turn - was));
    }
    for (icon, name, left_right) in [(Icon::Mirror, "Mirror left to right", true), (Icon::MirrorDown, "Mirror top to bottom", false)] {
        if Button::icon(icon, name).on_if(is_on).why_off(why).show(ui).clicked() {
            new = Some(place::mirrored(&lies, left_right));
        }
    }
    let mut smooth = lies.smooth;
    let tip = "Scales and turns it smoothly. Off, every pixel keeps its edges, for pixel art";
    if Button::icon(Icon::Blend, "Smooth").tip(tip).switches(&mut smooth).on_if(is_on).why_off(why).show(ui).changed() {
        new = Some(Lies { smooth, ..lies });
    }
    if let (Some(sheets), Ok((id, _)), Some(lies)) = (&mut sheets, placing, new) {
        let held = ui.input(|i| i.pointer.any_down()).then_some(ui.ctx().viewport_id());
        // What could refuse it was asked above.
        let _ = sheets.act(Act::Place(id, lies), held);
    }
}
