use crate::{
    modules::{Tab, TabCtx, board::tabs::board::STATES},
    team::{self, Member, Team},
    theme,
    ui::dock::{self, PanelSpec, PanelTab},
};
use eframe::egui::{self, Align, Align2, Layout, vec2};
use std::cell::Cell;

const LEFT_TABS: [PanelTab<'static>; 2] = [
    PanelTab { glyph: "team", name: "People", colour: theme::GROUP_3 },
    PanelTab { glyph: "group", name: "Roles", colour: theme::GROUP_3 },
];
const GITHUB_TAB: [PanelTab<'static>; 1] = [PanelTab { glyph: "git", name: "GitHub", colour: theme::GROUP_4 }];
const CONTACTS_TAB: [PanelTab<'static>; 1] = [PanelTab { glyph: "user", name: "Your contacts", colour: theme::GROUP_3 }];

fn person_tab(name: &str) -> [PanelTab<'_>; 1] {
    [PanelTab { glyph: "user", name, colour: theme::GROUP_3 }]
}

fn state_tint(state: u8) -> egui::Color32 {
    match state {
        2 => theme::ACCENT,
        3 => theme::SUCCESS,
        _ => theme::TEXT_MUTED,
    }
}

fn state_pill(ui: &mut egui::Ui, state: u8) {
    let i = usize::from(state).min(STATES.len() - 1);
    egui::Frame::NONE.fill(theme::FIELD).corner_radius(4).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
            let (r, _) = ui.allocate_exact_size(vec2(theme::size::GAP_M, theme::size::GAP_M), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 3.0, state_tint(state));
            ui.label(egui::RichText::new(STATES[i]).size(theme::text::PANEL).color(theme::TEXT));
        });
    });
}

fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

fn rgb(c: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

fn avatar(p: &egui::Painter, at: egui::Pos2, r: f32, colour: egui::Color32, name: &str, size: f32) {
    p.circle_filled(at, r, colour);
    p.text(at, Align2::CENTER_CENTER, initials(name), egui::FontId::new(size, theme::semibold()), theme::BACKGROUND);
}

fn icon(ui: &mut egui::Ui, id: &str, tint: egui::Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(theme::size::ICON, theme::size::ICON), egui::Sense::hover());
    theme::glyph(ui.painter(), id, r.center(), tint);
}

fn soft(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(theme::text::SMALL).color(theme::TEXT_MUTED)
}

fn heading(ui: &mut egui::Ui, title: &str, link: Option<(&str, &str)>) -> bool {
    let mut clicked = false;
    ui.add_space(theme::size::GAP_L);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(theme::text::BODY).font(egui::FontId::new(theme::text::BODY, theme::semibold())));
        if let Some((text, tip)) = link {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = ui
                    .add(
                        egui::Label::new(egui::RichText::new(text).size(theme::text::PANEL).color(theme::ACCENT))
                            .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tip)
                    .clicked();
            });
        }
    });
    ui.add_space(theme::size::GAP_S);
    clicked
}

