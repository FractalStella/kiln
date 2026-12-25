//! The Projects panel: every project on this computer and, when signed in, the ones only on GitHub.
use super::*;
use crate::ui::menu;

/// A project's row: its name, and under it what kind it is and how it stands.
const ROW_H: f32 = 46.0;

const FILTERS: [(Filter, &str, &str); 7] = [
    (Filter::All, "All", "Every project"),
    (Filter::Godot, "Games", "Kiln and Godot games"),
    (Filter::Web, "Web", "Websites"),
    (Filter::Software, "Software", "Programs"),
    (Filter::Other, "Other", "Everything else"),
    (Filter::Cloud, "Not cloned", "Repositories on GitHub that are not on this computer"),
    (Filter::Removed, "Removed", "Projects you removed from the list. Right-click one to put it back"),
];

impl Projects {
    /// The two ways to get a project, for every menu that adds one. True when one was picked.
    pub(super) fn add_rows(&mut self, ui: &mut egui::Ui) -> bool {
        if menu::item(ui, "plus", "New project…").on_hover_text("Start a project from a template").clicked() {
            self.new = Some(NewForm { name: String::new(), template: 0 });
            return true;
        }
        if menu::item(ui, "import", "Clone from Git…").on_hover_text("Download a repository into your projects folder").clicked() {
            self.clone = Some(CloneForm { url: String::new(), name: String::new() });
            self.load_repos();
            return true;
        }
        false
    }

    /// Why the list is empty although there are projects: the search or the filter leaves none.
    pub(super) fn no_match(&self) -> Option<String> {
        let left_out = !self.list.is_empty() && self.matches().is_empty() && self.cloud_matches().is_empty();
        match (left_out, self.search.is_empty()) {
            (true, false) => Some(format!("No project matches “{}”", self.search)),
            (true, true) if self.filter != Filter::All => Some("No project in this filter".to_string()),
            (true, true) => Some("Every project is removed from the list".to_string()),
            _ => None,
        }
    }

