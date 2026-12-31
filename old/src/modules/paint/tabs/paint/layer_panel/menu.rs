//! The menu of a layer: right click on its row, and the Layer menu of the menu bar.
use super::super::actions::{CLIP_LAYER, GROUP_NODES, MERGE_DOWN, NEW_LAYER, RENAME_LAYER, UNGROUP, menu_label, menu_label_as};
use super::super::adjust::{CORRECTIONS, Kind};
use super::super::{Doc, Paint, lasso, layers};
use super::{FOLLOWS, for_picks, rename_layer, targets};
use eframe::egui;

/// What the right-click menu of a layer row asks for (QA-0151, QA-0182).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Menu {
    Above,
    Below,
    SolidFill,
    PatternFill,
    /// A new correction layer of this kind.
    Correct(Kind),
    Rulers,
    /// The Layer settings tab, for a layer made from settings.
    Settings,
    Rasterize,
    /// A linked layer that is only a guide, or no longer one.
    Guide,
    /// Turns a flats layer into a layer for each colour.
    SplitFlats,
    Effects,
    ApplyEffects,
    Group,
    Ungroup,
    Duplicate,
    Rename,
    Clip,
    Lock,
    Isolate,
    SelectPixels,
    MergeDown,
    MergePicked,
    MergeVisible,
    Delete,
    Convert,
    MaskReveal,
    MaskHide,
    MaskSelection,
    MaskEdit,
    MaskToggle,
    MaskApply,
    MaskDelete,
    MaskSelect,
}

/// What a row's menu needs to know about its layer.
pub(super) struct RowFacts {
    kind: layers::LayerKind,
    isolated: bool,
    effects: bool,
    clipped: bool,
    locked: bool,
    /// Why merging down can't be done, None when it can.
    down: Option<&'static str>,
    /// The same for merging the picked layers.
    together: Option<&'static str>,
    removable: bool,
    layers: usize,
    picks: usize,
    masked: bool,
    mask_on: bool,
    on_mask: bool,
    panel_mask: bool,
    /// Why its settings page has nothing to set.
    settings: Option<&'static str>,
    guide: bool,
}

impl RowFacts {
    pub(super) fn of(d: &Doc, k: usize, picked: &[u32], on_mask: bool) -> Self {
        let l = &d.stack.list[k];
        let n = d.stack.list.len();
        RowFacts {
            kind: l.kind(),
            isolated: l.isolated,
            effects: l.effects.any(),
            clipped: l.clipped,
            locked: l.lock_pixels,
            down: d.stack.merge_down_why_not(k),
            together: if picked.len() > 1 { d.stack.merge_picks_why_not(picked) } else { Some("Ctrl or Shift click layers to pick them") },
            removable: d.stack.block(k).len() < n,
            layers: n,
            picks: picked.len(),
            masked: l.masked(),
            mask_on: l.mask_on,
            on_mask,
            panel_mask: d.stack.panel_mask(k),
            settings: match &l.correction {
                Some(_) if l.linked.is_some() && l.wired => Some(FOLLOWS),
                Some(c) if c.kind == Kind::Invert => Some("Invert has nothing to set"),
                _ => None,
            },
            guide: l.guide,
        }
    }
}

/// The right-click menu of a layer row: new layers, group, duplicate, rename, clip, lock, select pixels, merges and
/// delete; folders add "Convert to layer". Entries name how many picked layers they act on.
pub(super) fn row_menu(resp: &egui::Response, f: &RowFacts, out: &mut Option<Menu>) {
    crate::ui::menu::right_click(&resp, |ui| row_items(ui, f, out));
}

