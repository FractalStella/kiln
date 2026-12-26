//! One property in the inspector: its name, its value and what can be done with it (reset, link, key, menu).
use super::inspector_pages::{Page, pin_ask};
use super::kind_glyphs;
use super::kinds::Glyph;
use super::panels::{Out, prop_edit, unit_of};
use super::sections::{self, Row, Shown};
use super::*;
use crate::theme::{kit, size};
use crate::ui::egui_util::dropped;
use eframe::egui::{RichText, vec2};

/// The room of a mark (reset, link) at the end of a row's name.
const MARK_W: f32 = 18.0;
/// The engine's numbers for the types with special rows.
const VECTORS: [i64; 9] = [5, 6, 7, 8, 9, 10, 12, 13, 15];
const RESOURCE: i64 = 24;
const NODE_PATH: i64 = 22;
/// A resource property that takes a node instead of a file.
const HINT_NODE: i64 = 34;

/// A part of the panel that belongs to one kind of node: its tools, not its properties.
pub(super) fn card(ui: &mut egui::Ui, title: &str, glyph: Glyph, add_rows: impl FnOnce(&mut egui::Ui)) {
    kit::Fold::new(title)
        .default_open(true)
        .icon_with(move |painter, at| kind_glyphs::paint(painter, at, glyph, theme::TEXT_SECONDARY))
        .show(ui, add_rows);
}

/// A value that needs the whole width, under its name: a list, a matrix.
fn stands_below(item: &PropItem) -> bool {
    matches!(item.t, 27..=38) || (matches!(item.t, 11 | 14 | 16..=19) && item.s.contains('('))
}

/// The unit of a row of numbers, once after its name. The degree sign stands after each number instead.
fn name_unit(item: &PropItem) -> String {
    if VECTORS.contains(&item.t) { unit_of(&item.hs).0.trim().trim_matches('°').to_string() } else { String::new() }
}

/// The links between the numbers of a size: both start as the engine has them.
fn link_id(name: &str) -> Option<(egui::Id, bool)> {
    match name {
        "scale" => Some((egui::Id::unique("scale_link"), false)),
        "zoom" => Some((egui::Id::unique("zoom_link"), true)),
        _ => None,
    }
}

/// A small button at the end of a row's name.
fn mark(ui: &mut egui::Ui, at: egui::Pos2, id: egui::Id, icon: &str, on: bool, name: &str) -> egui::Response {
    let rect = egui::Rect::from_center_size(at, vec2(MARK_W, size::CONTROL));
    let hit = kit::name(ui, ui.interact(rect, id, egui::Sense::click()), name);
    let ink = if on || hit.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY };
    theme::glyph_sized(ui.painter(), icon, at, ink, size::BADGE);
    theme::focus_ring(ui, &hit);
    hit.on_hover_text(name)
}

/// What a row's name and its marks did.
#[derive(Default)]
struct NameActs {
    reset: bool,
}