    pub(super) fn clear_label(&self) -> &'static str {
        match (self.search.is_empty(), self.filter) {
            (false, _) => "Clear search",
            (true, Filter::All) => "Show the removed ones",
            _ => "Show all projects",
        }
    }

    pub(super) fn clear_search(&mut self) {
        let none_left = self.search.is_empty() && self.filter == Filter::All;
        self.search.clear();
        self.filter = if none_left { Filter::Removed } else { Filter::All };
    }

    fn matches(&self) -> Vec<usize> {
        let q = self.search.to_lowercase();
        let fits = |p: &Project| {
            let kind = if self.hidden(p) { self.filter == Filter::Removed } else { self.filter.takes(p.kind) };
            self.filter != Filter::Cloud && kind && (q.is_empty() || p.name().to_lowercase().contains(&q))
        };
        (0..self.list.len()).filter(|i| fits(&self.list[*i])).collect()
    }

    fn hidden(&self, p: &Project) -> bool {
        self.cfg.hidden.contains(&Self::key(&p.path))
    }

    /// Selects the first project that is on the list.
    pub(super) fn select_first(&mut self) {
        self.sel = self.list.iter().find(|p| !self.hidden(p)).map(|p| p.path.clone());
    }

    /// Takes a project off the list, or puts it back. Its files are never touched.
    pub(super) fn hide(&mut self, path: &Path, hide: bool) {
        let key = Self::key(path);
        if hide {
            self.cfg.hidden.insert(key);
            self.select_first();
            notify(Level::Success, "Off the list. Its files are still there, and the filter Removed shows it");
        } else {
            self.cfg.hidden.remove(&key);
            if self.cfg.hidden.is_empty() {
                self.filter = Filter::All;
            }
        }
        accounts::save(&self.cfg);
    }

    pub(super) fn list_panel(&mut self, ui: &mut egui::Ui) {
        let line = vec2(ui.available_width(), size::CONTROL);
        ui.allocate_ui_with_layout(line, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            menu::icon(ui, "plus", "Add project", |ui| {
                if self.add_rows(ui) {
                    ui.close();
                }
            });
            // Nothing to search or to filter yet.
            if self.list.is_empty() && self.cloud.is_empty() {
                return;
            }
            let shown = FILTERS.iter().find(|f| f.0 == self.filter).map_or("", |f| f.1);
            let label = if self.filter == Filter::All { "" } else { shown };
            let button = theme::icon_text_button(ui, "filter", label, self.filter != Filter::All, "Which projects to list");
            menu::of(&button).show(|ui| {
                let any_removed = !self.cfg.hidden.is_empty();
                for (filter, name, tip) in FILTERS.into_iter().filter(|f| f.0 != Filter::Removed || any_removed) {
                    menu::value(ui, &mut self.filter, filter, name).on_hover_text(tip);
                }
            });
            let room = vec2(ui.available_width(), size::CONTROL);
            ui.add_sized(room, theme::kit::TextEdit::search(&mut self.search, "Search"));
        });
        ui.add_space(size::GAP_S);
        if self.rx.is_some() {
            ui.label(egui::RichText::new("Scanning…").color(theme::TEXT_MUTED));
        }
        // With nothing selected the middle of the screen says it, so the list stays quiet.
        if let Some(note) = self.no_match().filter(|_| self.open_project().is_some()) {
            ui.label(egui::RichText::new(note).color(theme::TEXT_SECONDARY));
            if theme::btn(ui, self.clear_label()).clicked() {
                self.clear_search();
            }
        }
        let shown = self.matches();
        let mut pick = None;
        let mut pick_cloud = None;
        let mut acts = vec![];
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for i in shown {
                let p = &self.list[i];
                let on = self.sel_cloud.is_none() && self.sel.as_ref() == Some(&p.path);
                let row = project_row(ui, p, on);
                let asked = acts.len();
                menu::right_click(&row, |ui| {
                    headline::project_menu(ui, p, &self.pcfg(&p.path).editor, &mut acts);
                    ui.separator();
                    let (icon, label, tip) = if self.hidden(p) {
                        ("reset", "Put back in the list", "Show it with the others again")
                    } else {
                        ("delete", "Remove from the list", "Its files stay where they are")
                    };
                    if menu::item(ui, icon, label).on_hover_text(tip).clicked() {
                        acts.push(Act::Hide(!self.hidden(p)));
                        ui.close();
                    }
                });
                // What the menu asked for is done to the selected project.
                if row.clicked() || acts.len() > asked {
                    pick = Some(p.path.clone());
                }
            }
            if matches!(self.filter, Filter::All | Filter::Cloud) || !self.cloud_matches().is_empty() {
                pick_cloud = self.cloud_section(ui, self.filter == Filter::All);
            }
        });
        if let Some(path) = pick {
            self.sel = Some(path);
            self.sel_cloud = None;
        }
        self.acts.extend(acts);
        if pick_cloud.is_some() {
            self.sel_cloud = pick_cloud;
        }
    }
}

/// A row of the list: a name over a line about it, with a mark in the colour of its kind.
pub(super) fn two_line_row(ui: &mut egui::Ui, name: &str, about: &str, on: bool, mark: Color32) -> egui::Response {
    let (rect, resp) = theme::kit::hand_drawn_selected(ui, vec2(ui.available_width(), ROW_H), egui::Sense::click(), name, on);
    let pa = ui.painter();
    theme::look::row(pa, rect, theme::look::State::row(on, resp.hovered()));
    pa.rect_filled(Rect::from_min_size(rect.min + vec2(4.0, 6.0), vec2(3.0, 34.0)), 1.5, mark);
    let font = egui::FontId::proportional(theme::text::BODY);
    for (y, text, ink) in [(14.0, name, theme::TEXT), (32.0, about, theme::TEXT_MUTED)] {
        let at = rect.min + vec2(14.0, y);
        theme::text_fit(pa, at, egui::Align2::LEFT_CENTER, text, font.clone(), ink, rect.width() - 20.0, false);
    }
    resp
}

fn project_row(ui: &mut egui::Ui, p: &Project, on: bool) -> egui::Response {
    let about = format!("{}, {}", p.label(), p.status());
    two_line_row(ui, &p.name(), &about, on, kind_col(p.kind)).on_hover_text(p.path.to_string_lossy())
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/list_ui/tests.rs"]
mod tests;
