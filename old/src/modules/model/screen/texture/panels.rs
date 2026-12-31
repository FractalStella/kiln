//! The panels of the Texture area: the layers of the sheet, and the brush with what it lays down.
use super::super::{Modelling, docks, keys};
use super::{Does, Lays, WIDTHS, map_ink, map_tip};
use crate::{
    gfx::{
        brush::{kiln, library, model::Brush, settings::key},
        picture::{
            gradient,
            layers::{Layer, LayerKind},
            maps::{Map, Painting},
            panel::{self, drag},
        },
    },
    theme::{self, kit, size},
    ui::{
        menu,
        tree_list::{Part, Row},
    },
};
use eframe::egui;

/// How large the small picture of a layer is, and how many pixels it is made of.
const PREVIEW: f32 = size::ROW_TALL - 2.0 * size::GAP_S;
const PREVIEW_PIXELS: usize = PREVIEW as usize * 2;
/// The sample of the brush.
const SAMPLE: [usize; 2] = [280, 48];
const SAMPLE_WIDTH: f32 = 14.0;

/// The step of a layer that goes to another place, by its buttons or by a drag.
const MOVE: &str = "Move a layer";

/// What a button or a row of the Layers panel does.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Pick(usize),
    Show(usize),
    Alone(usize),
    Fold(usize),
    Mask(usize, bool),
    Add,
    Folder,
    Duplicate,
    AddMask,
    Merge,
    Up,
    Down,
    Delete,
}
impl Ask {
    /// The name of its step of undo; "" for what is none.
    fn step(self) -> &'static str {
        match self {
            Ask::Pick(_) | Ask::Mask(..) => "",
            Ask::Show(_) | Ask::Alone(_) => "Show or hide a layer",
            Ask::Fold(_) => "Open or close a folder",
            Ask::Add => "New layer",
            Ask::Folder => "New folder",
            Ask::Duplicate => "Duplicate a layer",
            Ask::AddMask => "Add a mask",
            Ask::Merge => "Merge down",
            Ask::Up | Ask::Down => MOVE,
            Ask::Delete => "Delete a layer",
        }
    }
    fn run(self, p: &mut Painting) {
        let Painting { stack, live, .. } = p;
        match self {
            Ask::Pick(k) => stack.switch(live, k),
            Ask::Mask(k, on) => {
                stack.switch(live, k);
                stack.edit_mask(live, on);
            }
            Ask::Show(k) => stack.list[k].shown ^= true,
            Ask::Alone(k) => stack.solo(k),
            Ask::Fold(k) => stack.list[k].open ^= true,
            Ask::Add => stack.add(live, None, None),
            Ask::Folder => stack.add_folder(live),
            Ask::Duplicate => p.duplicate(),
            Ask::AddMask => stack.add_mask(live, None),
            Ask::Merge => stack.merge_down(live),
            Ask::Up => stack.shift(live, true),
            Ask::Down => stack.shift(live, false),
            Ask::Delete => stack.remove(live),
        }
    }
}

