use crate::{
    modules::{Tab, TabCtx, board::tabs::board::STATES},
    team::{self, Member, Team},
    theme,
    ui::dock::{self, PanelSpec, PanelTab},
};
use eframe::egui::{self, vec2};

const PEOPLE_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "team", name: "People", colour: theme::GROUP_3 }];

fn person_tab(name: &str) -> [PanelTab<'_>; 1] {
    [PanelTab { glyph: "user", name, colour: theme::GROUP_3 }]
}

fn state_chip(ui: &mut egui::Ui, state: u8) {
    let i = usize::from(state).min(STATES.len() - 1);
    let tint = match i {
        2 => theme::ACCENT,
        3 => theme::SUCCESS,
        _ => theme::TEXT_MUTED,
    };
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(theme::size::GAP_M, theme::size::GAP_M), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), theme::size::GAP_S, tint);
        ui.label(egui::RichText::new(STATES[i]).color(tint));
    });
}

fn git_identity() -> Option<Member> {
    let (name, email) = crate::platform::git::identity(None).filter(|(n, _)| !n.trim().is_empty())?;
    Some(Member { name, email, ..Default::default() })
}

type Fetched = std::sync::mpsc::Receiver<anyhow::Result<(Option<Member>, Vec<Member>)>>;

fn project_slug() -> Option<String> {
    let folder = crate::workspace::current_folder()?;
    let url = crate::platform::git::remote_url(&folder, "origin")?;
    crate::modules::git::tabs::projects::net::github_slug(&url)
}

