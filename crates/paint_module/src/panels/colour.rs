//! The Colour panel: the wheel with the two colours in its corner, the values under it, the colours that were painted with last,
//! and sliders that are folded away. It has the only pair of colours in Paint.
use crate::actions::{ACTIONS, SWAP};
use crate::kit::Kit;
use crate::module::Paint;
use egui::{Align2, Color32, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use kiln_controls::choice::{self, Choice};
use kiln_controls::colour::wheel::{self, Shape};
use kiln_controls::colour::{Press, Swatches, swatch, values};
use kiln_controls::section::Fold;
use kiln_controls::{Button, Slider, by_hand, tip};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, DOCK, GROUP_2, GROUP_4, SEPARATOR, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BORDER, CONTROL, ICON, ICON_BUTTON, SELECTED_EDGE, gap, text};

/// The second colour looks out from under the first: this much down and to the right, and a little smaller.
const SECOND_AT: f32 = 14.0;
const SECOND: f32 = 20.0;
/// The wheel keeps at least this size while there is room for every panel, and in a column that is too short it goes down to
/// the other, where the buttons in its corners still fit beside it.
const WHEEL_LEAST: f32 = 128.0;
const WHEEL_TIGHT: f32 = 88.0;
/// About how large the swatches are. A row of them fills the panel.
const SWATCH: f32 = 24.0;
/// The colours painted with last: their row with the gap over it, and the icon before them.
const RECENT: f32 = gap::XS + SWATCH + gap::S;
const RECENT_ICON: f32 = ICON + gap::S;
/// The heading of the folded sliders.
const HEADING: f32 = 40.0;
/// What is under the wheel, without the sliders and with their heading.
const UNDER: f32 = gap::M + CONTROL + RECENT;
/// The least height of the panel, and what it has to do with in a short column.
pub(crate) const LEAST: f32 = WHEEL_LEAST + UNDER + gap::M * 2.0;
pub(crate) const TIGHT: f32 = WHEEL_TIGHT + UNDER + gap::M * 2.0;
/// Between the ring of a colour and its swatch.
const RING: f32 = SELECTED_EDGE + BORDER;
/// How thick the button for the shape of the wheel draws it.
const MARK: f32 = 1.5;

/// Colours that go well with one hue: how far round the wheel each is.
const HARMONIES: [(Icon, &str, &str, &[f32]); 4] = [
    (Icon::Blend, "Pair", "The hue across the wheel", &[0.5]),
    (Icon::Scatter, "Near", "The hues on either side", &[-1.0 / 12.0, 1.0 / 12.0]),
    (Icon::Polygon, "Triad", "Three hues that are evenly apart", &[1.0 / 3.0, 2.0 / 3.0]),
    (Icon::Kaleidoscope, "Split", "The two hues beside the one across", &[5.0 / 12.0, 7.0 / 12.0]),
];

/// The side of the wheel in a panel of this size: never so large that what is under it is cut.
pub(crate) fn wheel_side(room: Vec2) -> f32 {
    let with_sliders = room.y - UNDER - HEADING;
    let most = if with_sliders >= WHEEL_LEAST { with_sliders } else { room.y - UNDER };
    room.x.min(most).max(WHEEL_TIGHT)
}

/// The side of swatches near [`SWATCH`] of which a whole number fills a row this wide, and that number.
pub(crate) fn swatch_side(width: f32) -> (f32, usize) {
    let count = ((width + gap::XS) / (SWATCH + gap::XS)).floor().max(1.0);
    // Rounded down, so that the last one always stays in the row.
    (((width - gap::XS * (count - 1.0)) / count).floor().max(1.0), count as usize)
}

impl Paint {
    pub(crate) fn colour_panel(&mut self, ui: &mut Ui) {
        let kit = &mut self.kit;
        let high = ui.available_height() - gap::M * 2.0;
        ScrollArea::vertical().id_salt("paint_colour").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // It was changed elsewhere: by the picker, by a swatch.
                if let Some(colour) = kit.colours[0] {
                    wheel::follow(&mut kit.wheel, colour);
                }
                let side = wheel_side(vec2(ui.available_width(), high));
                let mut is_new = round_the_wheel(ui, kit, side);
                ui.add_space(gap::M);
                is_new |= values(ui, &mut kit.wheel, false).is_some();
                if is_new {
                    kit.colours[0] = Some(wheel::rgb_from_hsv(kit.wheel));
                }
                recent(ui, kit);
                let sliders = Fold::new("Sliders").id("paint_colour_sliders").tip("Hue, red, green and blue, and colours that go together");
                sliders.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = gap::S;
                    sliders_of(ui, kit);
                });
            });
        });
    }
}