impl Modelling {
    pub(in super::super) fn layers_panel(&mut self, ui: &mut egui::Ui) {
        let Some(sheet) = self.sheet() else {
            docks::note(ui, "No sheet yet: New sheet in the Sheets panel makes one, and its layers show here");
            return;
        };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        let (mut ask, mut has_new_mix, mut renamed) = (None, false, false);
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
            let active = painting.stack.active;
            has_new_mix = panel::mix_row(ui, &mut painting.stack.list[active]);
            ui.horizontal(|ui| {
                let l = &mut painting.stack.list[active];
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                let clip = "Clip to the layer below: only shows where the one below has paint";
                has_new_mix |= theme::icon_toggle(ui, &mut l.clipped, "clip", clip).changed();
                // Greyed, not gone, so the row stays put.
                let why = panel::paintless(l.kind());
                let mut lock = |ui: &mut egui::Ui, on: &mut bool, icon: &str, tip: &str| {
                    has_new_mix |= match why {
                        Some(why) => theme::icon_btn_if(ui, false, icon, why),
                        None => theme::icon_toggle(ui, on, icon, tip),
                    }
                    .changed();
                };
                let alpha = "Alpha lock: paint only where this layer already has paint";
                lock(ui, &mut l.keep_alpha, "lock", alpha);
                let pixels = "Lock pixels: no paint tool or fill changes this layer";
                lock(ui, &mut l.lock_pixels, "pixels", pixels);
            });
            layer_buttons(ui, painting, &mut ask);
        });
        let mut moved = None;
        let thumbs = &mut self.texture.thumbs;
        thumbs.prune(sheet, &painting.stack);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut rows = vec![];
            for k in (0..painting.stack.list.len()).rev().filter(|k| !painting.stack.folded_away(*k)).collect::<Vec<_>>() {
                let picture = (&painting.stack, &painting.live);
                let small = thumbs.layer(ui.ctx(), sheet, picture, k, PREVIEW_PIXELS);
                let mask = thumbs.mask(ui.ctx(), sheet, picture, k, PREVIEW_PIXELS);
                let maps = painting.maps_of(painting.stack.list[k].uid);
                let row = LayerRow {
                    depth: painting.stack.depth(k),
                    is_active: k == painting.stack.active,
                    on_mask: k == painting.stack.active && painting.stack.editing_mask(),
                    small,
                    mask,
                    maps,
                };
                let (is_renamed, resp) = row.show(ui, k, &mut painting.stack.list[k], &mut self.texture.renaming, &mut ask);
                renamed |= is_renamed;
                if resp.drag_started() {
                    self.texture.held = Some(painting.stack.list[k].uid);
                }
                let level = resp.rect.left() + row.depth as f32 * crate::ui::tree_list::INDENT;
                rows.push(drag::Listed { k, rect: resp.rect, level });
            }
            moved = drag::layers(ui, &painting.stack, &rows, &mut self.texture.held, &[]);
        });
        if has_new_mix {
            painting.touch();
        }
        if has_new_mix || renamed || self.texture.mixes {
            // A drag is one step, taken when it is let go.
            let is_settled = !ui.input(|i| i.pointer.any_down()) && self.texture.renaming.is_none();
            painting.stack.track(is_settled);
            self.texture.mixes = !is_settled;
            self.note_painted(sheet, "Change a layer");
        }
        if let Some((uids, drag::Landing { to, place })) = moved {
            self.change_layers(MOVE, |p| p.stack.move_many(&mut p.live, &uids, to, place));
        } else if let Some(ask) = ask {
            self.give_up();
            if ask.step().is_empty() {
                if let Some(painting) = self.view.paintings.get_mut(sheet) {
                    ask.run(painting);
                    // Nothing to undo, but the next step has to know which layer it starts from.
                    painting.stack.track(true);
                }
            } else {
                self.change_layers(ask.step(), |p| ask.run(p));
            }
        }
    }

    /// The brush, how wide it is, and what it lays down.
    pub(in super::super) fn brush_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
                let t = &mut self.texture;
                if let Some(at) = t.does.brush() {
                    let sample = t.samples.sized(ui.ctx(), &t.brushes[at], SAMPLE, SAMPLE_WIDTH);
                    let wide = ui.available_width();
                    ui.add(egui::Image::new((sample.id(), egui::vec2(wide, wide * SAMPLE[1] as f32 / SAMPLE[0] as f32))));
                    kit::prop_row(ui, "Brush", "From Kiln's library, as in Paint", |ui| {
                        let name = t.brushes[at].name.clone();
                        menu::field(ui, &name, |ui| {
                            if t.library.as_ref().is_none_or(|(as_of, _)| *as_of != library::revision()) {
                                let own = library::list().into_iter().map(|(_, b)| b);
                                t.library = Some((library::revision(), own.chain(kiln::builtins().iter().cloned()).collect()));
                            }
                            let all = t.library.iter().flat_map(|(_, all)| all);
                            let brushes: Vec<&Brush> = all.filter(|b| t.does.takes(b)).collect();
                            if let Some(new) = pick_brush(ui, &brushes) {
                                let width = t.brushes[at].vals.num(key::SIZE);
                                t.brushes[at] = new;
                                t.brushes[at].vals.set(key::SIZE, width);
                                ui.close();
                            }
                        });
                    });
                    let vals = &mut t.brushes[at].vals;
                    for (label, id, range, unit, help) in [
                        ("Size", key::SIZE, WIDTHS, " px", "On the screen: come closer for finer strokes"),
                        ("Opacity", key::OPACITY, 0.0..=100.0, " %", "The most one stroke covers"),
                    ] {
                        let (was, mut now) = (vals.num(id), vals.num(id));
                        kit::slider_row(ui, label, help, false, theme::slider(&mut now, range).max_decimals(0).suffix(unit));
                        if now != was {
                            vals.set(id, now);
                        }
                    }
                    if t.does == Does::Clone {
                        t.copying.rows(ui);
                        docks::note(ui, "Alt+click what to copy");
                    }
                } else if t.does.outline().is_some() {
                    kit::prop_row(ui, "Filled", "Filled in, or only the line around the shape", |ui| {
                        theme::named(ui.add(kit::Checkbox::without_text(&mut t.is_filled)), "Filled");
                    });
                    let slider = theme::slider(&mut t.outline, WIDTHS).max_decimals(0).suffix(" px");
                    let help = "On the screen: come closer for a finer line";
                    theme::enabled_group(ui, !t.is_filled, "Untick Filled for a line", |ui| {
                        kit::slider_row(ui, "Line width", help, false, slider);
                    });
                } else if matches!(t.does, Does::Text | Does::Decal) {
                    t.placing_rows(ui);
                } else if t.does == Does::Gradient {
                    kit::prop_row(ui, "Ends", "", |ui| theme::segmented_icons(ui, &mut t.blend.fade, &gradient::PRESETS));
                    kit::prop_row(ui, "Shape", "", |ui| theme::segmented_icons(ui, &mut t.blend.shape, &gradient::SHAPES));
                    docks::note(ui, "Drag over an object: all of it that lies on this sheet gets the gradient");
                } else if t.does == Does::Fill {
                    docks::note(ui, "Click an object to fill all of it that lies on this sheet");
                } else {
                    docks::note(ui, "Click to take the colour there. With a brush, Alt+click does it too");
                }
                ui.add_space(size::GAP_M);
                let title = if t.does == Does::Erase { "Takes away" } else { "Lays down" };
                theme::section_title(ui, title);
                let why_not = if t.does == Does::Pick {
                    Some("Pick colour lays nothing down")
                } else {
                    t.works_on_paint().then_some("This brush works on the paint that is there, and leaves the maps alone")
                };
                theme::enabled_group(ui, why_not.is_none(), why_not.unwrap_or_default(), |ui| {
                    let shows_value = t.does != Does::Erase;
                    let tick = |ui: &mut egui::Ui, on: &mut bool, name| theme::named(ui.add(kit::Checkbox::without_text(on)), name);
                    let help = "The first of the two colours beside the tools";
                    kit::prop_row(ui, "Colour", help, |ui| tick(ui, &mut t.lays_colour, "Colour"));
                    for (map, lays) in Map::ALL.into_iter().zip(&mut t.lays) {
                        map_row(ui, map, lays, shows_value.then_some("Tick it to paint it"));
                    }
                });
            });
        });
    }
}

