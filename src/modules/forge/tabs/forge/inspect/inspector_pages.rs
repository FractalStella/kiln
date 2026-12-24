//! The Properties panel: a header, the row that finds a property, and the sections of inspect/sections.rs.
use super::kind_glyphs;
use super::kinds;
use super::panels::Pk;
use super::sections::{self, MORE, Purpose, Section, Shown};
use super::*;
use crate::theme::size;
use eframe::egui::{RichText, collapsing_header::CollapsingState, vec2};

/// The air at the sides of the rows, inside the rail and the scroll bar.
const PAGE_MARGIN: egui::Margin = egui::Margin { left: size::GAP_S as i8, right: size::GAP_M as i8, top: 0, bottom: size::GAP_L as i8 };

/// How many selected nodes Back remembers.
const HISTORY_MOST: usize = 60;

#[derive(Default)]
pub struct Pages {
    pins: Option<Vec<String>>,
    /// Only the properties that differ from their default.
    pub changed_only: bool,
    /// Every section opened or closed at once, for the node it was asked for. The number tells one ask from the next.
    pub all: (u64, bool, String),
    /// The node whose Script section is to be opened and brought into view, once it is the selected one.
    pub to_script: Option<String>,
    /// The node whose properties the engine sent last: a moment after a click this is still the one before.
    pub props_of: String,
    pub link: super::links::LinkForm,
    pub new_group: String,
}

impl Pages {
    pub fn pinned(&self, name: &str) -> bool {
        self.pins.as_ref().is_some_and(|pins| pins.iter().any(|pin| pin == name))
    }
}

/// What every row needs to draw itself.
pub(super) struct Page<'a, 'p> {
    pub salt: &'a str,
    pub want: &'a mut Option<String>,
    pub pick: &'a Pk<'p>,
    pub acts: &'a mut Vec<Act>,
}

/// True while the user is in the middle of an edit: a press that started in `area`, any drag, a field inside `area` with the keyboard,
/// or an open dropdown or colour picker. The edit ends on release, focus lost (Enter, Tab out, Esc, a click elsewhere).
pub(super) fn editing(ctx: &egui::Context, area: egui::Rect) -> bool {
    let typing = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| area.intersects(r.rect));
    let pressed_here = ctx.input(|i| i.pointer.press_origin().is_some_and(|p| area.contains(p)));
    typing || pressed_here || ctx.dragged_id().is_some() || ctx.any_popup_open()
}

/// The inspector's layout rule: while an edit runs (`held` is the rows shown when it began) no row appears, leaves or
/// moves, so nothing shifts under the cursor. Values, changed marks and their reset arrows stay live. Rows the host added
/// or dropped wait for the edit to end.
pub(super) fn hold_rows(fresh: &[PropItem], held: Option<&[PropItem]>) -> Vec<PropItem> {
    let Some(old) = held else { return fresh.to_vec() };
    let now: HashMap<(&str, &str, &str), &PropItem> = fresh.iter().map(|p| ((p.n.as_str(), p.cat.as_str(), p.group.as_str()), p)).collect();
    old.iter()
        .map(|o| match now.get(&(o.n.as_str(), o.cat.as_str(), o.group.as_str())) {
            Some(f) => PropItem { held_r: Some(o.listed()), ..(*f).clone() },
            None => o.clone(),
        })
        .collect()
}

fn pins_file() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("inspector_pins.json"))
}

impl Engine {
    pub(super) fn inspector_pins(&mut self) -> Vec<String> {
        self.xf
            .x
            .insp
            .pins
            .get_or_insert_with(|| {
                pins_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
            })
            .clone()
    }
    pub(super) fn toggle_pin(&mut self, name: &str) {
        let mut pins = self.inspector_pins();
        match pins.iter().position(|p| p == name) {
            Some(i) => {
                pins.remove(i);
            }
            None => pins.push(name.to_string()),
        }
        if let Some(file) = pins_file()
            && let Ok(bytes) = serde_json::to_vec(&pins)
        {
            let _ = crate::util::files::save_file(&file, &bytes);
        }
        self.xf.x.insp.pins = Some(pins);
    }