/// The entries of a layer's menu, shared by the row's right-click menu and the Layer menu of the menu bar.
fn row_items(ui: &mut egui::Ui, f: &RowFacts, out: &mut Option<Menu>) {
    use crate::theme::enabled_group;
    use layers::LayerKind;
    let folder = f.kind == LayerKind::Folder;
    let what = if folder { "folder" } else { "layer" };
    // Set outside `item`, which holds `out` for the whole menu (this entry carries a tooltip, `item` has none).
    let mut iso = false;
    {
        let mut item = |ui: &mut egui::Ui, on: bool, why: &str, icon: &str, text: &str, m: Menu| {
            if enabled_group(ui, on, why, |ui| crate::ui::menu::item(ui, icon, text)).inner.clicked() {
                *out = Some(m);
                ui.close();
            }
        };
        item(ui, true, "", "plus", &menu_label_as(&NEW_LAYER, "New layer above"), Menu::Above);
        item(ui, true, "", "plus", "New layer below", Menu::Below);
        item(ui, true, "", "filled_layer", "New solid fill layer", Menu::SolidFill);
        item(ui, true, "", "grid", "New pattern layer", Menu::PatternFill);
        crate::ui::menu::sub(ui, "sliders", "New correction layer", |ui| {
            for kind in CORRECTIONS {
                item(ui, true, "", kind.icon(), kind.name(), Menu::Correct(kind));
            }
        });
        item(ui, true, "", "measure", "New ruler layer on top", Menu::Rulers);
        if f.kind == LayerKind::Correction {
            item(ui, f.settings.is_none(), f.settings.unwrap_or_default(), "gear", "Correction settings...", Menu::Settings);
        }
        if f.kind == LayerKind::Fill {
            item(ui, true, "", "gear", "Fill settings...", Menu::Settings);
            item(ui, true, "", "pixels", "Rasterize fill", Menu::Rasterize);
        }
        if f.kind == LayerKind::Text {
            item(ui, true, "", "pixels", "Rasterize text", Menu::Rasterize);
        }
        if f.kind == LayerKind::Flats {
            item(ui, true, "", "pixels", "Rasterize flats", Menu::Rasterize);
            item(ui, true, "", "layers", "Rasterize to one layer per colour", Menu::SplitFlats);
        }
        if f.kind == LayerKind::Panels {
            item(ui, true, "", "pixels", "Rasterize panels", Menu::Rasterize);
        }
        // A guide stays one when what it came from is gone.
        if f.kind == LayerKind::Linked || f.guide {
            let guide = if f.guide { "Use as a normal layer" } else { "Use only as a guide" };
            item(ui, true, "", "onion", guide, Menu::Guide);
        }
        if f.kind == LayerKind::Linked {
            item(ui, true, "", "pixels", "Rasterize linked layer", Menu::Rasterize);
        }
        if f.kind == LayerKind::Decal {
            item(ui, true, "", "pixels", "Rasterize layer", Menu::Rasterize);
        }
        item(ui, true, "", "folder", &menu_label_as(&GROUP_NODES, &for_picks("Group", f.picks, what)), Menu::Group);
        if folder {
            item(ui, true, "", "ungroup", &menu_label_as(&UNGROUP, "Ungroup folder"), Menu::Ungroup);
        }
        item(ui, true, "", "duplicate", &format!("Duplicate {what}"), Menu::Duplicate);
        let rename = if f.picks > 1 { for_picks("Rename", f.picks, what) } else { "Rename".into() };
        item(ui, true, "", "rename", &menu_label_as(&RENAME_LAYER, &rename), Menu::Rename);
        ui.separator();
        // A ruler layer has no pixels: clipping, locks, pixel selection, effects and masks don't apply to it. A correction
        // layer has none either, but it can be clipped and masked.
        let rulers = f.kind == LayerKind::Rulers;
        let paintless = rulers || f.kind == LayerKind::Correction;
        let why = crate::gfx::picture::panel::paintless(f.kind).unwrap_or_default();
        let clip = if f.clipped { "Unclip from the layer below" } else { "Clip to layer below" };
        if !rulers {
            item(ui, true, "", "clip", &menu_label_as(&CLIP_LAYER, clip), Menu::Clip);
        }
        if !folder {
            item(ui, !paintless, why, "lock", if f.locked { "Unlock pixels" } else { "Lock pixels" }, Menu::Lock);
        } else {
            let (text, tip) = if f.isolated {
                ("Pass through", "Mix the contents onto what is below")
            } else {
                ("Isolate folder", "Mix the contents on their own first")
            };
            if crate::ui::menu::item(ui, "group", text).on_hover_text(tip).clicked() {
                iso = true;
                ui.close();
            }
        }
        item(ui, !folder && !paintless, why, "select", "Select pixels", Menu::SelectPixels);
        item(ui, !paintless, why, "fxlayer", "Layer effects...", Menu::Effects);
        // A folder's effects bake with Convert to layer.
        if f.effects && !folder && !paintless {
            item(ui, true, "", "apply", "Apply effects", Menu::ApplyEffects);
        }
        if folder {
            item(ui, true, "", "layers", "Convert to layer", Menu::Convert);
        }
        ui.separator();
        // Layer mask (QA-0194), the usual mask entries.
        if rulers {
            // No mask entries: see above.
        } else if f.masked {
            let (free, why) = (!f.panel_mask, "The panel's shape makes this mask");
            let (edit, edit_icon) = if f.on_mask { ("Paint on the pixels", "brush") } else { ("Paint on the mask", "mask") };
            if !(paintless && f.on_mask) {
                item(ui, free, why, edit_icon, edit, Menu::MaskEdit);
            }
            item(ui, true, "", "eye", if f.mask_on { "Turn the mask off" } else { "Turn the mask on" }, Menu::MaskToggle);
            item(ui, true, "", "select", "Select from the mask", Menu::MaskSelect);
            // A correction has no pixels to bake it into.
            if !paintless {
                item(ui, free, why, "apply", "Apply mask", Menu::MaskApply);
            }
            item(ui, free, why, "delete", "Delete mask", Menu::MaskDelete);
        } else {
            item(ui, true, "", "mask", "Add mask: show all", Menu::MaskReveal);
            item(ui, true, "", "mask", "Add mask: hide all", Menu::MaskHide);
            item(ui, true, "", "select", "Add mask from the selection", Menu::MaskSelection);
        }
        ui.separator();
        // The key merges what the pointer's menu would: the picked layers when there are several.
        let (down, together) = (menu_label(&MERGE_DOWN), for_picks("Merge", f.picks.max(2), what));
        let (down, together) =
            if f.picks > 1 { (MERGE_DOWN.label.to_string(), menu_label_as(&MERGE_DOWN, &together)) } else { (down, together) };
        let tip = |why: Option<&str>| why.map(crate::util::text::capital).unwrap_or_default();
        item(ui, f.down.is_none(), &tip(f.down), "merge", &down, Menu::MergeDown);
        item(ui, f.together.is_none(), &tip(f.together), "merge", &together, Menu::MergePicked);
        item(ui, f.layers > 1, "There is only one layer", "merge", "Merge visible", Menu::MergeVisible);
        ui.separator();
        item(ui, f.removable, "Something has to stay", "delete", &format!("{}   Del", for_picks("Delete", f.picks, what)), Menu::Delete);
    }
    if iso {
        *out = Some(Menu::Isolate);
    }
}

