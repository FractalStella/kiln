use crate::{tabs::{Tab, TabCtx}, team::{self, Member, Team}, theme};
use eframe::egui::{self, vec2};

pub struct TeamTab { team: Team, sel: usize, error: String }
pub fn new() -> Box<dyn Tab> { Box::new(TeamTab { team: team::load(), sel: 0, error: String::new() }) }

impl Tab for TeamTab {
    fn id(&self) -> &'static str { "team" }
    fn title(&self) -> &'static str { "TEAM" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let before = self.team.clone(); let mut add = false; let mut remove = None;
        theme::top_bar(ui, "team", |ui| { ui.label(egui::RichText::new("Shared by every project").color(theme::BONE2)); }, |ui| { if theme::primary_button(ui, "plus", "Add person", "Add a teammate").clicked() { add = true; } });
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("team_add"))).is_some() { add = true; }
        if add { self.team.members.push(Member { colour: team::COLOURS[self.team.members.len() % team::COLOURS.len()], ..Default::default() }); self.sel = self.team.members.len() - 1; }
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));
        egui::Panel::left("team_list").default_size(260.0).size_range(200.0..=380.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (k, m) in self.team.members.iter().enumerate() { ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover()); ui.painter().circle_filled(r.center(), 10.0, egui::Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, m.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase(), egui::FontId::new(9.0, theme::semibold()), egui::Color32::WHITE);
                let label = if m.name.trim().is_empty() { "New person".to_string() } else { m.name.clone() };
                if ui.add(egui::Button::selectable(k == self.sel, if m.role.is_empty() { label } else { format!("{label}  ·  {}", m.role) }).truncate().min_size(vec2(ui.available_width(), 24.0))).clicked() { self.sel = k; }
            }); }
        }); }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
            let Some(m) = self.team.members.get_mut(self.sel) else { let r = ui.max_rect(); if theme::empty_state(ui, r, "Nobody here yet", "", &["Add person"]).is_some() { ui.data_mut(|d| d.insert_temp(egui::Id::new("team_add"), true)); } return };
            egui::Grid::new("team_person").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                for (label, value, hint) in [("Name", &mut m.name, "As you want it on cards"), ("Role", &mut m.role, "Art, code, sound…"), ("E-mail", &mut m.email, "The address on their commits"), ("GitHub", &mut m.github, "@handle")] { ui.label(egui::RichText::new(label).color(theme::BONE2)); ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(320.0)); ui.end_row(); }
                ui.label(egui::RichText::new("Colour").color(theme::BONE2)); ui.horizontal(|ui| { for c in team::COLOURS { let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::click()); ui.painter().circle_filled(r.center(), 8.0, egui::Color32::from_rgb(c[0], c[1], c[2])); if m.colour == c { ui.painter().circle_stroke(r.center(), 10.0, egui::Stroke::new(2.0, theme::BONE)); } if resp.clicked() { m.colour = c; } } }); ui.end_row();
                ui.label(egui::RichText::new("Notes").color(theme::BONE2)); ui.add(egui::TextEdit::multiline(&mut m.notes).desired_rows(3).desired_width(320.0)); ui.end_row();
            });
            ui.add_space(10.0);
            if ui.button(egui::RichText::new("Remove from the team").color(theme::DANGER)).on_hover_text("Cards they own keep their name").clicked() { remove = Some(self.sel); }
            if !self.error.is_empty() { ui.colored_label(theme::DANGER, &self.error); }
        });
        if let Some(k) = remove { self.team.members.remove(k); }
        if self.team != before { self.error = team::store(&self.team).err().unwrap_or_default(); }
    }
    fn help(&self) -> &'static str { "Add the people you work with. The Board offers them as card owners in their colour, and commit history in Projects shows their names when the e-mail or name on a commit matches" }
    fn revision(&self) -> Option<u64> { Some(0) }
}