    /// The selected node's properties, its links or its groups.
    pub(super) fn traits_body(&mut self, ui: &mut egui::Ui, page: NodePage, acts: &mut Vec<Act>) {
        self.remember_selection();
        if self.sel.is_empty() || self.scene.is_none() {
            crate::theme::empty_note(ui, "select", "Nothing selected", "Click a node in the view or in the Scene panel.");
            return;
        }
        let whole = ui.available_rect_before_wrap();
        let (rail, rest) = whole.split_left_right_at_x(whole.left() + super::family_rail::WIDTH + size::GAP_S);
        let with_rail = page == NodePage::Properties && !self.sel.starts_with("@res:");
        if with_rail {
            let mut side = ui.new_child(egui::UiBuilder::new().id_salt("insp_rail").max_rect(rail));
            self.family_rail(&mut side, acts);
        }
        let room = if with_rail { rest } else { whole.with_min_x(whole.left() + size::GAP_M) };
        ui.scope_builder(egui::UiBuilder::new().id_salt("insp_page").max_rect(room), |ui| {
            self.inspector_bar(ui, acts);
            match page {
                NodePage::Properties => self.properties_page(ui, acts),
                NodePage::Links => side_page(ui, |ui| self.links_page(ui, acts)),
                NodePage::Groups => side_page(ui, |ui| self.groups_page(ui, acts)),
            }
        });
    }