pub struct TeamTab {
    team: Team,
    sel: usize,
    error: String,
    from: Option<std::path::PathBuf>,
    fetching: Option<Fetched>,
    slug: (Option<std::path::PathBuf>, Option<String>),
    github: (u64, Option<String>),
}
pub fn new() -> Box<dyn Tab> {
    Box::new(TeamTab {
        team: team::load(),
        sel: 0,
        error: String::new(),
        from: team::source(),
        fetching: None,
        slug: (None, None),
        github: (u64::MAX, None),
    })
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
        self.error = team::store(&self.team).err().map(|e| format!("{e:#}")).unwrap_or_default();
    }
    fn id(&self) -> &'static str {
        "team"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if self.from != team::source() {
            self.from = team::source();
            self.team = team::load();
            self.sel = 0;
            self.error.clear();
        }
        let project = crate::workspace::current_folder();
        if self.slug.0 != project {
            self.slug = (project.clone(), project_slug());
        }
        if self.github.0 != crate::github_login::generation() {
            let cfg = crate::modules::git::tabs::projects::net::load();
            self.github = (crate::github_login::generation(), (!cfg.token.is_empty()).then_some(cfg.login));
        }
        if let Some(rx) = &self.fetching {
            match rx.try_recv() {
                Ok(done) => {
                    self.fetching = None;
                    match done {
                        Ok((me, people)) => {
                            self.error.clear();
                            if let Some(me) = me {
                                let at = self.team.add(me);
                                self.team.me = self.team.members[at].name.clone();
                                self.sel = at;
                                self.error =
                                    team::set_identity(Some(&self.team.members[at])).err().map(|e| format!("{e:#}")).unwrap_or_default();
                                crate::modules::notify(
                                    crate::modules::Level::Success,
                                    format!("Connected to GitHub as {}", self.team.members[at].name),
                                );
                            }
                            for p in people {
                                self.team.add(p);
                            }
                            self.error = team::store(&self.team).err().map(|e| format!("{e:#}")).unwrap_or_default();
                        }
                        Err(e) => {
                            if !crate::github_login::ask_if_auth(&format!("{:#}", e)) {
                                self.error = format!("{e:#}");
                            }
                        }
                    }
                }
                Err(_) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(250)),
            }
        }
        let mut connect = false;
        let mut change = false;
        let mut from_github = false;
        let signed_as = self.github.1.clone();
        let mut bring = false;
        let busy = self.fetching.is_some();
        let slug = self.slug.1.clone();
        let earlier = project.is_some() && self.team.members.len() < 2 && !team::earlier_people().is_empty();
        {
            let (delete, rename) = theme::list_keys(ui.ctx());
            if delete && self.sel < self.team.members.len() {
                crate::modules::notify(crate::modules::Level::Info, "Removed from the team. Ctrl+Z brings them back");
                if self.team.members[self.sel].name == self.team.me {
                    self.team.me.clear();
                }
                self.team.members.remove(self.sel);
                self.sel = self.sel.saturating_sub(1);
                self.error = team::store(&self.team).err().map(|e| format!("{e:#}")).unwrap_or_default();
            }
            if rename {
                ui.ctx().memory_mut(|m| m.request_focus(egui::Id::unique(("team_field", "Name"))));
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
                ui.label(
                    egui::RichText::new(match &project {
                        Some(_) => "People on this project",
                        None => "Your contacts",
                    })
                    .color(theme::TEXT_SECONDARY),
                );
                theme::enabled_group(ui, !busy, "Asking GitHub…", |ui| {
                    match &signed_as {
                        None => {
                            if theme::quiet_button(
                                ui,
                                "Connect GitHub",
                                "Fills in your own name, e-mail and handle, and marks that person as you",
                            )
                            .clicked()
                            {
                                connect = true;
                            }
                        }
                        Some(login) => {
                            let shown = if login.is_empty() { "GitHub connected".to_string() } else { format!("GitHub: @{login}") };
                            let tip = if login.is_empty() {
                                "Signed in to GitHub. Click to fill in your own name, e-mail and handle, and mark that person as you"
                                    .to_string()
                            } else {
                                format!(
                                    "Signed in to GitHub as @{login}. Click to fill in your own name, e-mail and handle, and mark that person as you"
                                )
                            };
                            if theme::quiet_button(ui, &shown, &tip).clicked() {
                                connect = true;
                            }
                            if theme::quiet_button(ui, "Change account", "Sign in to GitHub as someone else").clicked() {
                                change = true;
                            }
                        }
                    }
                    if slug.is_some()
                        && theme::quiet_button(ui, "Add people from GitHub", "Everyone with access to this repository").clicked()
                    {
                        from_github = true;
                    }
                });
                if !known_me && theme::quiet_button(ui, "Use my git name", "Uses the name and e-mail your commits already have").clicked() {
                    add_me = true;
                }
                if earlier && theme::quiet_button(ui, "Bring my earlier list", "Copies the people you saved before").clicked() {
                    bring = true;
                }
                if busy {
                    ui.spinner();
                }
            },
            |ui| {
                if theme::primary_button(ui, "plus", "Add person", "Add a teammate").clicked() {
                    add = true;
                }
            },
        );
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("team_add"))).is_some() {
            add = true;
        }
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("team_github"))).is_some() {
            if slug.is_some() {
                from_github = true;
            } else {
                connect = true;
            }
        }
        if crate::github_login::ready("team_connect") {
            connect = true;
        }
        if crate::github_login::ready("team_people") {
            from_github = slug.is_some();
        }
        if change {
            crate::github_login::ask_then("Sign in with the GitHub account you want to use", "team_connect");
        }
        if connect || from_github {
            let token = crate::modules::git::tabs::projects::net::load().token;
            if token.is_empty() {
                crate::github_login::ask_then("Sign in to ask GitHub", if from_github { "team_people" } else { "team_connect" });
            } else {
                let (tx, rx) = std::sync::mpsc::channel();
                self.fetching = Some(rx);
                let (ctx, slug) = (ui.ctx().clone(), if from_github { slug.clone() } else { None });
                std::thread::spawn(move || {
                    use crate::modules::git::tabs::projects::remote;
                    let done = match slug {
                        Some(s) => remote::project_people(&token, &s).map(|p| (None, p)),
                        None => remote::my_profile(&token).map(|m| (Some(m), vec![])),
                    };
                    let _ = tx.send(done);
                    ctx.request_repaint();
                });
            }
        }
        if bring {
            for p in team::earlier_people() {
                self.team.add(p);
            }
        }
        if add_me {
            match git_identity() {
                Some(me) => {
                    self.sel = self.team.add(me);
                    self.team.me = self.team.members[self.sel].name.clone();
                    claim = Some(self.team.me.clone());
                }
                None => self.error = "Git has no name set on this computer. Add yourself with 'Add person', then press 'This is me'".into(),
            }
        }
        let mut add_footer = |ui: &mut egui::Ui| {
            if theme::icon_text_button(ui, "plus", "Add person", false, "Add a teammate").clicked() {
                add = true;
            }
        };
        let spec = PanelSpec { id: "team_people", tabs: PEOPLE_TAB, active: 0, menu: false, fold: false, control_rows: 0, footer: true };
        let parts = dock::Parts { footer: Some(&mut add_footer), ..Default::default() };

        crate::ui::dock::movable::movable(
            ui,
            "team_list",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_MEDIUM,
            &spec,
            parts,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (k, m) in self.team.members.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                                ui.painter().circle_filled(
                                    r.center(),
                                    10.0,
                                    egui::Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]),
                                );
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    m.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase(),
                                    egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                                    crate::theme::TEXT,
                                );
                                let label = if m.name.trim().is_empty() { "New person".to_string() } else { m.name.clone() };
                                if ui
                                    .add(
                                        crate::theme::kit::Button::selectable(
                                            k == self.sel,
                                            if m.role.is_empty() { label } else { format!("{label}  ·  {}", m.role) },
                                        )
                                        .truncate()
                                        .min_size(vec2(ui.available_width(), theme::size::ROW)),
                                    )
                                    .clicked()
                                {
                                    self.sel = k;
                                }
                            });
                        }
                    });
                })
            },
        );
        if add {
            self.team.members.push(Member { colour: team::COLOURS[self.team.members.len() % team::COLOURS.len()], ..Default::default() });
            self.sel = self.team.members.len() - 1;
        }
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));
        let sel = self.sel;
        let mut remove_footer = |ui: &mut egui::Ui| {
            if theme::btn_icon(ui, "delete", theme::DANGER, "Remove from the team")
                .on_hover_text("Cards they own keep their name")
                .clicked()
            {
                remove = Some(sel);
            }
        };
        let title = self.team.members.get(sel).map_or_else(|| "Team".to_string(), |m| m.name.clone());
        let tabs = person_tab(if title.trim().is_empty() { "New person" } else { &title });
        let has_person = sel < self.team.members.len();
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD)).show(ui, |ui| {
            let spec =
                PanelSpec { id: "team_person", tabs: &tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: has_person };
            let parts = dock::Parts { footer: if has_person { Some(&mut remove_footer) } else { None }, ..Default::default() };
            dock::show(ui, &spec, parts, |ui| {
                egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::INSET as i8)).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let Some(m) = self.team.members.get_mut(self.sel) else {
                            let r = ui.max_rect();
                            let shown = if self.slug.1.is_some() {
                                &["Add people from GitHub", "Add person"][..]
                            } else if self.github.1.is_some() {
                                &["Add me from GitHub", "Add person"][..]
                            } else {
                                &["Connect GitHub", "Add person"][..]
                            };
                            match theme::empty_state(
                                ui,
                                r,
                                "Nobody here yet",
                                "Add yourself and your teammates so cards, commits and files show whose work they are.",
                                shown,
                            ) {
                                Some(0) => {
                                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("team_github"), true));
                                }
                                Some(_) => {
                                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("team_add"), true));
                                }
                                None => {}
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
                                ui.label(egui::RichText::new(label).color(theme::TEXT_SECONDARY));
                                ui.add(
                                    crate::theme::kit::TextEdit::singleline(value)
                                        .id(egui::Id::unique(("team_field", label)))
                                        .hint_text(hint)
                                        .desired_width(320.0),
                                );
                                ui.end_row();
                            }
                            if m.name != was && self.team.me == was {
                                self.team.me = m.name.clone();
                            }
                            ui.label(egui::RichText::new("Colour").color(theme::TEXT_SECONDARY));
                            ui.horizontal(|ui| {
                                for c in team::COLOURS {
                                    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(22.0, 22.0), egui::Sense::click(), "Person");
                                    ui.painter().circle_filled(r.center(), 8.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                                    if m.colour == c {
                                        ui.painter().circle_stroke(r.center(), 10.0, egui::Stroke::new(2.0, theme::TEXT));
                                    }
                                    if resp.clicked() {
                                        m.colour = c;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label(egui::RichText::new("Notes").color(theme::TEXT_SECONDARY));
                            ui.add(crate::theme::kit::TextEdit::multiline(&mut m.notes).desired_rows(3).desired_width(320.0));
                            ui.end_row();
                        });
                        ui.add_space(10.0);
                        if !m.name.trim().is_empty() && self.team.me != m.name {
                            if theme::btn_icon(ui, "user", theme::TEXT_SECONDARY, "This is me")
                                .on_hover_text("Cards and commits with this name, e-mail or GitHub handle count as yours")
                                .clicked()
                            {
                                claim = Some(m.name.clone());
                            }
                        } else if !m.name.trim().is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(theme::size::ICON, theme::size::ICON), egui::Sense::hover());
                                theme::glyph(ui.painter(), "check", r.center(), theme::SUCCESS);
                                ui.label(egui::RichText::new("This is you").color(theme::SUCCESS));
                                if crate::theme::btn(ui, "Not me").clicked() {
                                    claim = Some(String::new());
                                }
                            });
                        }
                        if !m.name.trim().is_empty()
                            && let Some(folder) = crate::workspace::current_folder()
                        {
                            let id = egui::Id::unique(("team_work", &folder));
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
                            let you = self.team.me == m.name;
                            let first = m.name.split_whitespace().next().unwrap_or(&m.name).to_string();
                            let whose = if you { "Your".to_string() } else { format!("{first}'s") };
                            let person = Team { members: vec![m.clone()], me: m.name.clone() };
                            let cards: Vec<&crate::overview::Task> =
                                data.tasks.iter().filter(|t| crate::overview::mine(&person, &t.who, "")).collect();
                            ui.add_space(crate::theme::size::GAP_M);
                            theme::section(ui, &format!("{whose} open cards in this project: {}", cards.len()));
                            if cards.is_empty() {
                                ui.label(
                                    egui::RichText::new("None. Give them a card on Board to make the work theirs.")
                                        .color(theme::TEXT_MUTED),
                                );
                            }
                            for t in cards.iter().take(12) {
                                ui.horizontal(|ui| {
                                    ui.label(&t.title);
                                    ui.label(egui::RichText::new(&t.column).color(theme::TEXT_MUTED));
                                    state_chip(ui, t.state);
                                });
                            }
                            if let Some(git) = &data.git {
                                let own: Vec<&crate::overview::Commit> =
                                    git.commits.iter().filter(|c| crate::overview::mine(&person, &c.who, &c.email)).collect();
                                theme::section(ui, &format!("{whose} recent commits: {}", own.len()));
                                if own.is_empty() && m.email.trim().is_empty() {
                                    ui.label(
                                        egui::RichText::new("Add the e-mail their commits use, or Connect GitHub, to match their commits.")
                                            .color(theme::TEXT_MUTED),
                                    );
                                }
                                for c in own.iter().take(10) {
                                    ui.label(format!("• {}", c.summary));
                                }
                            }
                        }
                        if !self.error.is_empty() {
                            ui.colored_label(theme::DANGER, &self.error);
                        }
                    });
                });
            });
        });
        if let Some(name) = claim {
            self.team.me = name;
            self.error = team::set_identity(self.team.mine()).err().map(|e| format!("{e:#}")).unwrap_or_default();
        }
        if let Some(k) = remove {
            crate::modules::notify(crate::modules::Level::Info, "Removed from the team. Ctrl+Z brings them back");
            if self.team.members[k].name == self.team.me {
                self.team.me.clear();
            }
            self.team.members.remove(k);
        }
        if self.team != before {
            self.error = team::store(&self.team).err().map(|e| format!("{e:#}")).unwrap_or_default();
        }
    }
    fn help(&self) -> &'static str {
        "The people on this project, saved inside it so teammates get the same list. Board offers them as card owners in their colour, and the Git Tracker marks who made each commit"
    }
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
}