/// The wheel in the middle, and in the corners that it leaves free the two colours, see-through and its shape.
fn round_the_wheel(ui: &mut Ui, kit: &mut Kit, side: f32) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
    let part = |ui: &mut Ui, at: Rect, name: &str, add: &mut dyn FnMut(&mut Ui)| {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(at).id_salt(name));
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        add(&mut ui);
    };
    let corner = |align: Align2| align.align_size_within_rect(Vec2::splat(ICON_BUTTON), area);
    let mut turned = false;
    part(ui, Rect::from_center_size(area.center(), Vec2::splat(side)), "wheel", &mut |ui| {
        turned = wheel::wheel(ui, &mut kit.wheel, kit.shape, side);
    });
    let pair = Rect::from_min_size(area.min, Vec2::splat(SECOND_AT + SECOND));
    part(ui, pair, "pair", &mut |ui| two_colours(ui, kit));
    let swap = Rect::from_min_size(pos2(area.left(), pair.bottom()), Vec2::splat(ICON_BUTTON));
    part(ui, swap, "swap", &mut |ui| {
        if ACTIONS.as_button(ui.ctx(), SWAP).show(ui).clicked() {
            kit.colours.swap(0, 1);
        }
    });
    part(ui, corner(Align2::LEFT_BOTTOM), "clear", &mut |ui| see_through(ui, kit));
    part(ui, corner(Align2::RIGHT_TOP), "shape", &mut |ui| shape(ui, kit));
    turned
}

/// The first colour over the second.
fn two_colours(ui: &mut Ui, kit: &mut Kit) {
    let at = ui.max_rect().min;
    let front = Rect::from_min_size(at, Vec2::splat(ICON_BUTTON));
    let back = Rect::from_min_size(at + Vec2::splat(SECOND_AT), Vec2::splat(SECOND));
    let ring = |ui: &Ui, rect: Rect, width: f32, ink: Color32, colour: Option<[u8; 3]>| {
        ui.painter().rect_filled(rect, gap::S, DOCK);
        ui.painter().rect_stroke(rect, gap::S, Stroke::new(width, ink), StrokeKind::Inside);
        swatch(ui.painter(), rect.shrink(RING), Some(seen(colour)));
    };
    let id = ui.scope_id();
    let second = by_hand::at(ui, back, id.with("second"), Sense::click(), "Second colour");
    ring(ui, back, BORDER, SEPARATOR, kit.colours[1]);
    // After the second one, so that a click on what they share is for the first.
    let first = by_hand::at(ui, front, id.with("first"), Sense::click(), "Colour");
    ring(ui, front, SELECTED_EDGE, ACCENT, kit.colours[0]);
    tip::titled(first, "Colour", "Paints with the left button or the pen. The wheel changes it");
    if tip::titled(second, "Second colour", "Paints with the right button. Click to swap the two").clicked() {
        kit.colours.swap(0, 1);
    }
}

/// A colour for a swatch: see-through shows as squares.
fn seen(colour: Option<[u8; 3]>) -> [u8; 4] {
    colour.map_or([0; 4], |[r, g, b]| [r, g, b, 255])
}

/// Makes the first colour see-through, so that every brush takes paint away, or gives back the one of before.
fn see_through(ui: &mut Ui, kit: &mut Kit) {
    let mut on = kit.colours[0].is_none();
    let draw = |p: &egui::Painter, at: egui::Pos2, _: Color32| {
        swatch(p, Rect::from_center_size(at, Vec2::splat(ICON)), Some([0; 4]));
    };
    let about = "Every brush takes paint away with it. Click again to paint with the colour";
    let button = Button::icon(Icon::Clear, "See-through").drawn(draw).tip(about).switches(&mut on);
    if button.show(ui).changed() {
        kit.colours[0] = (!on).then(|| wheel::rgb_from_hsv(kit.wheel));
    }
}