    fn properties_page(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if !self.sub.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if theme::icon_text_button(ui, "left", "The node", false, "Back to the node").clicked() {
                    acts.push(Act::PopSub(0));
                }
                for (i, s) in self.sub.iter().enumerate() {
                    ui.label("›");
                    if crate::theme::kit::link(ui, s).clicked() {
                        acts.push(Act::PopSub(i + 1));
                    }
                }
            });
        }
        if self.xf.multi.len() > 1 {
            let count = crate::util::text::pl(format!("{} node(s) selected: edits apply to all", self.xf.multi.len()));
            ui.label(RichText::new(count).color(theme::ACCENT));
        }
        ui.horizontal(|ui| {
            let field = (ui.available_width() - size::ICON_BUTTON - ui.spacing().item_spacing.x).max(0.0);
            ui.add(crate::theme::kit::TextEdit::search(&mut self.prop_filter, "Find a property").desired_width(field));
            theme::icon_toggle(ui, &mut self.xf.x.insp.changed_only, "filter", "Only what you changed");
        });
        let find = self.prop_filter.trim().to_lowercase();
        let salt = format!("{}|{:?}", self.sel, self.sub);
        let project = self.project().unwrap_or_default();
        let sel = self.sel.clone();
        let pins = self.inspector_pins();
        let to_script = self.xf.x.insp.to_script.as_ref() == Some(&sel) && self.xf.x.insp.props_of == sel;
        if to_script {
            self.xf.x.insp.to_script = None;
        }
        let hold_id = egui::Id::unique("insp_held_rows");
        let key = (self.sel.clone(), self.sub.clone());
        let held: Option<Vec<PropItem>> = editing(ui.ctx(), ui.clip_rect())
            .then(|| ui.data(|d| d.get_temp::<((String, Vec<String>), Vec<PropItem>)>(hold_id)))
            .flatten()
            .filter(|(k, _)| *k == key)
            .map(|(_, rows)| rows);
        let props = hold_rows(&self.props, held.as_deref());
        ui.data_mut(|d| d.insert_temp(hold_id, (key, props.clone())));
        let elsewhere = self.shown_elsewhere();
        let shown = Shown { find: &find, changed_only: self.xf.x.insp.changed_only, pins: &pins, elsewhere: &elsewhere };
        let sections = sections::sections(&props, &self.props_cls, &shown);
        let pick = Pk { files: &self.files, proj: &project, tree: self.scene.as_ref().map(|s| &s.tree), sel: &sel };
        let mut want: Option<String> = None;
        let mut page = Page { salt: &salt, want: &mut want, pick: &pick, acts };
        egui::ScrollArea::vertical().id_salt("eng_props").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(PAGE_MARGIN).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if shown.filters() {
                    self.found_sections(ui, &sections, &mut page);
                } else {
                    self.all_sections(ui, &sections, to_script, &mut page);
                }
            });
        });
        if let Some(name) = ui.data_mut(|d| d.remove_temp::<String>(pin_ask())) {
            self.toggle_pin(&name);
        }
        if let Some(base) = want.filter(|base| !self.resclasses.contains_key(base)) {
            acts.push(Act::Call("resclasses", json!([base.clone()]), Rk::ResClasses(base)));
        }
    }

    /// Properties the header and the cards show: they are left out of the rows.
    fn shown_elsewhere(&self) -> Vec<&'static str> {
        let mut out = vec![];
        if self.header_shows_visible() {
            out.push("visible");
        }
        if self.card_shows_texture() {
            out.push("texture");
        }
        if kinds::is_a(&self.props_cls, "Control") {
            out.push("anchors_preset");
        }
        out
    }

    /// The rows a search or "Only what you changed" leaves, every section open.
    fn found_sections(&self, ui: &mut egui::Ui, sections: &[Section], page: &mut Page) {
        if sections.is_empty() {
            let why = if self.prop_filter.trim().is_empty() { "You changed nothing here" } else { "No property has that name" };
            ui.add_space(size::GAP_L);
            ui.label(RichText::new(why).color(theme::TEXT_MUTED));
        }
        for section in sections {
            theme::section(ui, &section.title);
            for group in &section.groups {
                // Two groups may each have a "Mode": the group says which one was found.
                if !group.name.is_empty() {
                    ui.label(RichText::new(&group.name).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
                }
                for row in &group.rows {
                    self.trait_row(ui, row, page);
                }
            }
        }
    }

    fn all_sections(&self, ui: &mut egui::Ui, sections: &[Section], to_script: bool, page: &mut Page) {
        let mut cards = false;
        for section in sections.iter().filter(|s| s.purpose != Purpose::Script && s.purpose != Purpose::Advanced) {
            // The cards of a kind (its material, its tools) stand right after its own section.
            if section.purpose > Purpose::Own && !cards {
                cards = true;
                self.special_cards(ui, page.acts);
            }
            self.section(ui, section, page);
        }
        if !cards {
            self.special_cards(ui, page.acts);
        }
        let own = |purpose: Purpose| sections.iter().find(|s| s.purpose == purpose);
        self.script_section(ui, own(Purpose::Script), to_script, page);
        if let Some(section) = own(Purpose::Advanced) {
            self.section(ui, section, page);
        }
    }

    fn section(&self, ui: &mut egui::Ui, section: &Section, page: &mut Page) {
        let purpose = section.purpose;
        let fold = self.fold(ui, &format!("section {purpose:?}"), &section.title, purpose.open());
        let class = self.props_cls.clone();
        let fold = match purpose {
            Purpose::Own => {
                fold.icon_with(move |p, at| kind_glyphs::paint(p, at, kinds::glyph_of(&class), kinds::thing_of(&class).colour()))
            }
            _ => fold.icon(purpose.icon(), theme::TOOL),
        };
        let shown = fold.show(ui, |ui| {
            match purpose {
                Purpose::Own if self.card_shows_texture() => self.sprite_card(ui, page.acts),
                Purpose::Layout => self.layout_card(ui, page.acts),
                _ => {}
            }
            self.groups_of(ui, section, page);
            if purpose == Purpose::Advanced && self.sub.is_empty() {
                self.metadata_form(ui, page.salt, page.acts);
            }
        });
        if shown.body_returned.is_none() {
            match section.groups.iter().flat_map(|group| &group.rows).find_map(|row| choice_name(row.item)) {
                Some(mode) if purpose == Purpose::Baking => head_note(ui, &shown.header_response, mode),
                _ => changed_count(ui, &shown.header_response, section.changed()),
            }
        }
    }

    /// The node's script and the values it gives, in one place.
    fn script_section(&self, ui: &mut egui::Ui, section: Option<&Section>, bring: bool, page: &mut Page) {
        if section.is_none() && !self.has_script_slot() {
            return;
        }
        let fold = self.fold(ui, "section Script", "Script", true).icon(Purpose::Script.icon(), theme::Thing::Script.colour());
        let shown = fold.unfold(bring).show(ui, |ui| {
            self.script_rows(ui, page.acts);
            if let Some(section) = section {
                self.groups_of(ui, section, page);
            }
        });
        if bring {
            shown.header_response.scroll_to_me(Some(egui::Align::TOP));
        }
        if let Some(section) = section.filter(|_| shown.body_returned.is_none()) {
            changed_count(ui, &shown.header_response, section.changed());
        }
    }

    fn groups_of(&self, ui: &mut egui::Ui, section: &Section, page: &mut Page) {
        for group in &section.groups {
            if group.name.is_empty() {
                for row in &group.rows {
                    self.trait_row(ui, row, page);
                }
                continue;
            }
            // A section with nothing but its rare rows shows them without one more click.
            let open = group.name == MORE && section.groups.len() == 1;
            let shown = self.fold(ui, &format!("group {:?} {}", section.purpose, group.name), &group.name, open).plain().show(ui, |ui| {
                for row in &group.rows {
                    self.trait_row(ui, row, page);
                }
            });
            if shown.body_returned.is_none() {
                changed_count(ui, &shown.header_response, group.changed());
            }
        }
    }

    /// A fold of the inspector: open or closed as the user left it on any node, or as Expand all last asked for this one.
    pub(super) fn fold<'t>(&self, ui: &mut egui::Ui, salt: &str, title: &'t str, open: bool) -> crate::theme::kit::Fold<'t> {
        let (ask, all, node) = &self.xf.x.insp.all;
        let id = ui.make_persistent_id(egui::IdSalt::new(salt));
        let seen = id.with("all_seen");
        if *ask > 0 && *node == self.sel && ui.data(|d| d.get_temp::<u64>(seen)) != Some(*ask) {
            ui.data_mut(|d| d.insert_temp(seen, *ask));
            let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, open);
            state.set_open(*all);
            state.store(ui.ctx());
        }
        crate::theme::kit::Fold::new(title).id_salt(salt).default_open(open)
    }

    /// Opens or closes every section of the selected node.
    pub(super) fn fold_all(&mut self, open: bool) {
        let ask = self.xf.x.insp.all.0 + 1;
        self.xf.x.insp.all = (ask, open, self.sel.clone());
    }

    fn remember_selection(&mut self) {
        let current: String = self.sel.clone();
        let x = &mut self.xf.x;
        if current.is_empty() || x.sel_hist.get(x.sel_pos) == Some(&current) {
            return;
        }
        if x.sel_nav {
            x.sel_nav = false;
            return;
        }
        if !x.sel_hist.is_empty() {
            x.sel_hist.truncate(x.sel_pos + 1);
        }
        x.sel_hist.push(current);
        if x.sel_hist.len() > HISTORY_MOST {
            x.sel_hist.remove(0);
        }
        x.sel_pos = x.sel_hist.len() - 1;
    }

    fn metadata_form(&self, ui: &mut egui::Ui, salt: &str, acts: &mut Vec<Act>) {
        let id: egui::Id = egui::Id::unique(("add_metadata", salt));
        let mut buffer: (String, String) = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
        let shown_id = id.with("shown");
        let shown: bool = ui.data(|d| d.get_temp(shown_id)).unwrap_or(false);
        if !shown {
            if theme::quiet_button(ui, "Add extra data", "A named value kept on this node, for scripts to read").clicked() {
                ui.data_mut(|d| d.insert_temp(shown_id, true));
            }
            return;
        }
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 70.0) * 0.5).max(60.0);
            ui.add(crate::theme::kit::TextEdit::singleline(&mut buffer.0).hint_text("Name").desired_width(w));
            ui.add(crate::theme::kit::TextEdit::singleline(&mut buffer.1).hint_text("Value").desired_width(w));
            if crate::theme::btn(ui, "Add").clicked() && !buffer.0.trim().is_empty() {
                ui.data_mut(|d| d.insert_temp(shown_id, false));
                let text: String = buffer.1.trim().to_string();
                let value: Value = if text == "true" || text == "false" {
                    json!(text == "true")
                } else if let Ok(whole) = text.parse::<i64>() {
                    json!(whole)
                } else if let Ok(real) = text.parse::<f64>() {
                    json!(real)
                } else {
                    json!(text)
                };
                acts.push(Act::Call("meta", json!([self.sel.clone(), buffer.0.trim(), value]), Rk::Mut));
                buffer = (String::new(), String::new());
            }
        });
        ui.data_mut(|data| data.insert_temp(id, buffer));
    }
}

