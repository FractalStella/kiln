//! The Layer settings panel: how a fill layer is filled, what a correction layer corrects, and the effects round a layer.
use super::layer_menu::{FOLLOWS, NO_SETTINGS};
use crate::correction_form::{Tones, tones_of};
use crate::layer_acts::Act;
use crate::module::{Paint, Sheets};
use crate::setting_form;
use egui::{ScrollArea, Ui, Vec2};
use kiln_controls::message::{empty_note, note};
use kiln_controls::tip::group_on_if;
use kiln_controls::{Button, DropDown, Slider, Tick, colour};
use kiln_layers::correction::Correction;
use kiln_layers::effects::{Effects, Glow, Outline, Shadow};
use kiln_layers::fill::{Fill, Pattern};
use kiln_layers::wiggle::Wiggle;
use kiln_layers::{Kind, Layer, Layers, Made, Pixel};
use kiln_look::Icon;
use kiln_look::colours::INFO;
use kiln_look::sizes::gap;
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint_nodes::correction_of;
use kiln_window::Requests;

/// The largest cell of a pattern, in pixels.
const MOST_CELL: u32 = 512;

/// The tones of what is under a correction layer.
#[derive(Default)]
pub(crate) struct Under {
    made: Made,
    counted: Option<(Place, Id, Layers, Box<Tones>)>,
}

impl Under {
    /// They stay as they were while something is held: to count them takes a picture of the layers.
    fn tones(&mut self, canvas: Place, id: Id, layers: &Layers, is_held: bool) -> &Tones {
        let is_right = |(of, layer, was, _): &(Place, Id, Layers, Box<Tones>)| (*of, *layer) == (canvas, id) && (is_held || was == layers);
        if !self.counted.as_ref().is_some_and(is_right) {
            let tones = tones_of(&layers.picture_under(&mut self.made, id));
            self.counted = Some((canvas, id, layers.clone(), Box::new(tones)));
        }
        let (.., tones) = self.counted.as_ref().expect("it was counted just now");
        tones
    }
}

impl Paint {
    pub(crate) fn settings_panel(&mut self, ui: &mut Ui, canvas: Place, kiln: &mut Requests) {
        let Some(sheets) = self.canvases.get(&canvas) else { return };
        let Some(layer) = sheets.layer().and_then(|id| sheets.painting.layers().get(id)).cloned() else { return };
        let (inks, fills) = (self.kit.pixels(), self.kit.fills());
        let under = &mut self.layer_list.under;
        let mut acts = vec![];
        ScrollArea::vertical().id_salt("paint_layer_settings").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::S).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(gap::S);
                // The fields that open belong to this layer.
                ui.push_id(layer.id, |ui| match &layer.kind {
                    Kind::Correction(_) if layer.from.is_some() => {
                        note(ui, INFO, FOLLOWS);
                        if Button::new("Make it mine").with_icon(Icon::Edit).show(ui).clicked() {
                            acts.push(Act::ToPaint);
                        }
                    }
                    Kind::Correction(Correction::Invert) => empty_note(ui, Icon::Sliders, &layer.name, NO_SETTINGS),
                    Kind::Correction(correction) => {
                        acts.extend(correction_form(ui, canvas, sheets, (layer.id, correction), under, fills));
                    }
                    Kind::Rulers(_) => empty_note(ui, Icon::Measure, &layer.name, "Its rulers are changed on the canvas"),
                    _ => {
                        if let Kind::Fill(filled) = &layer.kind {
                            fill_form(ui, filled.fill(), inks, &mut acts);
                            ui.separator();
                        }
                        effects_form(ui, &layer, &mut acts);
                    }
                });
            });
        });
        let held = ui.input(|i| i.pointer.any_down()).then_some(ui.ctx().viewport_id());
        for act in acts {
            self.act_on(canvas, act, held, kiln);
        }
    }
}

fn correction_form(
    ui: &mut Ui,
    canvas: Place,
    sheets: &Sheets,
    (id, correction): (Id, &Correction),
    under: &mut Under,
    fills: [[u8; 3]; 2],
) -> Option<Act> {
    let (kind, mut node) = setting_form::node_of(correction)?;
    let is_held = ui.input(|i| i.pointer.any_down());
    let tones = setting_form::shows_tones(kind.key).then(|| under.tones(canvas, id, sheets.painting.layers(), is_held));
    let mut new = if setting_form::show(ui, kind, &mut node, tones, fills) { correction_of(kind, &node) } else { None };
    let usual = Correction::new(kind.key);
    let reset = Button::new("Reset").with_icon(Icon::Reset).tip("Puts these settings back to how they started");
    if reset.on_if(usual.as_ref() != Some(correction)).why_off("Nothing is changed yet").show(ui).clicked() {
        new = usual;
    }
    new.filter(|new| new != correction).map(|new| Act::SetCorrection(Box::new(new)))
}

