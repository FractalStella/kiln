//! A layer in the list: its eye, its picture and that of its mask, how it is mixed over its name, and its marks.
use super::drag::Listed;
use super::layers::mode_of;
use super::thumbs::Thumbs;
use crate::layer_acts::{Act, Switch};
use crate::panels::layer_menu::{self, About, Did};
use egui::{Color32, Id as WidgetId, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_controls::list::row::{INDENT, PICTURE, Part, Row, picture, rename};
use kiln_controls::menu;
use kiln_controls::{Button, button, by_hand, tip};
use kiln_layers::{Kind, Layer, Layers};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, GROUP_5, GROUP_6, TEXT, TEXT_MUTED, TEXT_SECONDARY, WARNING};
use kiln_look::sizes::{ICON, ROW_TALL, gap};

/// Pictures are made this much larger than they show, for screens with small pixels.
const SHARP: u32 = 2;
/// The strip of colour at the side of the picture of a layer that is shown in one colour.
const STRIP: f32 = 4.0;
/// The line from a clipped layer to the one it is clipped to, and half the width of its arrow.
const LINE: f32 = 2.0;
const ARROW: f32 = 4.0;

/// What a row shows.
pub(crate) struct Facts<'a> {
    pub layers: &'a Layers,
    pub layer: &'a Layer,
    /// It is painted on.
    pub is_current: bool,
    /// It is one of several that are picked.
    pub is_picked: bool,
    pub about: About,
    pub is_folded: bool,
    /// Why it cannot be painted on.
    pub refuses: Option<&'static str>,
    /// For one that comes by a wire: what the user calls that which it comes from, or None when that is not there.
    pub source: Option<Option<String>>,
}

pub(crate) struct Shown {
    pub row: Response,
    pub did: Vec<Did>,
}

/// How many steps in it stands: one for each folder, and one for what is clipped.
fn steps(facts: &Facts) -> usize {
    let folders: Vec<&Layer> = facts.layers.folders_of(facts.layer.id).collect();
    folders.len() + folders.iter().filter(|folder| folder.clipped).count() + usize::from(facts.layer.clipped)
}

/// Where its level begins. The step of a clipped layer is no level: what lands beside it is in line with what it is clipped to.
pub(crate) fn level(facts: &Facts) -> f32 {
    (steps(facts) - usize::from(facts.layer.clipped)) as f32 * INDENT
}

pub(crate) fn show(ui: &mut Ui, facts: &Facts, thumbs: &mut Thumbs, mut naming: Option<&mut String>) -> Shown {
    let (layer, ctx) = (facts.layer, ui.ctx().clone());
    let mut did = vec![];
    let id = WidgetId::unique(("paint_layer", layer.id, ctx.viewport_id()));
    let mixed = format!("{} % · {}", (layer.opacity * 100.0).round(), mode_of(layer));
    let look = match &facts.source {
        Some(Some(name)) => format!("{name} · {mixed}"),
        Some(None) => format!("Missing · {mixed}"),
        None => mixed,
    };
    let is_plain = layer.opacity == 1.0 && layer.blend == kiln_base::blend::Blend::Normal;
    let quiet = if is_plain || !layer.shown { TEXT_MUTED } else { TEXT_SECONDARY };
    let side = PICTURE as u32 * SHARP;
    let mut row = Row::new(id, &layer.name)
        .above(&look, quiet)
        .height(ROW_TALL)
        .depth(steps(facts))
        .selected(facts.is_current)
        .marked(facts.is_picked)
        .ink(if layer.shown { TEXT } else { TEXT_MUTED })
        .renaming(naming.is_some());
    if layer.is_folder() {
        row = row.fold(Some(!facts.is_folded));
    }
    let shown = row.show(ui, |ui, part| match part {
        Part::Eye => {
            let mut is_shown = layer.shown;
            let resp = button::eye(ui, &mut is_shown, if layer.shown { "Hide" } else { "Show" });
            let resp = resp.on_hover_text("Alt-click shows it alone, and then the others again");
            if resp.clicked() {
                let alone = ui.input(|i| i.modifiers.alt);
                did.push(Did::Act(if alone { Act::ShowAlone(layer.id) } else { Act::Show(layer.id) }));
            }
        }
        Part::Picture => {
            mark_of(ui, facts);
            if let Kind::Folder { isolated } = layer.kind {
                let mut on = isolated;
                let button = Button::icon(Icon::Group, "Isolate")
                    .tip("What is in the folder is mixed on its own first. Off, it passes through to what is below")
                    .small();
                if button.switches(&mut on).show(ui).changed() {
                    did.push(Did::Menu(Act::Switch(Switch::Isolated)));
                }
            }
            let small = thumbs.layer(&ctx, layer, side).map(|picture| (picture.id(), picture.resolution_vec2()));
            let has_none = small.is_none();
            let at = picture(ui, small);
            let (icon, ink, kind) = kind_of(layer);
            if has_none {
                icon.draw(ui.painter(), at.rect.center(), ink);
            }
            if let Some([r, g, b]) = layer.tint {
                let strip = egui::Rect::from_min_size(at.rect.min, vec2(STRIP, at.rect.height()));
                ui.painter().rect_filled(strip, 0.0, Color32::from_rgb(r, g, b));
            }
            at.on_hover_text(kind);
            if let Some(mask) = &layer.mask {
                let small = thumbs.mask(&ctx, layer, side).map(|picture| (picture.id(), picture.resolution_vec2()));
                let at = picture(ui, small);
                if !mask.on {
                    let cross = Stroke::new(LINE, TEXT);
                    ui.painter().line_segment([at.rect.left_top(), at.rect.right_bottom()], cross);
                    ui.painter().line_segment([at.rect.right_top(), at.rect.left_bottom()], cross);
                }
                mask_hit(ui, facts, mask.on, &at, &mut did);
            }
        }
        Part::Name => {
            if let Some(words) = &mut naming
                && let Some(name) = rename(ui, id.with("name"), words, &layer.name)
            {
                did.push(Did::Named(name));
            }
        }
        Part::Marks => marks(ui, facts, &mut did),
    });
    if shown.fold_clicked {
        did.push(Did::Fold);
    }
    menu::right_click(&shown.row, |ui| layer_menu::show(ui, (facts.layers, layer), &facts.about, &mut did));
    if shown.row.double_clicked() {
        did.push(Did::Rename);
    } else if shown.row.clicked() {
        did.push(Did::Click(ui.input(|i| i.modifiers)));
    }
    let row = shown.row.on_hover_ui(|ui| tip::card(ui, &layer.name, "", &look, ""));
    Shown { row, did }
}