/// One button that shows the shape in the ring, and changes it.
fn shape(ui: &mut Ui, kit: &mut Kit) {
    let now = kit.shape;
    let (is, other) = if now == Shape::Square { ("Square", "triangle") } else { ("Triangle", "square") };
    let draw = move |p: &egui::Painter, at: egui::Pos2, ink: Color32| {
        let (half, line) = (ICON / 2.0 - gap::XS, Stroke::new(MARK, ink));
        match now {
            Shape::Square => _ = p.rect_stroke(Rect::from_center_size(at, Vec2::splat(half * 2.0)), 0.0, line, StrokeKind::Inside),
            // It points where that of the wheel does.
            Shape::Triangle => {
                let corners = vec![at + vec2(half, 0.0), at + vec2(-half, -half), at + vec2(-half, half)];
                p.add(egui::Shape::closed_line(corners, line));
            }
        }
    };
    let button = Button::icon(Icon::Polygon, format!("Shape in the wheel: {is}")).drawn(draw);
    if button.tip(format!("Click for a {other}")).show(ui).clicked() {
        kit.shape = if now == Shape::Square { Shape::Triangle } else { Shape::Square };
    }
}

fn press(kit: &mut Kit, pressed: Option<Press>) {
    match pressed {
        Some(Press::Pick(colour)) => kit.colours[0] = Some(colour),
        Some(Press::Second(colour)) => kit.colours[1] = Some(colour),
        Some(Press::Remove(_) | Press::Change(..) | Press::Give(_) | Press::Move(..)) | None => {}
    }
}

/// One row with the colours that were painted with last. It keeps its room when there are none, so nothing moves later.
fn recent(ui: &mut Ui, kit: &mut Kit) {
    let end = ui.cursor().top() + RECENT;
    ui.add_space(gap::XS);
    let (side, fits) = swatch_side(ui.available_width() - RECENT_ICON);
    let pressed = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (mark, resp) = ui.allocate_exact_size(vec2(RECENT_ICON, side), Sense::hover());
            Icon::History.draw(ui.painter(), pos2(mark.left() + ICON / 2.0, mark.center().y), TEXT_MUTED);
            tip::titled(resp, "Recent colours", "The ones that you painted with last");
            Swatches::new(&kit.recent[..fits.min(kit.recent.len())], side).picked(kit.colours[0]).second().show(ui)
        })
        .inner;
    press(kit, pressed);
    ui.add_space((end - ui.cursor().top()).max(0.0));
}

fn sliders_of(ui: &mut Ui, kit: &mut Kit) {
    let mut is_new = false;
    let [hue, saturation, value] = &mut kit.wheel;
    for (part, most, unit, name, icon) in [
        (hue, 360.0, "°", "Hue", Icon::Radial),
        (saturation, 100.0, " %", "Saturation", Icon::Opacity),
        (value, 100.0, " %", "Value", Icon::Light),
    ] {
        let mut shown = *part * most;
        if Slider::new(&mut shown, 0.0..=most, name).name_inside().unit(unit).decimals(0).icon(icon, GROUP_2).show(ui).changed() {
            *part = shown / most;
            is_new = true;
        }
    }
    if is_new {
        kit.colours[0] = Some(wheel::rgb_from_hsv(kit.wheel));
    }
    ui.add_space(gap::S);
    let mut rgb = kit.colours[0].unwrap_or_else(|| wheel::rgb_from_hsv(kit.wheel));
    let mut is_new = false;
    for (part, name) in rgb.iter_mut().zip(["Red", "Green", "Blue"]) {
        is_new |= Slider::new(part, 0..=255, name).name_inside().icon(Icon::Eyedropper, GROUP_4).show(ui).changed();
    }
    if is_new {
        kit.colours[0] = Some(rgb);
        wheel::follow(&mut kit.wheel, rgb);
    }
    ui.add_space(gap::S);
    ui.label(egui::RichText::new("Colours that go with it").size(text::SMALL).color(TEXT_SECONDARY));
    kit.harmony = kit.harmony.min(HARMONIES.len() - 1);
    let choices: Vec<Choice<usize>> =
        HARMONIES.iter().enumerate().map(|(place, (icon, name, about, _))| Choice::icon(place, *icon, name).tip(about)).collect();
    choice::even_row(ui, &mut kit.harmony, &choices);
    let [hue, saturation, value] = kit.wheel;
    let turned = |by: &f32| wheel::rgb_from_hsv([(hue + by).rem_euclid(1.0), saturation, value]);
    let colours: Vec<[u8; 3]> = HARMONIES[kit.harmony].3.iter().map(turned).collect();
    let pressed = Swatches::new(&colours, CONTROL).second().show(ui);
    press(kit, pressed);
}
