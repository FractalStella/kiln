//! A layer in the list: its eye, its picture and that of its mask, how it is mixed over its name, and its marks.
use super::drag::Listed;
use super::layers::mode_of;
use super::thumbs::Thumbs;
use crate::actions::{ACTIONS, CLIP_LAYER, DUPLICATE_LAYER, GROUP_LAYERS, MERGE_LAYERS, RENAME_LAYER, UNGROUP_LAYERS};
use crate::layer_acts::{Act, Switch};
use egui::{Color32, Id as WidgetId, Modifiers, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use kiln_base::text::count;
use kiln_controls::list::row::{INDENT, PICTURE, Part, Row, picture, rename};
use kiln_controls::menu::{self, Item};
use kiln_controls::{Button, button, by_hand, tip};
use kiln_layers::{Kind, Layer, Layers, Place as Beside};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, GROUP_6, TEXT, TEXT_MUTED, TEXT_SECONDARY, WARNING};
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
    /// It is one of several that are picked, and how many go along with it.
    pub is_picked: bool,
    pub picked: usize,
    pub is_folded: bool,
    /// Why it cannot be painted on.
    pub refuses: Option<&'static str>,
}

/// What was done to a row.
pub(crate) enum Did {
    Click(Modifiers),
    Fold,
    /// Something about this layer alone, whichever is current.
    Act(Act),
    /// From its menu.
    Menu(Act),
    Rename,
    /// The name that was typed.
    Named(String),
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
    let look = format!("{} % · {}", (layer.opacity * 100.0).round(), mode_of(layer));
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
                at.on_hover_text(if mask.on { "Its mask: it hides the layer where it is dark" } else { "Its mask, which is off" });
            }
        }
        Part::Name => {
            if let Some(words) = &mut naming
                && let Some(name) = rename(ui, id.with("name"), words, &layer.name)
            {
                did.push(Did::Named(name));
            }
        }
        Part::Marks => marks(ui, facts),
    });
    if shown.fold_clicked {
        did.push(Did::Fold);
    }
    menu::right_click(&shown.row, |ui| menu_of(ui, facts, &mut did));
    if shown.row.double_clicked() {
        did.push(Did::Rename);
    } else if shown.row.clicked() {
        did.push(Did::Click(ui.input(|i| i.modifiers)));
    }
    let row = shown.row.on_hover_ui(|ui| tip::card(ui, &layer.name, "", &look, ""));
    Shown { row, did }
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
        Kind::Correction(_) => (Icon::Sliders, GROUP_6, "Correction layer: it changes the colours below it"),
        Kind::Unknown(..) => (Icon::Help, WARNING, "Made with a newer Kiln, which has more kinds of layers"),
    }
}

/// What else is special about a layer, at the right end.
fn marks(ui: &mut Ui, facts: &Facts) {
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
        (layer.reference, Icon::OnionSkin, "The reference: the fill tool looks at it".into(), TEXT_MUTED),
        (layer.only_here, Icon::Eye, "Only to look at: it is in no export".into(), TEXT_MUTED),
    ];
    // They are laid out from the right end, so the last one goes first.
    for (_, icon, says, ink) in all.into_iter().rev().filter(|mark| mark.0) {
        let (slot, resp) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
        icon.draw(ui.painter(), slot.center(), ink);
        by_hand::say(ui, &resp, &says);
        resp.on_hover_text(says);
    }
}

fn menu_of(ui: &mut Ui, facts: &Facts, did: &mut Vec<Did>) {
    let (layer, ctx, many) = (facts.layer, ui.ctx().clone(), facts.picked > 1);
    let what = if many {
        count(facts.picked, "layer")
    } else if layer.is_folder() {
        "folder".into()
    } else {
        "layer".into()
    };
    let mut item = |ui: &mut Ui, icon: Icon, name: &str, keys: Option<&str>, why: Option<&str>, act: Act| {
        let keys = keys.map(|id| ACTIONS.keys(&ctx, id)).unwrap_or_default();
        let item = Item::new(name).icon(icon).keys(keys).on_if(why.is_none()).why_off(why.unwrap_or_default());
        let item = if act == Act::Delete { item.removes().keys("Delete") } else { item };
        if item.show(ui).clicked() {
            did.push(Did::Menu(act));
        }
    };
    if facts.layers.list().len() > 1 {
        item(ui, Icon::Eye, "Show alone, or all again", None, None, Act::ShowAlone(layer.id));
        ui.separator();
    }
    item(ui, Icon::Plus, "New layer above", None, None, Act::New(Beside::Above));
    item(ui, Icon::Plus, "New layer below", None, None, Act::New(Beside::Below));
    ui.separator();
    item(ui, Icon::Duplicate, &format!("Duplicate {what}"), Some(DUPLICATE_LAYER), None, Act::Duplicate);
    item(ui, Icon::Folder, &format!("Group {what}"), Some(GROUP_LAYERS), None, Act::Group);
    if layer.is_folder() {
        item(ui, Icon::Ungroup, "Ungroup", Some(UNGROUP_LAYERS), None, Act::Ungroup);
    }
    item(ui, Icon::Clip, if layer.clipped { "Unclip" } else { "Clip to the layer below" }, Some(CLIP_LAYER), None, Act::Clip);
    if matches!(layer.kind, Kind::Fill(_) | Kind::Unknown(..)) {
        item(ui, Icon::Pixels, "Turn into paint", None, None, Act::ToPaint);
    }
    ui.separator();
    let only = (layer.is_folder() && !many).then_some("A folder becomes one layer with Convert to layer");
    let below = only.or_else(|| {
        let ids: Vec<_> = vec![layer.id];
        if many { None } else { facts.layers.below(ids[0]).err() }
    });
    let name = if many { format!("Merge {what}") } else { "Merge down".into() };
    item(ui, Icon::Merge, &name, Some(MERGE_LAYERS), below, Act::Merge);
    if layer.is_folder() && !many {
        item(ui, Icon::Layers, "Convert to layer", None, None, Act::Flatten);
    }
    let shown = facts.layers.merge_why_not(&facts.layers.shown()).map(|_| "Fewer than two layers show");
    item(ui, Icon::Merge, "Merge visible", None, shown, Act::MergeShown);
    ui.separator();
    let words = if many { format!("Rename {what}…") } else { "Rename".into() };
    let renames = Item::new(words).icon(Icon::Rename).keys(ACTIONS.keys(&ctx, RENAME_LAYER)).show(ui).clicked();
    ui.separator();
    let stays = (facts.layers.list().len() == 1).then_some("A canvas has at least one layer");
    item(ui, Icon::Delete, &format!("Delete {what}"), None, stays, Act::Delete);
    if renames {
        did.push(Did::Rename);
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