/// What a click on the picture of a mask does, and the ring round it while it is painted on.
fn mask_hit(ui: &Ui, facts: &Facts, is_on: bool, at: &Response, did: &mut Vec<Did>) {
    let (id, is_painted) = (facts.layer.id, facts.is_current && facts.about.is_on_mask);
    if is_painted {
        ui.painter().rect_stroke(at.rect, 0.0, Stroke::new(LINE, ACCENT), StrokeKind::Inside);
    }
    let hit = at.interact(Sense::click());
    by_hand::say_chosen(ui, &hit, "Mask", is_painted);
    if hit.clicked() {
        let keys = ui.input(|i| i.modifiers);
        did.push(match keys {
            _ if keys.shift => Did::Act(Act::MaskOn(id)),
            _ if keys.command => Did::SelectMask(id),
            _ if keys.alt => Did::MaskAlone,
            _ => Did::PaintMask(true),
        });
    }
    let now = match (is_painted, is_on) {
        (_, false) => "Its mask, which is off",
        (true, _) => "Its mask, which is painted on now",
        _ => "Its mask: it hides the layer where it is dark",
    };
    hit.on_hover_text(format!(
        "{now}\nClick to paint on it, Alt-click to see it alone, Shift-click to turn it on or off, Ctrl-click to select from it"
    ));
}

/// The brush on the layer that is painted on, and a tick on the others that are picked.
fn mark_of(ui: &mut Ui, facts: &Facts) {
    let (slot, resp) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
    let (icon, ink, says) = match (facts.is_current, facts.is_picked) {
        // The accent marks where paint goes: the owner picked it.
        (true, _) => (Icon::Brush, if facts.refuses.is_some() { TEXT_MUTED } else { ACCENT }, facts.refuses.unwrap_or("Paint goes here")),
        (_, true) => (Icon::Check, TEXT_MUTED, "Picked"),
        _ => return,
    };
    icon.draw(ui.painter(), slot.center(), ink);
    by_hand::say(ui, &resp, says);
    resp.on_hover_text(says);
}