/// Clips the layers `uids` to the ones below, or unclips them when every one already is. Ruler layers stay as they are.
fn clip_layers(d: &mut Doc, uids: &[u32]) {
    let takes = |l: &layers::Layer| uids.contains(&l.uid) && l.kind() != layers::LayerKind::Rulers;
    let on = d.stack.list.iter().any(|l| takes(l) && !l.clipped);
    for l in d.stack.list.iter_mut().filter(|l| takes(l)) {
        l.clipped = on;
    }
}

impl Paint {
    /// The menu bar's Layer menu: the current layer's own menu (the same entries as its right-click menu).
    pub(in super::super) fn layer_bar_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let k = d.stack.active;
        if k >= d.stack.list.len() {
            return;
        }
        let marks = self.picked(d);
        let facts = RowFacts::of(d, k, &targets(&marks, d.stack.list[k].uid), d.stack.editing_mask());
        let mut pick = None;
        crate::ui::menu::named(ui, "layers", "Layer", |ui| row_items(ui, &facts, &mut pick));
        if let Some(what) = pick {
            self.layer_menu(ui.ctx(), d, what, k, &marks);
            Self::touch_all(d);
        }
    }

    /// Ctrl+G and Ctrl+Shift+G: the picked layers into a new folder, or the picked folders taken apart; with no
    /// picks, the current one.
    pub(in super::super) fn group_layers(&mut self, d: &mut Doc, group: bool) {
        let mut picked = self.picked(d);
        if picked.is_empty() {
            picked.push(d.stack.list[d.stack.active].uid);
        }
        self.settle(d);
        d.stack.edit_mask(&mut d.buf, false);
        if group {
            d.stack.group(&mut d.buf, &picked);
        } else if !d.stack.ungroup(&mut d.buf, &picked) {
            self.status = "Not ungrouped: pick a folder".into();
            return;
        }
        self.layer_list.layer_marks.clear();
        Self::touch_all(d);
    }

    /// The layer keys New layer, Rename (F2) and Clip, on the picked layers where there are several.
    pub(in super::super) fn layer_key(&mut self, d: &mut Doc, id: &str) {
        let picked = self.picked(d);
        let uid = d.stack.list[d.stack.active].uid;
        if id == RENAME_LAYER.id {
            if picked.len() > 1 {
                self.rename_many(d, &picked);
            } else {
                self.show_panel("layers");
                self.layer_list.rename_wanted = Some(uid);
            }
            return;
        }
        self.settle(d);
        d.stack.edit_mask(&mut d.buf, false);
        if id == NEW_LAYER.id {
            d.stack.add(&mut d.buf, None, None);
        } else {
            let picked = if picked.is_empty() { vec![uid] } else { picked };
            clip_layers(d, &picked);
        }
        Self::touch_all(d);
    }

    /// Does what the layer menu of row `k` asked; `marks` are the picked layers, top first.
    pub(super) fn layer_menu(&mut self, ctx: &egui::Context, d: &mut Doc, what: Menu, k: usize, marks: &[u32]) {
        // As for the panel's own buttons: nothing stays open on the canvas while its layers change.
        self.settle(d);
        let uid = d.stack.list[k].uid;
        let picked = targets(marks, uid);
        let mut clear = true;
        match what {
            Menu::Above
            | Menu::Below
            | Menu::SolidFill
            | Menu::PatternFill
            | Menu::Rulers
            | Menu::Correct(_)
            | Menu::Settings
            | Menu::Rasterize
            | Menu::Guide
            | Menu::SplitFlats
            | Menu::Effects
            | Menu::ApplyEffects
            | Menu::Duplicate
            | Menu::MergeDown
            | Menu::Convert => {
                d.stack.switch(&mut d.buf, k);
                match what {
                    Menu::Above => d.stack.add(&mut d.buf, None, None),
                    Menu::Below => d.stack.add_below(&mut d.buf),
                    Menu::SolidFill => d.stack.add_fill(&mut d.buf, layers::Fill::solid(self.paint_colour(1))),
                    Menu::PatternFill => {
                        let pattern = layers::Fill::pattern(layers::FillKind::Checker, self.paint_colour(1), self.paint_colour(2));
                        d.stack.add_fill(&mut d.buf, pattern)
                    }
                    // At the top, and current, so the rulers and symmetry made next go to it.
                    Menu::Rulers => {
                        let at = d.stack.add_ruler_layer(&d.buf, layers::RulerLayer::default());
                        d.stack.switch(&mut d.buf, at);
                    }
                    Menu::Correct(kind) => self.add_correction(d, kind),
                    Menu::Settings => {
                        self.show_panel("fill");
                        clear = false;
                    }
                    Menu::Rasterize => d.stack.rasterize(),
                    Menu::Guide => self.turn_guide(d),
                    Menu::SplitFlats => d.stack.split_flats(&mut d.buf),
                    Menu::Effects => {
                        self.docks.effects_for = Some(uid);
                        self.show_panel("effects");
                        clear = false;
                    }
                    Menu::ApplyEffects => d.stack.apply_effects(&mut d.buf),
                    Menu::Duplicate => d.stack.duplicate(&mut d.buf),
                    Menu::MergeDown => d.stack.merge_down(&mut d.buf),
                    Menu::Convert => d.stack.convert_to_layer(&mut d.buf),
                    _ => {}
                }
            }
            Menu::Rename => {
                if picked.len() > 1 {
                    self.rename_many(d, &picked);
                } else {
                    d.stack.switch(&mut d.buf, k);
                    rename_layer(ctx, uid);
                }
                clear = false;
            }
            Menu::MaskReveal | Menu::MaskHide | Menu::MaskSelection | Menu::MaskEdit | Menu::MaskApply | Menu::MaskDelete => {
                if what == Menu::MaskSelection {
                    d.stack.switch(&mut d.buf, k);
                    self.add_mask_from_selection(d);
                } else {
                    let on_mask = k == d.stack.active && d.stack.editing_mask();
                    d.stack.switch(&mut d.buf, k);
                    match what {
                        Menu::MaskReveal => d.stack.add_mask(&mut d.buf, None),
                        Menu::MaskHide => {
                            let n = d.buf.px.len() / 4;
                            d.stack.add_mask(&mut d.buf, Some(vec![0; n]));
                        }
                        Menu::MaskEdit => {
                            if !on_mask {
                                d.stack.edit_mask(&mut d.buf, true);
                            }
                        }
                        Menu::MaskApply => d.stack.apply_mask(&mut d.buf),
                        _ => d.stack.delete_mask(&mut d.buf),
                    }
                }
            }
            Menu::MaskToggle => d.stack.list[k].mask_on = !d.stack.list[k].mask_on,
            Menu::MaskSelect => {
                if let Some(m) = d.stack.mask_px(k, &d.buf) {
                    let values = m.px.chunks_exact(4).map(layers::mask_value).collect();
                    self.reshape(lasso::Shape::from_values(values, m.w, m.h));
                }
                clear = false;
            }
            Menu::Group => {
                d.stack.edit_mask(&mut d.buf, false);
                d.stack.group(&mut d.buf, &picked)
            }
            Menu::Ungroup => {
                d.stack.ungroup(&mut d.buf, &picked);
            }
            Menu::Clip => clip_layers(d, &picked),
            Menu::Lock => d.stack.list[k].lock_pixels = !d.stack.list[k].lock_pixels,
            Menu::Isolate => d.stack.list[k].isolated = !d.stack.list[k].isolated,
            Menu::SelectPixels => {
                let px = d.stack.pixels(k, &d.buf);
                let shape = lasso::Shape::from_alpha(&px.px, px.w, px.h);
                self.reshape(shape);
                clear = false;
            }
            Menu::MergePicked => {
                d.stack.merge_picks(&mut d.buf, &picked);
            }
            Menu::MergeVisible => d.stack.merge_visible(&mut d.buf),
            Menu::Delete => {
                d.stack.edit_mask(&mut d.buf, false);
                d.stack.remove_many(&mut d.buf, &picked)
            }
        }
        if clear {
            self.layer_list.layer_marks.clear();
        }
    }
}