/// Where a row's menu leaves the name of the property to pin or unpin.
pub(super) fn pin_ask() -> egui::Id {
    egui::Id::unique("insp_pin_ask")
}

/// How many values differ from their default inside a closed section, at the end of its heading.
fn changed_count(ui: &egui::Ui, head: &egui::Response, changed: usize) {
    if changed > 0 {
        head_note(ui, head, format!("{changed} changed"));
    }
}

/// The choice a row stands on, by name.
fn choice_name(item: &PropItem) -> Option<String> {
    let now: i64 = item.s.trim().parse().ok()?;
    let named = super::panels::choices(&item.hs).into_iter().find(|(_, number)| *number == now);
    named.filter(|_| item.t == 2 && item.h == 2).map(|(name, _)| name)
}

/// The Links and Groups pages scroll by themselves and keep clear of the panel's right edge.
fn side_page(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE.inner_margin(egui::Margin { right: size::GAP_M as i8, ..Default::default() }).show(ui, body);
}

/// A few quiet words at the right end of a closed section.
fn head_note(ui: &egui::Ui, head: &egui::Response, text: String) {
    let at = head.rect.right_center() - vec2(size::GAP_S, 0.0);
    let font = egui::FontId::proportional(crate::theme::text::SMALL);
    ui.painter().text(at, egui::Align2::RIGHT_CENTER, text, font, theme::TEXT_MUTED);
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/inspector_pages/tests.rs"]
mod tests;