/// The icon of a kind of layer, its colour and its name.
fn kind_of(layer: &Layer) -> (Icon, Color32, &'static str) {
    match &layer.kind {
        Kind::Paint(_) => (Icon::Brush, TEXT_SECONDARY, "Paint layer"),
        Kind::Folder { .. } => (Icon::Folder, GROUP_6, "Folder"),
        Kind::Fill(_) => (Icon::Bucket, GROUP_6, "Fill layer"),
        Kind::Flats(_) => (Icon::Scribble, GROUP_6, "Flats layer: its colours follow the lines"),
        Kind::Correction(_) if layer.from.is_some() => {
            (Icon::Sliders, GROUP_5, "Correction layer: it follows the node that it is wired from")
        }
        Kind::Correction(_) => (Icon::Sliders, GROUP_6, "Correction layer: it changes the colours below it"),
        Kind::Rulers(_) => (Icon::Measure, GROUP_6, "Drawing rulers and symmetry: they are in no picture"),
        Kind::Received(_) => (Icon::Image, GROUP_5, "It follows what its wire comes from"),
        Kind::Unknown(..) => (Icon::Help, WARNING, "Made with a newer Kiln, which has more kinds of layers"),
    }
}

/// What else is special about a layer, at the right end.
fn marks(ui: &mut Ui, facts: &Facts, did: &mut Vec<Did>) {
    let (layer, base) = (facts.layer, facts.layers.base_of(facts.layer.id));
    let clipped = base.map_or_else(
        || "Clipped, but no layer is below it in this folder: nothing of it shows".into(),
        |base| format!("Clipped to {}: it shows only where that one has paint", base.name),
    );
    let all = [
        (layer.clipped, Icon::Clip, clipped, if base.is_some() { TEXT_MUTED } else { WARNING }),
        (layer.keep_alpha, Icon::Lock, "Its opacity is locked".into(), TEXT_MUTED),
        (layer.lock_pixels, Icon::Pixels, "Its pixels are locked".into(), TEXT_MUTED),
        (layer.lock_position, Icon::Anchor, "Its position is locked".into(), TEXT_MUTED),
        (layer.effects.is_drawn(), Icon::EffectLayer, "It has effects".into(), TEXT_MUTED),
        (layer.reference, Icon::OnionSkin, "The reference: the fill tool and the wand look at it".into(), TEXT_MUTED),
        (layer.only_here, Icon::Eye, "Only to look at: it is in no export".into(), TEXT_MUTED),
    ];
    dot(ui, facts, did);
    source(ui, facts, did);
    // They are laid out from the right end, so the last one goes first.
    for (_, icon, says, ink) in all.into_iter().rev().filter(|mark| mark.0) {
        let (slot, resp) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
        icon.draw(ui.painter(), slot.center(), ink);
        by_hand::say(ui, &resp, &says);
        resp.on_hover_text(says);
    }
}

/// Gives the layer a dot of its own on the canvas, so that a wire can take it alone. What is only to look at has none.
fn dot(ui: &mut Ui, facts: &Facts, did: &mut Vec<Did>) {
    if facts.layers.is_private(facts.layer.id) {
        return;
    }
    let mut on = facts.layer.has_dot;
    let button = Button::icon(Icon::Connector, "Dot of its own").tip("A wire can take this layer alone from the canvas").small();
    if button.switches(&mut on).show(ui).changed() {
        did.push(Did::Act(Act::Dot(facts.layer.id)));
    }
}

/// Where a layer that comes by a wire is edited, and the way there.
fn source(ui: &mut Ui, facts: &Facts, did: &mut Vec<Did>) {
    let (Some(source), Some(from)) = (&facts.source, &facts.layer.from) else { return };
    let Some(name) = source else {
        let says = "What it comes from is not in this project now. The layer shows again when it is back";
        let (slot, resp) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
        Icon::Warning.draw(ui.painter(), slot.center(), WARNING);
        by_hand::say(ui, &resp, says);
        resp.on_hover_text(says);
        return;
    };
    if Button::icon(Icon::Jump, format!("Go to {name}")).tip("This layer is edited there").small().show(ui).clicked() {
        did.push(Did::Go(from.place));
    }
}

/// The lines from the clipped layers down to what they are clipped to, over the rows.
pub(crate) fn clips(ui: &Ui, layers: &Layers, rows: &[Listed]) {
    let (p, line) = (ui.painter(), Stroke::new(LINE, TEXT_SECONDARY));
    for row in rows.iter().filter(|row| layers.get(row.id).is_some_and(|layer| layer.clipped)) {
        let Some(base) = layers.base_of(row.id).and_then(|base| rows.iter().find(|other| other.id == base.id)) else { continue };
        let x = base.level + gap::S + INDENT / 2.0;
        let (from, tip) = (row.rect.center().y, base.rect.top() + gap::M);
        p.hline(x..=row.level + INDENT + gap::S, from, line);
        p.vline(x, from..=tip - ARROW, line);
        let head = vec![pos2(x - ARROW, tip - ARROW), pos2(x + ARROW, tip - ARROW), pos2(x, tip)];
        p.add(Shape::convex_polygon(head, line.color, Stroke::NONE));
    }
}