impl Engine {
    /// A small picture or coloured type badge in front of a resource that is a file of the project.
    fn asset_chip(&self, ui: &mut egui::Ui, rp: &str) {
        let (tile, _) = ui.allocate_exact_size(vec2(size::CONTROL, size::CONTROL), egui::Sense::hover());
        let ext: String = rp.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let file = self.project().map(|p| p.join(rp.trim_start_matches("res://"))).unwrap_or_default();
        let tint = super::file_kinds::tint(&file);
        let p = ui.painter();
        p.rect_filled(tile, 4.0, theme::BACKGROUND);
        let is_picture = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga");
        let texture = match (is_picture, self.project()) {
            (true, Some(project)) => crate::modules::forge::tabs::forge::library::thumb(ui.ctx(), &project, rp, &mut 1),
            _ => None,
        };
        match texture {
            Some(id) => {
                let shown = crate::modules::forge::tabs::forge::library::fitted(
                    ui.ctx(),
                    &self.project().unwrap_or_default(),
                    rp,
                    tile.shrink(1.0),
                );
                p.image(id, shown, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), crate::theme::NO_TINT);
            }
            None => {
                p.rect_stroke(tile, 4.0, egui::Stroke::new(1.0, tint.gamma_multiply(0.6)), egui::StrokeKind::Inside);
                p.text(
                    tile.center(),
                    egui::Align2::CENTER_CENTER,
                    ext.to_uppercase().chars().take(3).collect::<String>(),
                    egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                    tint,
                );
            }
        }
    }

    pub(super) fn trait_row(&self, ui: &mut egui::Ui, row: &Row, page: &mut Page) {
        let item = row.item;
        let names = kit::label_width(ui.available_width().min(kit::ROW_MAX_W));
        let link = link_id(&item.n).filter(|_| item.s.contains('('));
        let unit = name_unit(item);
        let font = egui::FontId::proportional(crate::theme::text::BODY);
        let unit_w =
            if unit.is_empty() { 0.0 } else { size::GAP_S + ui.painter().layout_no_wrap(unit.clone(), font.clone(), theme::TEXT).size().x };
        let marks = MARK_W * (item.r as u8 + link.is_some() as u8) as f32;
        let label = theme::elide(ui.painter(), &row.label, &font, (names - marks - unit_w).max(0.0), false);
        let warning = self.outdated(&item.n);
        let ink = match (&warning, item.r) {
            (Some(_), _) => theme::DANGER,
            (None, true) => theme::TEXT,
            _ => theme::TEXT_SECONDARY,
        };
        let line = kit::PropRow::new(&label).unit(&unit).ink(ink);
        let below = stands_below(item);
        let mut out = Out::None;
        let shown = line.show(ui, |ui| {
            if !below {
                out = self.trait_value(ui, item, page);
            }
        });
        let whole = shown.response;
        let name = egui::Rect::from_min_size(whole.rect.min, vec2(names, whole.rect.height()));
        let reset = self.name_part(ui, row, name, link, warning.as_deref(), page).reset;
        self.take_drop(ui, item, &whole, page.acts);
        if below {
            out = prop_edit(ui, item, page.salt, &self.resclasses, page.want, page.pick);
        }
        if reset {
            out = if item.d.is_empty() && item.t == RESOURCE { Out::Clear } else { Out::Set(item.d.clone()) };
        }
        if matches!(out, Out::Toggle) {
            let id = self.inline_flag(&item.n);
            let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
            ui.data_mut(|d| d.insert_temp(id, !open));
            out = Out::None;
        }
        if self.inline_open(ui, item) {
            self.inline_values(ui, item, page);
        }
        match out {
            Out::Set(text) => page.acts.push(Act::SetProp(item.n.clone(), text)),
            Out::Tool => {
                page.acts.push(Act::Call("tool_button", json!([self.sel.clone(), self.sub.clone(), item.n.clone()]), Rk::Mut));
            }
            Out::Clear => page.acts.push(Act::SetProp(item.n.clone(), String::new())),
            Out::NewRes(class) => page.acts.push(Act::Call(
                "newres",
                json!([self.sel.clone(), self.sub.clone(), item.n.clone(), self.newres_arg(&class)]),
                Rk::Mut,
            )),
            Out::Toggle | Out::None => {}
        }
    }

    /// Why the engine wants this property no longer used.
    fn outdated(&self, name: &str) -> Option<String> {
        crate::gdscript::docs::get()
            .and_then(|d| d.member(&self.sel_class(), name))
            .map(|(_, m)| m.deprecated.clone())
            .filter(|why| !why.is_empty())
    }

    /// The name of a row: its tooltip, its menu, and the marks at its end. The marks take their room from the name, so the
    /// value never moves.
    fn name_part(
        &self,
        ui: &mut egui::Ui,
        row: &Row,
        rect: egui::Rect,
        link: Option<(egui::Id, bool)>,
        warning: Option<&str>,
        page: &mut Page,
    ) -> NameActs {
        let item = row.item;
        let id = egui::Id::unique((page.salt, &item.n, "name"));
        let label = kit::name(ui, ui.interact(rect, id, egui::Sense::click()), &format!("{}: menu", row.label));
        let mut tip = format!("{}\nIn scripts: {}", row.label, item.n);
        if let Some(why) = warning {
            tip += &format!("\nDeprecated: {}", crate::gdscript::docs::tooltip(why, "", false));
        }
        let label = label.on_hover_text(tip);
        let mut did = NameActs::default();
        crate::ui::menu::right_click(&label, |ui| self.name_menu(ui, item, page.acts, &mut did));
        let mut at = rect.right_center() - vec2(MARK_W / 2.0, 0.0);
        if item.r {
            did.reset |= mark(ui, at, id.with("reset"), "reset", false, "Back to the default").clicked();
            at.x -= MARK_W;
        }
        if let Some((flag, first)) = link {
            let linked: bool = ui.data(|d| d.get_temp(flag)).unwrap_or(first);
            let (icon, tip) = if linked {
                ("link", "Linked: all sizes change together. Click to unlink")
            } else {
                ("unlink", "Link: change all sizes together, keeping their ratio")
            };
            if mark(ui, at, id.with("link"), icon, linked, tip).clicked() {
                ui.data_mut(|d| d.insert_temp(flag, !linked));
            }
        }
        did
    }

    fn name_menu(&self, ui: &mut egui::Ui, item: &PropItem, acts: &mut Vec<Act>, did: &mut NameActs) {
        let pinned = self.xf.x.insp.pinned(&item.n);
        let clip_id = egui::Id::unique("insp_clip");
        if item.t != RESOURCE && crate::ui::menu::item(ui, "copy", "Copy value").clicked() {
            ui.ctx().copy_text(item.s.clone());
            ui.data_mut(|d| d.insert_temp(clip_id, (item.t, item.s.clone())));
            ui.close();
        }
        let clip: Option<(i64, String)> = ui.data(|d| d.get_temp(clip_id));
        if item.t != RESOURCE
            && crate::ui::menu::item_if(ui, clip.as_ref().is_some_and(|c| c.0 == item.t), "paste", "Paste value").clicked()
        {
            if let Some((_, value)) = clip {
                acts.push(Act::SetProp(item.n.clone(), value));
            }
            ui.close();
        }
        if crate::ui::menu::item(ui, "copy", "Copy property path").clicked() {
            ui.ctx().copy_text(item.n.clone());
            ui.close();
        }
        ui.separator();
        let (icon, text) = if pinned { ("unpin", "Unpin from the top") } else { ("pin", "Pin to the top") };
        if crate::ui::menu::item(ui, icon, text).clicked() {
            ui.data_mut(|d| d.insert_temp(pin_ask(), item.n.clone()));
            ui.close();
        }
        if crate::ui::menu::item_if(ui, item.r, "reset", "Back to the default").clicked() {
            did.reset = true;
            ui.close();
        }
        if item.t == RESOURCE {
            ui.separator();
            self.res_slot_menu(ui, item, acts);
        }
    }

    /// Whether a key of this value can go into the open animation.
    pub(super) fn keyable(&self, item: &PropItem) -> bool {
        self.tool_open(Bottom::Anim)
            && !self.anim_for.is_empty()
            && !self.anim_cur.is_empty()
            && self.sub.is_empty()
            && self.sel != self.anim_for
            && matches!(item.t, 1..=21)
    }

    pub(super) fn key_button(&self, ui: &mut egui::Ui, item: &PropItem, acts: &mut Vec<Act>) {
        if theme::icon_btn(ui, "key", &format!("Key {} at {:.2} s in {}", item.n, self.anim_time, self.anim_cur)).clicked() {
            acts.push(Act::Call(
                "anim_key",
                json!([self.anim_for.clone(), self.anim_cur.clone(), self.sel.clone(), item.n.clone(), self.anim_time]),
                Rk::Toast,
            ));
            acts.push(Act::Call("anims", json!([self.anim_for.clone()]), Rk::Anims));
        }
    }

    /// The value of a row, in the room its column has.
    fn trait_value(&self, ui: &mut egui::Ui, item: &PropItem, page: &mut Page) -> Out {
        let keyable = self.keyable(item);
        let room = ui.available_width() - if keyable { size::ICON_BUTTON + ui.spacing().item_spacing.x } else { 0.0 };
        let area = egui::Rect::from_min_size(ui.cursor().min, vec2(room.max(0.0), size::CONTROL));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_x_y_ranges(area.x_range(), ui.clip_rect().y_range())));
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        let out = if item.t == RESOURCE && item.h != HINT_NODE {
            self.resource_value(&mut child, item, page)
        } else {
            prop_edit(&mut child, item, page.salt, &self.resclasses, page.want, page.pick)
        };
        ui.allocate_rect(
            egui::Rect::from_min_size(area.min, vec2(area.width(), child.min_rect().height().max(size::CONTROL))),
            egui::Sense::hover(),
        );
        if keyable {
            self.key_button(ui, item, page.acts);
        }
        out
    }

    /// A slot for a resource: its picture, its name (a click shows its values here) and its menu.
    fn resource_value(&self, ui: &mut egui::Ui, item: &PropItem, page: &mut Page) -> Out {
        if item.res.is_empty() {
            theme::named(crate::ui::menu::field(ui, "None", |ui| self.res_slot_menu(ui, item, page.acts)), &item.n.replace('_', " "));
            return Out::None;
        }
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        if item.res.starts_with("AudioStream") && item.rp.starts_with("res://") {
            if theme::icon_btn(ui, "play", "Listen").clicked() {
                page.acts.push(Act::Call("audio_preview", json!([item.rp]), Rk::Toast));
            }
            if theme::icon_btn(ui, "stop", "Stop").clicked() {
                page.acts.push(Act::Call("audio_preview", json!([""]), Rk::Quiet));
            }
        }
        if item.rp.starts_with("res://") && !item.rp.contains("::") {
            self.asset_chip(ui, &item.rp);
        }
        let open = self.inline_open(ui, item);
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(("inline_open", &item.n)), open));
        let room = (ui.available_width() - size::ICON_BUTTON - size::GAP_S).max(0.0);
        let out = ui
            .allocate_ui_with_layout(vec2(room, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_max_width(room);
                prop_edit(ui, item, page.salt, &self.resclasses, page.want, page.pick)
            })
            .inner;
        let more = theme::icon_btn(ui, "down", "This resource: new, load, edit, copy or clear");
        crate::ui::menu::of(&more).show(|ui| self.res_slot_menu(ui, item, page.acts));
        out
    }

    /// A file from Assets or a node from the scene tree, dropped on a row that takes it.
    fn take_drop(&self, ui: &egui::Ui, item: &PropItem, row: &egui::Response, acts: &mut Vec<Act>) {
        let takes_file = item.t == RESOURCE && item.h != HINT_NODE;
        let takes_node = item.t == NODE_PATH || (item.t == RESOURCE && item.h == HINT_NODE);
        let file_fits = |path: &str| -> bool {
            let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let wanted = super::panels::class_exts(&item.hs);
            path.starts_with("res://")
                && (wanted.contains(&ext.as_str()) || ext == "tres" || ext == "res" || (wanted.is_empty() && ext != "gd"))
        };
        let hovering = (takes_file && row.dnd_hover_payload::<String>().is_some_and(|p| file_fits(&p)))
            || (takes_node && row.dnd_hover_payload::<super::types::NodeDrop>().is_some());
        if hovering {
            theme::look::tile_edge(ui.painter(), row.rect, theme::look::State::Selected);
        }
        if takes_file && let Some(dropped) = dropped::<String>(&row).filter(|p| file_fits(p)) {
            acts.push(Act::SetProp(item.n.clone(), dropped.to_string()));
        }
        if takes_node && let Some(dropped) = dropped::<super::types::NodeDrop>(&row) {
            let target = if item.t == NODE_PATH && !dropped.path.starts_with('%') {
                super::panels::relative_path(&self.sel, &dropped.path)
            } else {
                dropped.path.clone()
            };
            if !(item.t == RESOURCE && target.starts_with('%')) {
                acts.push(Act::SetProp(item.n.clone(), target));
            }
        }
    }

    pub(super) fn inline_flag(&self, name: &str) -> egui::Id {
        egui::Id::unique(("inline_resource", &self.sel, &self.sub, name))
    }

    pub(super) fn inline_key(&self, name: &str) -> String {
        format!("{}|{}|{}", self.sel, self.sub.join("/"), name)
    }

    /// Whether the values of the resource in `item` are shown under its row.
    fn inline_open(&self, ui: &egui::Ui, item: &PropItem) -> bool {
        item.t == RESOURCE && !item.res.is_empty() && ui.data(|d| d.get_temp::<bool>(self.inline_flag(&item.n))).unwrap_or(false)
    }

    fn inline_values(&self, ui: &mut egui::Ui, item: &PropItem, page: &mut Page) {
        let key = self.inline_key(&item.n);
        let Some(found) = self.xf.x.inline.get(&key) else {
            ui.label(RichText::new("Loading…").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            let asked = egui::Id::unique(("inline_asked", &key));
            let now = ui.input(|i| i.time);
            if ui.data(|d| d.get_temp::<f64>(asked)).is_none_or(|at| now - at > 1.0) {
                ui.data_mut(|d| d.insert_temp(asked, now));
                let mut deeper = self.sub.clone();
                deeper.push(item.n.clone());
                page.acts.push(Act::Call("props", json!([self.sel.clone(), deeper]), Rk::Inline(key)));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        let parts = sections::sections(found, &item.res, &Shown::default());
        let rows = ui.indent(("inline_values", &key), |ui| {
            if parts.is_empty() {
                ui.label(RichText::new("Nothing to set here").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            }
            for (part, group) in parts.iter().flat_map(|part| part.groups.iter().map(move |group| (part, group))) {
                let quiet = part.purpose == sections::Purpose::Advanced;
                let title = if group.name.is_empty() && quiet { part.title.as_str() } else { group.name.as_str() };
                if title.is_empty() {
                    group.rows.iter().for_each(|row| self.inline_row(ui, item, row, &key, page));
                    continue;
                }
                self.fold(ui, &format!("inline {key} {title}"), title, false).plain().show(ui, |ui| {
                    group.rows.iter().for_each(|row| self.inline_row(ui, item, row, &key, page));
                });
            }
        });
        rows.response.on_hover_cursor(egui::CursorIcon::Default);
    }

    /// One value of the resource `slot` holds.
    fn inline_row(&self, ui: &mut egui::Ui, slot: &PropItem, row: &Row, key: &str, page: &mut Page) {
        let value = row.item;
        let salt = format!("{} inline {key}", page.salt);
        let below = stands_below(value);
        let mut no_classes = None;
        let mut out = Out::None;
        let mut edit = |ui: &mut egui::Ui| prop_edit(ui, value, &salt, &self.resclasses, &mut no_classes, page.pick);
        kit::PropRow::new(&row.label).unit(&name_unit(value)).help(&value.n).changed(value.r).show(ui, |ui| {
            if !below {
                out = edit(ui);
            }
        });
        if below {
            out = edit(ui);
        }
        match out {
            Out::Set(text) => page.acts.push(Act::SetInline(slot.n.clone(), value.n.clone(), text)),
            Out::Clear => page.acts.push(Act::SetInline(slot.n.clone(), value.n.clone(), String::new())),
            _ => {}
        }
    }
}