/// The row of one map: whether it is laid down, and how strongly. `why_off` says why the value is greyed while it is not
/// ticked; None shows no value. True when it was changed.
pub(super) fn map_row(ui: &mut egui::Ui, map: Map, lays: &mut Lays, why_off: Option<&str>) -> bool {
    let was = *lays;
    kit::prop_row(ui, map.name(), map_tip(map), |ui| {
        theme::named(ui.add(kit::Checkbox::without_text(&mut lays.on)), map.name());
        if let Some(why) = why_off {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
            ui.painter().rect_filled(rect, theme::SPACE_XS, map_ink(lays.value));
            let slider = theme::slider(&mut lays.value, 0.0..=1.0).max_decimals(2).named(map.name());
            theme::enabled_group(ui, lays.on, why, |ui| ui.add(slider));
        }
    });
    was != *lays
}

fn pick_brush(ui: &mut egui::Ui, brushes: &[&Brush]) -> Option<Brush> {
    let names: Vec<&str> = brushes.iter().map(|b| b.name.as_str()).collect();
    match menu::find(ui, "Find a brush", "", &names, |ui, i| menu::item(ui, "", names[i]))? {
        menu::Found::Row(i) => Some((*brushes[i]).clone()),
        menu::Found::Typed(_) => None,
    }
}

fn layer_buttons(ui: &mut egui::Ui, painting: &Painting, ask: &mut Option<Ask>) {
    let stack = &painting.stack;
    theme::footer(ui, |ui| {
        let merge = stack.merge_down_why_not(stack.active).or_else(|| painting.merge_why_not());
        let (can_up, can_down) = (stack.shift_target(true).is_some(), stack.shift_target(false).is_some());
        let is_masked = stack.list[stack.active].masked();
        for (what, on, icon, tip) in [
            (Ask::Add, true, "plus", keys::TEXTURE.tip("New layer", "add_layer")),
            (Ask::Folder, true, "folder", "New folder".into()),
            (Ask::Duplicate, true, "duplicate", "Duplicate this layer".into()),
            (Ask::Merge, merge.is_none(), "merge", merge.map_or("Merge down into the layer below".into(), |why| format!("Merge: {why}"))),
            (Ask::AddMask, !is_masked, "mask", if is_masked { "Add mask: this layer has one" } else { "Add a layer mask" }.into()),
            (Ask::Up, can_up, "up", if can_up { "Move this layer up" } else { "Move up: already at the top" }.into()),
            (Ask::Down, can_down, "down", if can_down { "Move this layer down" } else { "Move down: already at the bottom" }.into()),
        ] {
            if theme::icon_btn_if(ui, on, icon, &tip).clicked() {
                *ask = Some(what);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let can = stack.can_remove();
            let tip = if can { "Delete this layer" } else { "Delete: something has to stay" };
            if theme::icon_btn_if(ui, can, "delete", tip).clicked() {
                *ask = Some(Ask::Delete);
            }
        });
    });
}

