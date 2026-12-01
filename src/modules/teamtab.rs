use crate::{
    tabs::{Tab, TabCtx},
    team::{self, Member, Team},
    theme,
};
use eframe::egui::{self, vec2};

fn who_am_i() -> Option<Member> {
    let config = git2::Config::open_default().ok()?;
    let name = config.get_string("user.name").ok().filter(|n| !n.trim().is_empty())?;
    let login = crate::tabs::projects::net::load().login;
    Some(Member {
        name,
        email: config.get_string("user.email").unwrap_or_default(),
        github: if login.is_empty() { String::new() } else { format!("@{login}") },
        ..Default::default()
    })
}

pub struct TeamTab {
    team: Team,
    sel: usize,
    error: String,
    from: Option<std::path::PathBuf>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(TeamTab { team: team::load(), sel: 0, error: String::new(), from: team::source() })
}

impl Tab for TeamTab {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        vec![("team.json".to_string(), serde_json::to_vec(&self.team).unwrap_or_default())]
    }
    fn undo_restore(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let Some(team) = e.get("team.json").and_then(|b| serde_json::from_slice::<Team>(b).ok()) else { return };
        self.team = team;
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));
        self.error = team::store(&self.team).err().unwrap_or_default();
    }
    fn id(&self) -> &'static str {
        "team"
    }
    fn title(&self) -> &'static str {
        "TEAM"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if self.from != team::source() {
            self.from = team::source();
            self.team = team::load();
            self.sel = 0;
            self.error.clear();
        }
        let project = crate::workspace::current_folder();
        let mut own = project.as_deref().is_some_and(|p| team::own_file(p).is_file());
        let mut switch_own = false;
        {
            let (delete, rename) = theme::list_keys(ui.ctx());
            if delete && self.sel < self.team.members.len() {
                crate::tabs::notify(crate::tabs::Level::Info, "Removed from the team. Ctrl+Z brings them back");
                if self.team.members[self.sel].name == self.team.me {
                    self.team.me.clear();
                }
                self.team.members.remove(self.sel);
                self.sel = self.sel.saturating_sub(1);
                self.error = team::store(&self.team).err().unwrap_or_default();
            }
            if rename {
                ui.ctx().memory_mut(|m| m.request_focus(egui::Id::new(("team_field", "Name"))));
            }
        }
        let before = self.team.clone();
        let mut add = false;
        let mut remove = None;
        let mut claim: Option<String> = None;
        let mut add_me = false;
        let known_me = !self.team.me.is_empty();
        theme::top_bar(
            ui,
            "team",
            |ui| {
                match &project {
                    Some(_) => {
                        if crate::forge_ui::toggle(
                            ui,
                            &mut own,
                            "Only for this project",
                            "On: this project keeps its own people, saved in its folder. Off: one team for every project",
                        ) {
                            switch_own = true;
                        }
                    }
                    None => {
                        ui.label(egui::RichText::new("Shared by every project").color(theme::BONE2));
                    }
                }
                if !known_me
                    && theme::quiet_button(
                        ui,
                        "Add me from my git sign-in",
                        "Uses the name and e-mail your commits already have, and your GitHub name if you are signed in",
                    )
                    .clicked()
                {
                    add_me = true;
                }
            },
            |ui| {
                if theme::primary_button(ui, "plus", "Add person", "Add a teammate").clicked() {
                    add = true;
                }
            },
        );
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("team_add"))).is_some() {
            add = true;
        }
        if switch_own {
            if let Some(p) = &project {
                match team::set_own(p, own) {
                    Ok(()) => {
                        self.team = team::load();
                        self.from = team::source();
                        self.sel = 0;
                    }
                    Err(e) => self.error = e,
                }
                return;
            }
        }
        if add_me {
            match who_am_i() {
                Some(me) => {
                    let at = self.team.members.iter().position(|m| {
                        (!me.email.is_empty() && m.email.eq_ignore_ascii_case(&me.email))
                            || (!me.name.is_empty() && m.name.eq_ignore_ascii_case(&me.name))
                    });
                    self.sel = match at {
                        Some(k) => k,
                        None => {
                            let mut made = me;
                            made.colour = team::COLOURS[self.team.members.len() % team::COLOURS.len()];
                            self.team.members.push(made);
                            self.team.members.len() - 1
                        }
                    };
                    self.team.me = self.team.members[self.sel].name.clone();
                }
                None => self.error = "Git has no name set on this computer. Add yourself with 'Add person', then press 'This is me'".into(),
            }
        }
        if add {
            self.team.members.push(Member { colour: team::COLOURS[self.team.members.len() % team::COLOURS.len()], ..Default::default() });
            self.sel = self.team.members.len() - 1;
        }
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));
        egui::Panel::left("team_list").default_size(260.0).size_range(200.0..=380.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (k, m) in self.team.members.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 10.0, egui::Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]));
                            ui.painter().text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                m.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase(),
                                egui::FontId::new(11.0, theme::semibold()),
                                egui::Color32::WHITE,
                            );
                            let label = if m.name.trim().is_empty() { "New person".to_string() } else { m.name.clone() };
                            if ui
                                .add(
                                    egui::Button::selectable(
                                        k == self.sel,
                                        if m.role.is_empty() { label } else { format!("{label}  ·  {}", m.role) },
                                    )
                                    .truncate()
                                    .min_size(vec2(ui.available_width(), 24.0)),
                                )
                                .clicked()
                            {
                                self.sel = k;
                            }
                        });
                    }
                });
            })
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let Some(m) = self.team.members.get_mut(self.sel) else {
                    let r = ui.max_rect();
                    if theme::empty_state(ui, r, "Nobody here yet", "", &["Add person"]).is_some() {
                        ui.data_mut(|d| d.insert_temp(egui::Id::new("team_add"), true));
                    }
                    return;
                };
                egui::Grid::new("team_person").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                    let was = m.name.clone();
                    for (label, value, hint) in [
                        ("Name", &mut m.name, "As you want it on cards"),
                        ("Role", &mut m.role, "Art, code, sound…"),
                        ("E-mail", &mut m.email, "The address on their commits"),
                        ("GitHub", &mut m.github, "@handle"),
                    ] {
                        ui.label(egui::RichText::new(label).color(theme::BONE2));
                        ui.add(
                            egui::TextEdit::singleline(value).id(egui::Id::new(("team_field", label))).hint_text(hint).desired_width(320.0),
                        );
                        ui.end_row();
                    }
                    if m.name != was && self.team.me == was {
                        self.team.me = m.name.clone();
                    }
                    ui.label(egui::RichText::new("Colour").color(theme::BONE2));
                    ui.horizontal(|ui| {
                        for c in team::COLOURS {
                            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::click());
                            ui.painter().circle_filled(r.center(), 8.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                            if m.colour == c {
                                ui.painter().circle_stroke(r.center(), 10.0, egui::Stroke::new(2.0, theme::BONE));
                            }
                            if resp.clicked() {
                                m.colour = c;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(egui::RichText::new("Notes").color(theme::BONE2));
                    ui.add(egui::TextEdit::multiline(&mut m.notes).desired_rows(3).desired_width(320.0));
                    ui.end_row();
                });
                ui.add_space(10.0);
                if !m.name.trim().is_empty() && self.team.me != m.name {
                    if crate::theme::primary_button(
                        ui,
                        "",
                        "This is me",
                        "Cards and commits with this name, e-mail or GitHub handle count as yours",
                    )
                    .clicked()
                    {
                        claim = Some(m.name.clone());
                    }
                } else if !m.name.trim().is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("✔ This is you").color(theme::MOSS));
                        if ui.button("Not me").clicked() {
                            claim = Some(String::new());
                        }
                    });
                    if let Some(folder) = crate::workspace::current_folder() {
                        let id = egui::Id::new(("team_mine", &folder, &m.name));
                        let now = ui.input(|i| i.time);
                        type Slot = std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<crate::overview::Data>>>>;
                        let mut held: (f64, Slot, std::sync::Arc<crate::overview::Data>) =
                            ui.data(|d| d.get_temp(id)).unwrap_or((f64::NEG_INFINITY, Default::default(), Default::default()));
                        if let Some(fresh) = held.1.lock().ok().and_then(|mut s| s.take()) {
                            held.2 = fresh;
                        }
                        if now - held.0 > 20.0 {
                            held.0 = now;
                            let (slot, folder, ctx) = (held.1.clone(), folder.clone(), ui.ctx().clone());
                            std::thread::spawn(move || {
                                let made = std::sync::Arc::new(crate::overview::gather(&folder, ""));
                                if let Ok(mut s) = slot.lock() {
                                    *s = Some(made);
                                }
                                ctx.request_repaint();
                            });
                        }
                        ui.data_mut(|d| d.insert_temp(id, held.clone()));
                        let data = held.2;
                        let me = Team { members: vec![m.clone()], me: m.name.clone() };
                        let cards: Vec<&crate::overview::Task> =
                            data.tasks.iter().filter(|t| crate::overview::mine(&me, &t.who, "")).collect();
                        theme::section(ui, &format!("Your open cards in this project: {}", cards.len()));
                        for t in cards.iter().take(12) {
                            ui.label(format!("• {}  ({})", t.title, t.column));
                        }
                        if let Some(git) = &data.git {
                            let own: Vec<&crate::overview::Commit> =
                                git.commits.iter().filter(|c| crate::overview::mine(&me, &c.who, &c.email)).collect();
                            theme::section(ui, &format!("Your recent commits: {}", own.len()));
                            for c in own.iter().take(10) {
                                ui.label(format!("• {}", c.summary));
                            }
                        }
                    }
                }
                ui.add_space(10.0);
                if ui
                    .button(egui::RichText::new("Remove from the team").color(theme::DANGER))
                    .on_hover_text("Cards they own keep their name")
                    .clicked()
                {
                    remove = Some(self.sel);
                }
                if !self.error.is_empty() {
                    ui.colored_label(theme::DANGER, &self.error);
                }
            });
        });
        if let Some(name) = claim {
            self.team.me = name;
        }
        if let Some(k) = remove {
            crate::tabs::notify(crate::tabs::Level::Info, "Removed from the team. Ctrl+Z brings them back");
            if self.team.members[k].name == self.team.me {
                self.team.me.clear();
            }
            self.team.members.remove(k);
        }
        if self.team != before {
            self.error = team::store(&self.team).err().unwrap_or_default();
        }
    }
    fn help(&self) -> &'static str {
        "Add the people you work with. The Board offers them as card owners in their colour, and commit history in Projects shows their names when the e-mail or name on a commit matches"
    }
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
}