fn fill_form(ui: &mut Ui, fill: Fill, inks: [Pixel; 2], acts: &mut Vec<Act>) {
    let (mut new, has_two) = (fill, fill.pattern != Pattern::Solid);
    let why = "One colour has nothing between its marks";
    DropDown::new("Pattern", "").width(ui.available_width()).pick(ui, &mut new.pattern, &Pattern::ALL.map(|(key, _, name)| (key, name)));
    ui.horizontal(|ui| {
        colour::button(ui, &mut new.ink, "Colour");
        ui.label("Colour");
        group_on_if(ui, has_two, why, |ui| {
            colour::button(ui, &mut new.paper, "Colour between the marks");
            ui.label("Between");
        });
    });
    let cell = Slider::new(&mut new.cell, 1..=MOST_CELL, "Cell").name_inside().unit(" px").logarithmic();
    cell.on_if(has_two).why_off(why).show(ui);
    if Button::new("Use the brush colours").with_icon(Icon::Brush).show(ui).clicked() {
        [new.ink, new.paper] = inks;
    }
    if new != fill {
        acts.push(Act::SetFill(new));
    }
    let tip = "Keeps the picture and drops the settings, so that every tool works on it";
    if Button::new("Turn into paint").with_icon(Icon::Pixels).tip(tip).show(ui).clicked() {
        acts.push(Act::ToPaint);
    }
}

/// A switch of an effect, with the colour that it has.
fn head(ui: &mut Ui, is_on: bool, name: &str, tip: &str, ink: Option<&mut Pixel>) -> bool {
    ui.horizontal(|ui| {
        let mut on = is_on;
        Tick::new(&mut on, name).tip(tip).show(ui);
        if let Some(ink) = ink {
            colour::button(ui, ink, &format!("Colour: {}", name.to_lowercase()));
        }
        on
    })
    .inner
}

fn effects_form(ui: &mut Ui, layer: &Layer, acts: &mut Vec<Act>) {
    let mut new = layer.effects.clone();
    let size = 1..=Effects::MOST_SIZE;
    let pixels = |slider: Slider, ui: &mut Ui| _ = slider.name_inside().unit(" px").show(ui);

    let has_outline = !new.outlines.is_empty();
    if head(ui, has_outline, "Outline", "A line round the paint", new.outlines.first_mut().map(|first| &mut first.colour)) != has_outline {
        new.outlines = if has_outline { vec![] } else { vec![Outline::default()] };
    }
    let (count, mut removed) = (new.outlines.len(), None);
    for (n, outline) in new.outlines.iter_mut().enumerate() {
        ui.push_id(("outline", n), |ui| {
            // The first has its colour beside the switch.
            if n > 0 {
                ui.horizontal(|ui| {
                    colour::button(ui, &mut outline.colour, &format!("Colour of line {}", n + 1));
                    ui.label(format!("Line {}", n + 1));
                    if Button::icon(Icon::Delete, format!("Remove line {}", n + 1)).small().show(ui).clicked() {
                        removed = Some(n);
                    }
                });
            }
            pixels(Slider::new(&mut outline.size, size.clone(), "Width"), ui);
        });
    }
    removed.into_iter().for_each(|n| _ = new.outlines.remove(n));
    if has_outline {
        let more = Button::new("One more line").with_icon(Icon::Plus).tip("Round the others, in a colour of its own");
        let why = format!("There are at most {}", Effects::MOST_OUTLINES);
        if more.on_if(count < Effects::MOST_OUTLINES).why_off(why).show(ui).clicked() {
            new.add_outline();
        }
    }
    ui.separator();

    let has_shadow = new.shadow.is_some();
    if head(ui, has_shadow, "Shadow", "The shape of the paint, below it", new.shadow.as_mut().map(|shadow| &mut shadow.colour))
        != has_shadow
    {
        new.shadow = (!has_shadow).then(Shadow::default);
    }
    if let Some(Shadow { moved: [right, down], blur, .. }) = &mut new.shadow {
        let far = -Effects::MOST_MOVED..=Effects::MOST_MOVED;
        pixels(Slider::new(right, far.clone(), "To the right"), ui);
        pixels(Slider::new(down, far, "Down"), ui);
        pixels(Slider::new(blur, 0..=Effects::MOST_SIZE, "Softness"), ui);
    }
    ui.separator();

    let has_glow = new.glow.is_some();
    if head(ui, has_glow, "Glow", "Light round the paint", new.glow.as_mut().map(|glow| &mut glow.colour)) != has_glow {
        new.glow = (!has_glow).then(Glow::default);
    }
    if let Some(glow) = &mut new.glow {
        pixels(Slider::new(&mut glow.size, size, "Reach"), ui);
    }
    // What is in a folder shakes by itself.
    if !layer.is_folder() {
        ui.separator();
        group_on_if(ui, !layer.clipped, "A clipped layer moves with the layer that it is clipped to", |ui| {
            let has_wiggle = new.wiggle.is_some();
            if head(ui, has_wiggle, "Wiggle", "The lines shake, as if drawn again and again", None) != has_wiggle {
                new.wiggle = (!has_wiggle).then(Wiggle::default);
            }
            if let Some(wiggle) = &mut new.wiggle {
                pixels(Slider::new(&mut wiggle.amount, 1..=Wiggle::MOST, "Amount"), ui);
                pixels(Slider::new(&mut wiggle.size, Wiggle::SIZES, "Length of a wave"), ui);
            }
        });
        ui.separator();
        let apply = Button::new("Turn the effects into paint").with_icon(Icon::Pixels).tip("They no longer follow what is painted");
        if apply.on_if(layer.effects.is_drawn()).why_off("It has no outline, shadow or glow").show(ui).clicked() {
            acts.push(Act::ApplyEffects);
        }
    }
    if new != layer.effects {
        acts.push(Act::SetEffects(new));
    }
}