struct LayerRow {
    depth: usize,
    is_active: bool,
    on_mask: bool,
    small: Option<egui::TextureHandle>,
    mask: Option<egui::TextureHandle>,
    /// The maps it has pictures for.
    maps: Vec<Map>,
}
impl LayerRow {
    /// Shows the row of layer `k`: whether its name was changed, and the row.
    fn show(
        &self,
        ui: &mut egui::Ui,
        k: usize,
        l: &mut Layer,
        renaming: &mut Option<u32>,
        ask: &mut Option<Ask>,
    ) -> (bool, egui::Response) {
        let is_renaming = *renaming == Some(l.uid);
        let (name, uid) = (l.name.clone(), l.uid);
        let look = format!("{:.0} % {}", l.opacity * 100.0, panel::mode_shown(l));
        let mut row = Row::new(egui::Id::unique(("modelling_layer", uid)), &name)
            .depth(self.depth)
            .above(&look, theme::TEXT_MUTED)
            .height(size::ROW_TALL)
            .selected(self.is_active)
            .ink(if l.shown { theme::TEXT } else { theme::TEXT_MUTED })
            .renaming(is_renaming);
        if l.folder {
            row = row.fold(Some(l.open), if l.open { "Collapse this folder" } else { "Expand this folder" });
        }
        let mut renamed = false;
        let shown = row.show(ui, |ui, part| match part {
            Part::Eye => {
                let tip = "Show or hide this layer. Alt+click shows it alone";
                if theme::eye_toggle(ui, l.shown, tip).clicked() {
                    *ask = Some(if ui.input(|i| i.modifiers.alt) { Ask::Alone(k) } else { Ask::Show(k) });
                }
            }
            Part::Picture => {
                if l.kind() == LayerKind::Folder {
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(PREVIEW), egui::Sense::hover());
                    theme::glyph(ui.painter(), LayerKind::Folder.icon(), rect.center(), LayerKind::Folder.colour());
                }
                if small_picture(ui, self.small.as_ref(), self.is_active && !self.on_mask, "Paint on this layer") {
                    *ask = Some(Ask::Mask(k, false));
                }
                if small_picture(ui, self.mask.as_ref(), self.on_mask, "Paint on its mask: white shows the layer, black hides it") {
                    *ask = Some(Ask::Mask(k, true));
                }
            }
            Part::Name => {
                let field = ui.add(kit::TextEdit::singleline(&mut l.name).desired_width(ui.available_width()));
                renamed = true;
                if field.lost_focus() {
                    *renaming = None;
                } else {
                    field.request_focus();
                }
            }
            Part::Marks => {
                let mut marks = vec![];
                if l.keep_alpha {
                    marks.push(("lock", "Alpha lock".to_owned()));
                }
                if l.lock_pixels {
                    marks.push(("pixels", "Pixels locked".to_owned()));
                }
                if l.clipped {
                    marks.push(("clip", "Clipped to the layer below".to_owned()));
                }
                if !self.maps.is_empty() {
                    let names: Vec<_> = self.maps.iter().map(|m| m.name().to_lowercase()).collect();
                    marks.push(("swatches", format!("Has {} too", names.join(", "))));
                }
                for (glyph, tip) in marks {
                    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                    theme::glyph(ui.painter(), glyph, rect.center(), theme::TEXT_MUTED);
                    resp.on_hover_text(tip);
                }
            }
        });
        if shown.fold_clicked {
            *ask = Some(Ask::Fold(k));
        } else if shown.row.double_clicked() {
            *renaming = Some(uid);
        } else if shown.row.clicked() && !self.is_active {
            *ask = Some(Ask::Pick(k));
        }
        (renamed, shown.row)
    }
}

/// A small picture to click, with a ring around the one that is painted on. True when it was clicked.
fn small_picture(ui: &mut egui::Ui, picture: Option<&egui::TextureHandle>, is_painted_on: bool, tip: &str) -> bool {
    let Some(picture) = picture else { return false };
    let (rect, resp) = kit::hand_drawn(ui, egui::Vec2::splat(PREVIEW), egui::Sense::click(), tip);
    crate::ui::canvas2d::checker(ui.painter(), rect, PREVIEW / 6.0);
    let fit = picture.size_vec2() * (PREVIEW / picture.size_vec2().max_elem().max(1.0));
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(picture.id(), egui::Rect::from_center_size(rect.center(), fit), whole, theme::NO_TINT);
    let ring = if is_painted_on { theme::TEXT } else { theme::SEPARATOR };
    ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, ring), egui::StrokeKind::Inside);
    resp.on_hover_text(tip).clicked()
}