fn icon_field(ui: &mut egui::Ui, glyph: &str, id: egui::Id, value: &mut String, hint: &str, width: f32) {
    let r = ui.add(
        crate::theme::kit::TextEdit::singleline(value)
            .id(id)
            .hint_text(hint)
            .margin(egui::Margin { left: 30, right: 8, top: 6, bottom: 6 })
            .desired_width(width),
    );
    theme::glyph(ui.painter(), glyph, egui::pos2(r.rect.left() + 15.0, r.rect.center().y), theme::TEXT_MUTED);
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

type Work = (f64, std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<crate::overview::Data>>>>, std::sync::Arc<crate::overview::Data>);

pub struct TeamTab {
    team: Team,
    sel: usize,
    error: String,
    from: Option<std::path::PathBuf>,
    fetching: Option<Fetched>,
    slug: (Option<std::path::PathBuf>, Option<String>),
    query: String,
    github: Vec<Member>,
    contacts: Vec<Member>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(TeamTab {
        team: team::load(),
        sel: 0,
        error: String::new(),
        from: team::source(),
        fetching: None,
        slug: (None, None),
        query: String::new(),
        github: Vec::new(),
        contacts: team::earlier_people(),
    })
}

fn sample() -> Team {
    let person = |name: &str, role: &str, email: &str, github: &str, colour: usize, notes: &str| Member {
        name: name.into(),
        role: role.into(),
        email: email.into(),
        github: github.into(),
        colour: team::COLOURS[colour],
        notes: notes.into(),
    };
    Team {
        members: vec![
            person(
                "Mira Lindqvist",
                "Art",
                "mira@foxjam.example",
                "mira-l",
                0,
                "Does the fox and the forest backgrounds. Free Tuesdays and Thursdays.",
            ),
            person("Tobi Haru", "Code", "tobi@foxjam.example", "tobih", 1, ""),
            person("Juno Park", "Sound", "juno@foxjam.example", "junopk", 5, ""),
            person("Pip Okafor", "Writing", "pip@foxjam.example", "", 6, ""),
            person("Sol Brandt", "Levels", "sol@foxjam.example", "sol-b", 2, ""),
            person("Ada Reyes", "Testing", "ada@foxjam.example", "", 3, ""),
        ],
        me: "Mira Lindqvist".into(),
    }
}

fn in_team(team: &Team, p: &Member) -> bool {
    [&p.github, &p.email, &p.name].iter().any(|t| team.who(t).is_some())
}

fn count_of(tasks: &[crate::overview::Task], m: &Member) -> usize {
    let person = Team { members: vec![m.clone()], me: m.name.clone() };
    tasks.iter().filter(|t| crate::overview::mine(&person, &t.who, "")).count()
}

impl TeamTab {
    fn work(&self, ui: &egui::Ui, folder: &std::path::Path) -> std::sync::Arc<crate::overview::Data> {
        let id = egui::Id::unique(("team_work", folder));
        let now = ui.input(|i| i.time);
        let mut held: Work = ui.data(|d| d.get_temp(id)).unwrap_or((f64::NEG_INFINITY, Default::default(), Default::default()));
        if let Some(fresh) = held.1.lock().ok().and_then(|mut s| s.take()) {
            held.2 = fresh;
        }
        if now - held.0 > 20.0 {
            held.0 = now;
            let (slot, folder, ctx) = (held.1.clone(), folder.to_path_buf(), ui.ctx().clone());
            std::thread::spawn(move || {
                let made = std::sync::Arc::new(crate::overview::gather(&folder, ""));
                if let Ok(mut s) = slot.lock() {
                    *s = Some(made);
                }
                ctx.request_repaint();
            });
        }
        ui.data_mut(|d| d.insert_temp(id, held.clone()));
        held.2
    }

    fn remove(&mut self, k: usize) {
        crate::modules::notify(crate::modules::Level::Info, "Removed from the team. Ctrl+Z brings them back");
        if self.team.members[k].name == self.team.me {
            self.team.me.clear();
        }
        self.team.members.remove(k);
    }
}

fn person_row(ui: &mut egui::Ui, m: &Member, selected: bool, you: bool, cards: Option<usize>) -> egui::Response {
    let name = if m.name.trim().is_empty() { "New person" } else { m.name.as_str() };
    let (r, resp) = crate::theme::kit::hand_drawn_selected(ui, vec2(ui.available_width(), 40.0), egui::Sense::click(), name, selected);
    if selected {
        ui.painter().rect_filled(r, 0.0, theme::SELECTED);
        ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(2.0, r.height())), 0.0, rgb(m.colour));
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, theme::HOVER);
    }
    let p = ui.painter();
    let name = if m.name.trim().is_empty() { "New person" } else { m.name.as_str() };
    avatar(p, egui::pos2(r.left() + 20.0, r.center().y), 10.0, rgb(m.colour), name, theme::text::SMALL);
    let x = r.left() + 42.0;
    let shown = theme::elide(p, name, &egui::FontId::proportional(theme::text::BODY), (r.width() - 120.0).max(40.0), false);
    let used =
        p.text(egui::pos2(x, r.center().y - 7.0), Align2::LEFT_CENTER, shown, egui::FontId::proportional(theme::text::BODY), theme::TEXT);
    if you {
        p.text(
            egui::pos2(used.right() + 4.0, r.center().y - 7.0),
            Align2::LEFT_CENTER,
            "you",
            egui::FontId::proportional(theme::text::PANEL),
            theme::TEXT_MUTED,
        );
    }
    p.text(
        egui::pos2(x, r.center().y + 8.0),
        Align2::LEFT_CENTER,
        if m.role.trim().is_empty() { "No role yet" } else { m.role.trim() },
        egui::FontId::proportional(theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    if let Some(n) = cards {
        p.text(
            egui::pos2(r.right() - 10.0, r.center().y),
            Align2::RIGHT_CENTER,
            n.to_string(),
            egui::FontId::proportional(theme::text::PANEL),
            theme::TEXT_MUTED,
        );
        theme::glyph(p, "layers", egui::pos2(r.right() - 28.0, r.center().y), theme::TEXT_MUTED);
    }
    resp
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
    fn example(&mut self, _cx: &mut TabCtx) {
        self.team = sample();
        self.sel = 0;
        self.github = vec![
            Member { name: "Tobi Haru".into(), github: "tobih".into(), ..Default::default() },
            Member { name: "Juno Park".into(), github: "junopk".into(), ..Default::default() },
            Member { name: "Sol Brandt".into(), github: "sol-b".into(), ..Default::default() },
            Member { name: "Dev Anand".into(), github: "devanand".into(), ..Default::default() },
            Member { name: "Lena Moss".into(), github: "lenamoss".into(), ..Default::default() },
        ];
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
            self.github.clear();
            self.contacts = team::earlier_people();
        }
        let project = crate::workspace::current_folder();
        if self.slug.0 != project {
            self.slug = (project.clone(), project_slug());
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
                            } else {
                                self.github = people;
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
        let mut from_github = false;
        let busy = self.fetching.is_some();
        let slug = self.slug.1.clone();
        let work = project.as_deref().map(|f| self.work(ui, f));
        {
            let (delete, rename) = theme::list_keys(ui.ctx());
            if delete && self.sel < self.team.members.len() {
                let at = self.sel;
                self.remove(at);
                self.sel = self.sel.saturating_sub(1);
                self.error = team::store(&self.team).err().map(|e| format!("{e:#}")).unwrap_or_default();
            }
            if rename {
                ui.ctx().memory_mut(|m| m.request_focus(egui::Id::unique(("team_field", "Name"))));
            }
        }
        let before = self.team.clone();
        let add = Cell::new(false);
        let mut remove = None;
        let mut claim: Option<String> = None;
        let mut add_me = false;
        let mut use_git = false;
        let mut add_from_github: Vec<Member> = Vec::new();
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
                if !known_me && theme::quiet_button(ui, "Use my git name", "Uses the name and e-mail your commits already have").clicked() {
                    add_me = true;
                }
                if busy {
                    ui.spinner();
                }
            },
            |ui| {
                if theme::primary_button(ui, "plus", "Add person", "Add a teammate").clicked() {
                    add.set(true);
                }
            },
        );
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("team_add"))).is_some() {
            add.set(true);
        }
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("team_github"))).is_some() {
            if slug.is_some() {
                from_github = true;
            } else {
                connect = true;
            }
        }
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("team_connect_flag"))).is_some() {
            connect = true;
        }
        if crate::github_login::ready("team_connect") {
            connect = true;
        }
        if crate::github_login::ready("team_people") {
            from_github = slug.is_some();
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

        let ctx = ui.ctx().clone();
        let tab = dock::active(&ctx, "team_people", LEFT_TABS.len());
        let (mut query, mut pick_role) = (std::mem::take(&mut self.query), None::<usize>);
        let needle = query.trim().to_lowercase();
        let tasks: &[crate::overview::Task] = work.as_ref().map(|w| w.tasks.as_slice()).unwrap_or(&[]);
        {
            let mut add_footer = |ui: &mut egui::Ui| {
                if theme::icon_text_button(ui, "plus", "Add person", false, "Add a teammate").clicked() {
                    add.set(true);
                }
            };
            let mut controls = |ui: &mut egui::Ui| {
                ui.horizontal_centered(|ui| {
                    let w = ui.available_width() - theme::size::ROW;
                    let r = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut query)
                            .hint_text("Search people")
                            .margin(egui::Margin { left: 28, right: 8, top: 5, bottom: 5 })
                            .desired_width(w),
                    );
                    theme::glyph(ui.painter(), "search", egui::pos2(r.rect.left() + 14.0, r.rect.center().y), theme::TEXT_MUTED);
                    if theme::icon_btn_tinted(ui, true, "plus", theme::ACCENT, "Add a teammate").clicked() {
                        add.set(true);
                    }
                });
            };
            let spec = PanelSpec {
                id: "team_people",
                tabs: &LEFT_TABS,
                active: tab,
                menu: false,
                fold: false,
                control_rows: usize::from(tab == 0),
                footer: true,
            };
            let parts = dock::Parts {
                footer: Some(&mut add_footer),
                controls: if tab == 0 { Some(&mut controls) } else { None },
                ..Default::default()
            };
            let (team, sel) = (&self.team, &mut self.sel);
            dock::movable::movable(ui, "team_list", dock::Edge::Left, theme::size::DOCK_MEDIUM, &spec, parts, |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if tab == 0 {
                            for (k, m) in team.members.iter().enumerate() {
                                let hay = format!("{} {}", m.name, m.role).to_lowercase();
                                if !needle.is_empty() && !hay.contains(&needle) {
                                    continue;
                                }
                                let you = !m.name.is_empty() && m.name == team.me;
                                let cards = work.as_ref().map(|_| count_of(tasks, m));
                                if person_row(ui, m, k == *sel, you, cards).clicked() {
                                    *sel = k;
                                }
                            }
                            if team.members.is_empty() {
                                ui.add_space(theme::size::GAP_L);
                                ui.label(soft("Nobody yet. Add yourself and your teammates."));
                            }
                        } else {
                            let mut roles: Vec<(String, Vec<usize>)> = Vec::new();
                            for (k, m) in team.members.iter().enumerate() {
                                let role = if m.role.trim().is_empty() { "No role yet".to_string() } else { m.role.trim().to_string() };
                                match roles.iter_mut().find(|r| r.0.eq_ignore_ascii_case(&role)) {
                                    Some(r) => r.1.push(k),
                                    None => roles.push((role, vec![k])),
                                }
                            }
                            for (role, who) in &roles {
                                ui.add_space(theme::size::GAP_M);
                                ui.horizontal(|ui| {
                                    ui.add_space(theme::size::INSET);
                                    icon(ui, "pencil", theme::GROUP_3);
                                    ui.label(
                                        egui::RichText::new(format!("{role}  ·  {}", who.len()))
                                            .font(egui::FontId::new(theme::text::PANEL, theme::semibold())),
                                    );
                                });
                                for &k in who {
                                    if person_row(ui, &team.members[k], false, false, None).clicked() {
                                        pick_role = Some(k);
                                    }
                                }
                            }
                        }
                    });
                })
            });
        }
        self.query = query;
        if let Some(k) = pick_role {
            self.sel = k;
            dock::set_active(&ctx, "team_people", 0);
        }
        if add.get() {
            self.team.members.push(Member { colour: team::COLOURS[self.team.members.len() % team::COLOURS.len()], ..Default::default() });
            self.sel = self.team.members.len() - 1;
            self.query.clear();
            dock::set_active(&ctx, "team_people", 0);
        }
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));

        let (add_all, bring_footer, ask_gh, ask_connect) = (Cell::new(false), Cell::new(false), Cell::new(false), Cell::new(false));
        let me_handle = self.team.mine().map(|m| m.github.trim().trim_start_matches('@').to_string()).filter(|h| !h.is_empty());
        let missing = self.github.iter().filter(|p| !in_team(&self.team, p)).count();
        let show_contacts = project.is_some() && !self.contacts.is_empty();
        {
            let mut github_footer = |ui: &mut egui::Ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    let label = if self.github.is_empty() || missing > 0 { "Add people from GitHub" } else { "Everyone is on the team" };
                    if theme::icon_text_button(
                        ui,
                        "plus",
                        label,
                        false,
                        "Adds everyone with access to this repository who is not on the team yet",
                    )
                    .clicked()
                    {
                        if self.github.is_empty() {
                            ask_gh.set(true);
                        } else {
                            add_all.set(true);
                        }
                    }
                });
            };
            let gh_spec = PanelSpec {
                id: "team_github",
                tabs: &GITHUB_TAB,
                active: 0,
                menu: false,
                fold: false,
                control_rows: 0,
                footer: slug.is_some(),
            };
            let co_spec =
                PanelSpec { id: "team_contacts", tabs: &CONTACTS_TAB, active: 0, menu: false, fold: false, control_rows: 0, footer: false };
            let contacts_h = if show_contacts { 176.0 } else { 0.0 };
            let (github, contacts) = (&self.github, &self.contacts);
            let team = &self.team;
            let ids: &[&str] = &["team_github", "team_contacts"];
            dock::movable::host_many(ui, "team_right", ids, dock::Edge::Right, theme::size::DOCK_WIDE, |ui| {
                let (w, total) = (ui.available_width(), ui.available_height());
                ui.allocate_ui(vec2(w, total - contacts_h), |ui| {
                    let mut parts = dock::Parts::default();
                    if slug.is_some() {
                        parts.footer = Some(&mut github_footer);
                    }
                    dock::show(ui, &gh_spec, parts, |ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.add_space(theme::size::INSET);
                                icon(ui, "git", theme::SUCCESS);
                                ui.vertical(|ui| {
                                    ui.add_space(theme::size::GAP_M);
                                    match (&me_handle, slug.is_some()) {
                                        (Some(h), _) => {
                                            ui.label(egui::RichText::new(format!("Connected as {h}")).size(theme::text::PANEL));
                                            ui.label(soft("Everyone with access to this repository"));
                                        }
                                        (None, true) => {
                                            ui.label(egui::RichText::new("This project is on GitHub").size(theme::text::PANEL));
                                            ui.label(soft("Press refresh to list who has access"));
                                        }
                                        (None, false) => {
                                            ui.label(egui::RichText::new("Not connected").size(theme::text::PANEL));
                                            ui.label(soft("Open a project that is on GitHub to list its people"));
                                        }
                                    }
                                    ui.add_space(theme::size::GAP_M);
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(theme::size::INSET);
                                    if me_handle.is_none() && !busy {
                                        if theme::quiet_button(
                                            ui,
                                            "Connect GitHub",
                                            "Fills in your own name, e-mail and handle, and marks that person as you",
                                        )
                                        .clicked()
                                        {
                                            ask_connect.set(true);
                                        }
                                    } else if slug.is_some()
                                        && theme::icon_btn_tinted(ui, !busy, "sync", theme::TEXT_SECONDARY, "List who has access again")
                                            .clicked()
                                    {
                                        ask_gh.set(true);
                                    }
                                });
                            });
                            ui.separator();
                            for (n, p) in github.iter().enumerate() {
                                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), egui::Sense::hover());
                                let tint =
                                    [theme::GROUP_6, theme::GROUP_4, theme::GROUP_5, theme::GROUP_1, theme::GROUP_3, theme::GROUP_7][n % 6];
                                avatar(ui.painter(), egui::pos2(r.left() + 20.0, r.center().y), 10.0, tint, &p.name, theme::text::SMALL);
                                let name = if p.name.trim().is_empty() { p.github.trim_start_matches('@') } else { p.name.trim() };
                                ui.painter().text(
                                    egui::pos2(r.left() + 42.0, r.center().y - 7.0),
                                    Align2::LEFT_CENTER,
                                    name,
                                    egui::FontId::proportional(theme::text::PANEL),
                                    theme::TEXT,
                                );
                                ui.painter().text(
                                    egui::pos2(r.left() + 42.0, r.center().y + 7.0),
                                    Align2::LEFT_CENTER,
                                    format!("@{}", p.github.trim_start_matches('@')),
                                    egui::FontId::proportional(theme::text::SMALL),
                                    theme::TEXT_MUTED,
                                );
                                let slot = egui::Rect::from_center_size(egui::pos2(r.right() - 38.0, r.center().y), vec2(66.0, 24.0));
                                if in_team(team, p) {
                                    ui.painter().text(
                                        egui::pos2(r.right() - 10.0, r.center().y),
                                        Align2::RIGHT_CENTER,
                                        "In team",
                                        egui::FontId::proportional(theme::text::SMALL),
                                        theme::TEXT_MUTED,
                                    );
                                    theme::glyph(ui.painter(), "check", egui::pos2(r.right() - 62.0, r.center().y), theme::SUCCESS);
                                } else if ui
                                    .put(slot, |ui: &mut egui::Ui| theme::icon_text_button(ui, "plus", "Add", false, "Add to the team"))
                                    .clicked()
                                {
                                    add_from_github.push(p.clone());
                                }
                            }
                        });
                    });
                });
                if show_contacts {
                    dock::show(ui, &co_spec, dock::Parts::default(), |ui| {
                        ui.add_space(theme::size::GAP_S);
                        ui.horizontal(|ui| {
                            ui.add_space(theme::size::INSET);
                            ui.label(soft("Copies the people you saved before"));
                        });
                        ui.add_space(theme::size::GAP_M);
                        ui.horizontal(|ui| {
                            ui.add_space(theme::size::INSET);
                            if theme::icon_text_button_min(
                                ui,
                                "import",
                                "Bring my earlier list",
                                false,
                                "Copies the people you saved before",
                                ui.available_width() - theme::size::INSET,
                            )
                            .clicked()
                            {
                                bring_footer.set(true);
                            }
                        });
                        ui.add_space(theme::size::GAP_M);
                        ui.horizontal(|ui| {
                            ui.add_space(theme::size::INSET);
                            icon(ui, "user", theme::TEXT_MUTED);
                            let names: Vec<&str> = contacts.iter().map(|c| c.name.as_str()).filter(|n| !n.trim().is_empty()).collect();
                            let shown = names.iter().take(2).copied().collect::<Vec<_>>().join(", ");
                            let more = names.len().saturating_sub(2);
                            ui.label(
                                egui::RichText::new(if more > 0 { format!("{shown}, {more} more") } else { shown })
                                    .size(theme::text::PANEL)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        });
                    });
                }
            });
        }
        if bring_footer.get() {
            for p in team::earlier_people() {
                self.team.add(p);
            }
        }
        if add_all.get() {
            for p in std::mem::take(&mut add_from_github).into_iter().chain(self.github.clone()) {
                self.team.add(p);
            }
        }
        for p in add_from_github {
            self.sel = self.team.add(p);
        }
        if ask_gh.get() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("team_github"), true));
        }
        if ask_connect.get() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("team_connect_flag"), true));
        }

        let sel = self.sel;
        let mut remove_footer = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                if theme::icon_text_button(ui, "delete", "Remove from the team", false, "Cards they own keep their name").clicked() {
                    remove = Some(sel);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(soft("Cards they own keep their name"));
                });
            });
        };
        let title = self.team.members.get(sel).map_or_else(|| "Team".to_string(), |m| m.name.clone());
        let tabs = person_tab(if title.trim().is_empty() { "New person" } else { &title });
        let has_person = sel < self.team.members.len();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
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
                        let you = self.team.me == m.name && !m.name.trim().is_empty();
                        let person = Team { members: vec![m.clone()], me: m.name.clone() };
                        let cards: Vec<&crate::overview::Task> =
                            tasks.iter().filter(|t| crate::overview::mine(&person, &t.who, "")).collect();
                        let own: Vec<&crate::overview::Commit> = work
                            .as_ref()
                            .and_then(|w| w.git.as_ref())
                            .map(|g| g.commits.iter().filter(|c| crate::overview::mine(&person, &c.who, &c.email)).collect())
                            .unwrap_or_default();
                        let shown_name = if m.name.trim().is_empty() { "New person".to_string() } else { m.name.clone() };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::size::GAP_L;
                            let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), egui::Sense::hover());
                            avatar(ui.painter(), r.center(), 28.0, rgb(m.colour), &shown_name, theme::text::HEADING);
                            ui.vertical(|ui| {
                                ui.add_space(theme::size::GAP_S);
                                ui.label(egui::RichText::new(&shown_name).font(egui::FontId::new(theme::text::TITLE, theme::semibold())));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
                                    icon(ui, "pencil", rgb(m.colour));
                                    let mut line =
                                        vec![if m.role.trim().is_empty() { "No role yet".to_string() } else { m.role.trim().to_string() }];
                                    if work.is_some() {
                                        line.push(format!("{} card{}", cards.len(), if cards.len() == 1 { "" } else { "s" }));
                                        if work.as_ref().is_some_and(|w| w.git.is_some()) {
                                            line.push(format!("{} recent commit{}", own.len(), if own.len() == 1 { "" } else { "s" }));
                                        }
                                    }
                                    ui.label(egui::RichText::new(line.join(" · ")).size(theme::text::PANEL).color(theme::TEXT_SECONDARY));
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if !m.name.trim().is_empty() && !you {
                                    if theme::icon_text_button(
                                        ui,
                                        "user",
                                        "This is me",
                                        false,
                                        "Cards and commits with this name, e-mail or GitHub handle count as yours",
                                    )
                                    .clicked()
                                    {
                                        claim = Some(m.name.clone());
                                    }
                                } else if you {
                                    ui.horizontal(|ui| {
                                        if theme::btn(ui, "Not me").clicked() {
                                            claim = Some(String::new());
                                        }
                                        ui.label(egui::RichText::new("This is you").color(theme::SUCCESS));
                                        icon(ui, "check", theme::SUCCESS);
                                    });
                                }
                            });
                        });
                        ui.add_space(theme::size::GAP_L);
                        let field_w = (ui.available_width() - 110.0).clamp(160.0, 560.0);
                        egui::Grid::new("team_person").num_columns(2).spacing(vec2(12.0, 10.0)).min_col_width(92.0).show(ui, |ui| {
                            let was = m.name.clone();
                            for (label, glyph, value, hint, note) in [
                                ("Name", "user", &mut m.name, "As you want it on cards", ""),
                                ("Role", "pencil", &mut m.role, "Art, code, sound…", ""),
                                ("E-mail", "export", &mut m.email, "name@example.com", "The address on their commits"),
                                ("GitHub", "git", &mut m.github, "@handle", ""),
                            ] {
                                ui.label(egui::RichText::new(label).color(theme::TEXT_SECONDARY));
                                ui.vertical(|ui| {
                                    icon_field(ui, glyph, egui::Id::unique(("team_field", label)), value, hint, field_w);
                                    if !note.is_empty() {
                                        ui.label(soft(note));
                                    }
                                });
                                ui.end_row();
                            }
                            if m.name != was && self.team.me == was {
                                self.team.me = m.name.clone();
                            }
                            ui.label(egui::RichText::new("Colour").color(theme::TEXT_SECONDARY));
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for c in team::COLOURS {
                                        let (r, resp) =
                                            crate::theme::kit::hand_drawn(ui, vec2(24.0, 24.0), egui::Sense::click(), "Use this colour");
                                        ui.painter().circle_filled(r.center(), 10.0, rgb(c));
                                        if m.colour == c {
                                            ui.painter().circle_stroke(r.center(), 12.0, egui::Stroke::new(2.0, theme::TEXT));
                                        }
                                        if resp.clicked() {
                                            m.colour = c;
                                        }
                                    }
                                });
                                ui.label(soft("As you want it on cards"));
                            });
                            ui.end_row();
                            ui.label(egui::RichText::new("Notes").color(theme::TEXT_SECONDARY));
                            ui.add(crate::theme::kit::TextEdit::multiline(&mut m.notes).desired_rows(3).desired_width(field_w));
                            ui.end_row();
                        });
                        if work.is_some() && !m.name.trim().is_empty() {
                            if heading(ui, "Cards they own", Some(("Open in Board", "Go to the Board"))) {
                                crate::modules::request_tab("board");
                            }
                            if cards.is_empty() {
                                ui.label(soft("None. Give them a card on the Board to make the work theirs."));
                            }
                            for t in cards.iter().take(12) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = theme::size::GAP_M;
                                    icon(ui, "layers", theme::GROUP_3);
                                    ui.label(egui::RichText::new(&t.title).size(theme::text::PANEL));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if theme::icon_btn_tinted(ui, true, "open", theme::TEXT_MUTED, "Show it on the Board").clicked() {
                                            crate::modules::request_tab("board");
                                        }
                                        state_pill(ui, t.state);
                                    });
                                });
                                ui.add_space(theme::size::GAP_S);
                            }
                            if !cards.is_empty() {
                                heading(ui, "Workload", None);
                                let groups: [(&str, &[u8], u8); 3] = [("To do", &[0, 1], 1), ("In progress", &[2], 2), ("Done", &[3], 3)];
                                let most = groups
                                    .iter()
                                    .map(|g| cards.iter().filter(|t| g.1.contains(&t.state)).count())
                                    .max()
                                    .unwrap_or(1)
                                    .max(1);
                                for (label, states, tint) in groups {
                                    let n = cards.iter().filter(|t| states.contains(&t.state)).count();
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(vec2(106.0, 20.0), egui::Sense::hover());
                                        ui.painter().text(
                                            r.left_center(),
                                            Align2::LEFT_CENTER,
                                            label,
                                            egui::FontId::proportional(theme::text::PANEL),
                                            theme::TEXT_SECONDARY,
                                        );
                                        let (bar, _) = ui.allocate_exact_size(vec2(64.0, 20.0), egui::Sense::hover());
                                        let fill = egui::Rect::from_min_size(
                                            egui::pos2(bar.left(), bar.center().y - 2.0),
                                            vec2(if n == 0 { 0.0 } else { (64.0 * n as f32 / most as f32).max(6.0) }, 4.0),
                                        );
                                        ui.painter().rect_filled(fill, 2.0, if tint == 1 { theme::TEXT_MUTED } else { state_tint(tint) });
                                        ui.label(soft(&format!("{n} card{}", if n == 1 { "" } else { "s" })));
                                    });
                                }
                            }
                            if let Some(git) = work.as_ref().and_then(|w| w.git.as_ref()) {
                                let _ = git;
                                if heading(ui, "Recent commits", Some(("Open in Git Tracker", "Go to the Git Tracker"))) {
                                    crate::modules::request_tab("projects");
                                }
                                if own.is_empty() {
                                    ui.label(soft(if m.email.trim().is_empty() {
                                        "Add the e-mail their commits use, or connect GitHub, to match their commits."
                                    } else {
                                        "No recent commits match this name or e-mail."
                                    }));
                                }
                                for c in own.iter().take(10) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = theme::size::GAP_M;
                                        icon(ui, "git", theme::GROUP_4);
                                        ui.label(egui::RichText::new(&c.summary).size(theme::text::PANEL));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(soft(&crate::util::time::ago(c.at, now)));
                                        });
                                    });
                                    ui.add_space(theme::size::GAP_S);
                                }
                            }
                        }
                        if !m.github.trim().is_empty() {
                            ui.add_space(theme::size::GAP_L);
                            egui::Frame::NONE
                                .fill(theme::DOCK)
                                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                                .corner_radius(6)
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        icon(ui, "git", theme::SUCCESS);
                                        ui.label(
                                            egui::RichText::new(format!("Linked to GitHub as {}", m.github.trim().trim_start_matches('@')))
                                                .font(egui::FontId::new(theme::text::PANEL, theme::semibold())),
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if !own.is_empty() {
                                                ui.label(
                                                    egui::RichText::new("Commits matched").size(theme::text::PANEL).color(theme::SUCCESS),
                                                );
                                            } else if work.is_some() {
                                                ui.label(soft("No commits matched yet"));
                                            }
                                        });
                                    });
                                    if you {
                                        ui.add_space(theme::size::GAP_S);
                                        ui.horizontal(|ui| {
                                            if theme::icon_text_button(
                                                ui,
                                                "user",
                                                "Use my git name",
                                                false,
                                                "Uses the name and e-mail your commits already have",
                                            )
                                            .clicked()
                                            {
                                                use_git = true;
                                            }
                                            if theme::btn(ui, "Not me").clicked() {
                                                claim = Some(String::new());
                                            }
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.label(soft("Uses the name and e-mail your commits already have"));
                                            });
                                        });
                                    }
                                });
                        }
                        if !self.error.is_empty() {
                            ui.add_space(theme::size::GAP_M);
                            ui.colored_label(theme::DANGER, &self.error);
                        }
                    });
                });
            });
        });
        if use_git
            && let Some(g) = git_identity()
            && let Some(m) = self.team.members.get_mut(self.sel)
        {
            let was = m.name.clone();
            m.name = g.name;
            if !g.email.trim().is_empty() {
                m.email = g.email;
            }
            if self.team.me == was {
                self.team.me = m.name.clone();
            }
        }
        if let Some(name) = claim {
            self.team.me = name;
            self.error = team::set_identity(self.team.mine()).err().map(|e| format!("{e:#}")).unwrap_or_default();
        }
        if let Some(k) = remove {
            self.remove(k);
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
