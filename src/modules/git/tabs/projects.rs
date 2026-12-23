use crate::ui::window;
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};
mod cloud;
mod cloud_ui;
pub(crate) mod commit;
pub(crate) mod core;
pub mod history;
pub mod kiln_merge;
pub mod net;
pub(crate) mod release;
pub mod remote;
mod tools;
pub mod vcs;
use core::{Kind, Project, Row};

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Godot,
    Web,
    Software,
    Other,
    Cloud,
}
impl Filter {
    fn takes(self, kind: Kind) -> bool {
        match self {
            Filter::All | Filter::Cloud => true,
            Filter::Godot => kind == Kind::Godot,
            Filter::Web => kind == Kind::Web,
            Filter::Software => kind == Kind::Software,
            Filter::Other => matches!(kind, Kind::Other | Kind::Blender),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Changes,
    History,
    Branches,
    Issues,
    Release,
}
struct NewForm {
    name: String,
    template: usize,
}
struct CloneForm {
    url: String,
    name: String,
}
enum Msg {
    Line(String),
    Done(anyhow::Result<String>),
}
enum After {
    None,
    Refresh,
    Cloned(PathBuf),
}
struct Job {
    rx: mpsc::Receiver<Msg>,
    after: After,
}
enum Act {
    Open,
    Reread,
    Key,
    Pull,
    Fetch,
    Push,
    Publish(bool),
    Init,
    Checkout(String),
    NewBranch,
    Build(usize),
    Itch(usize),
    Zip(usize),
    SteamPrep,
    SteamUp,
    Copy(String),
    Url(String),
}

pub struct Projects {
    root: PathBuf,
    list: Vec<Project>,
    rx: Option<mpsc::Receiver<Vec<Project>>>,
    sel: Option<PathBuf>,
    search: String,
    filter: Filter,
    page: Page,
    rows: Vec<Row>,
    new: Option<NewForm>,
    presets: Vec<core::Preset>,
    shown: Option<(PathBuf, Page)>,
    cfg: net::Cfg,
    job: Option<Job>,
    log: Vec<String>,
    clone: Option<CloneForm>,
    repos: Option<anyhow::Result<Vec<net::Repo>>>,
    repos_rx: Option<mpsc::Receiver<anyhow::Result<Vec<net::Repo>>>>,
    account: Option<String>,
    key_edit: Option<String>,
    branches: Vec<(String, bool)>,
    branch_in: String,
    issues: Option<anyhow::Result<Vec<net::Issue>>>,
    issues_rx: Option<mpsc::Receiver<anyhow::Result<Vec<net::Issue>>>>,
    steam_user: String,
    private: bool,
    changelog: (String, Vec<String>),
    tools: tools::GitTools,
    commit: commit::Commit,
    cloud: Vec<net::Repo>,
    sel_cloud: Option<String>,
    everything: bool,
    local: Option<PathBuf>,
    invite: Option<String>,
    signed: u64,
    reading: Option<(Option<(PathBuf, Page)>, mpsc::Receiver<(Vec<Row>, Vec<(String, bool)>)>)>,
}

const PROJECTS_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "layers", name: "Projects", colour: theme::GROUP_2 }];
const OUTPUT_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "text", name: "Output", colour: theme::GROUP_5 }];

fn spec(id: &'static str, tabs: &'static [crate::ui::dock::PanelTab<'static>]) -> crate::ui::dock::PanelSpec<'static> {
    crate::ui::dock::PanelSpec { id, tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: false }
}

fn default_root() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|h| PathBuf::from(h).join("Projects"))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn with_root(root: PathBuf) -> Projects {
    Projects {
        root,
        list: vec![],
        rx: None,
        sel: None,
        search: String::new(),
        filter: Filter::All,
        page: Page::Changes,
        rows: vec![],
        new: None,
        presets: vec![],
        shown: None,
        cfg: net::load(),
        job: None,
        log: vec![],
        clone: None,
        repos: None,
        repos_rx: None,
        account: None,
        key_edit: None,
        branches: vec![],
        branch_in: String::new(),
        issues: None,
        issues_rx: None,
        steam_user: String::new(),
        private: true,
        changelog: (String::new(), vec![]),
        tools: Default::default(),
        commit: Default::default(),
        cloud: vec![],
        sel_cloud: None,
        everything: false,
        local: None,
        invite: None,
        signed: crate::github_login::generation(),
        reading: None,
    }
}

pub fn new() -> Box<dyn Tab> {
    let root = net::dir()
        .and_then(|s| std::fs::read_to_string(s.join("root.txt")).ok())
        .map(|t| PathBuf::from(t.trim()))
        .filter(|p| p.is_dir())
        .unwrap_or_else(default_root);
    let mut projects: Projects = with_root(root);
    projects.refresh();
    projects.load_repos();
    Box::new(projects)
}

fn projects_root() -> PathBuf {
    net::dir()
        .and_then(|s| std::fs::read_to_string(s.join("root.txt")).ok())
        .map(|t| PathBuf::from(t.trim()))
        .filter(|p| p.is_dir())
        .unwrap_or_else(default_root)
}

/// Kiln games (game.kgame) in the projects folder.
pub fn godot_projects() -> Vec<PathBuf> {
    core::godot_projects(&projects_root())
}

/// Kiln games and stock Godot games (project.godot, made a Kiln game by Import from Godot) in the projects folder.
pub fn any_godot_games() -> Vec<PathBuf> {
    let root = projects_root();
    let mut games = core::godot_projects(&root);
    games.extend(core::folders_with(&root, crate::project::godot::GODOT_FILE));
    games.sort();
    games.dedup();
    games
}

fn open_url(u: &str) {
    let _ = crate::open_target::open_target(u);
}

impl Projects {
    fn refresh(&mut self) {
        let (tx, rx) = mpsc::channel();
        let root = self.root.clone();
        let ctx = crate::ui::files::ctx();
        self.rx = Some(rx);
        self.shown = None;
        std::thread::spawn(move || {
            let mut list = core::scan(&root);
            for folder in crate::workspace::folders() {
                if !list.iter().any(|p| p.path == folder) && folder.is_dir() {
                    list.insert(0, core::in_workspace(&folder));
                }
            }
            let _ = tx.send(list);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }
    fn clear_search(&mut self, clear: bool) {
        if clear {
            self.search.clear();
            self.filter = Filter::All;
        }
    }
    fn current(&self) -> Option<&Project> {
        self.sel.as_ref().and_then(|s| self.list.iter().find(|p| &p.path == s))
    }
    fn key(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }
    fn pcfg(&self, p: &Path) -> net::ProjCfg {
        self.cfg.projects.get(&Self::key(p)).cloned().unwrap_or_default()
    }
    fn load_detail(&mut self) {
        let Some(p) = self.current().cloned() else { return };
        if self.shown.as_ref() == Some(&(p.path.clone(), self.page)) {
            return;
        }
        self.shown = Some((p.path.clone(), self.page));
        match self.page {
            Page::Changes => self.commit.open(&p.path),
            Page::History | Page::Branches => {
                let (tx, rx) = mpsc::channel();
                let (folder, history, ctx) = (p.path.clone(), self.page == Page::History, crate::ui::files::ctx());
                if history {
                    self.rows.clear();
                } else {
                    self.branches.clear();
                }
                self.reading = Some((self.shown.clone(), rx));
                std::thread::spawn(move || {
                    let _ = tx.send(if history { (core::graph(&folder, 300), vec![]) } else { (vec![], vcs::branches(&folder)) });
                    if let Some(c) = ctx {
                        c.request_repaint();
                    }
                });
            }
            Page::Release => {
                self.presets = core::godot_presets(&p.path);
                self.changelog = net::changelog(&p.path);
            }
            Page::Issues => {
                self.issues = None;
                self.issues_rx = None;
                if let (Some(slug), false) = (net::github_slug(&p.remote), self.cfg.token.is_empty()) {
                    let (tx, rx) = mpsc::channel();
                    let t = self.cfg.token.clone();
                    let ctx = crate::ui::files::ctx();
                    self.issues_rx = Some(rx);
                    std::thread::spawn(move || {
                        let _ = tx.send(net::issues(&t, &slug));
                        if let Some(c) = ctx {
                            c.request_repaint();
                        }
                    });
                }
            }
        }
    }
    fn poll_reading(&mut self) {
        let Some((wanted, rx)) = &self.reading else { return };
        let Ok((rows, branches)) = rx.try_recv() else { return };
        if *wanted == self.shown {
            if !rows.is_empty() {
                self.rows = rows;
            }
            if !branches.is_empty() {
                self.branches = branches;
            }
        }
        self.reading = None;
    }
    fn open_in_editor(&self, p: &Project) {
        let editor = self.pcfg(&p.path).editor;
        let r = match p.kind {
            _ if !editor.trim().is_empty() => remote::open_with(&editor, &p.path).map_err(std::io::Error::other),
            // Stock Godot cannot open a Kiln game: it only reads project.godot.
            Kind::Godot if crate::project::godot::is_game(&p.path) => {
                crate::modules::request_open_file(&crate::project::godot::settings_file(&p.path));
                Ok(())
            }
            Kind::Godot => crate::quiet_command::quiet_command("godot").args(["--editor", "--path"]).arg(&p.path).spawn().map(|_| ()),
            _ => {
                open_url(&p.path.to_string_lossy());
                Ok(())
            }
        };
        if let Err(e) = r {
            notify(Level::Error, format!("Could not open {}: {e}", p.name()));
        }
    }
    fn spawn<E: std::fmt::Display>(
        &mut self,
        title: &str,
        after: After,
        f: impl FnOnce(&(dyn Fn(String) + Sync)) -> Result<String, E> + Send + 'static,
    ) {
        if self.job.is_some() {
            notify(Level::Warn, "Another git task is still running. Wait for it to finish");
            return;
        }
        self.log.clear();
        self.log.push(title.to_string());
        let (tx, rx) = mpsc::channel();
        let ctx = crate::ui::files::ctx();
        self.job = Some(Job { rx, after });
        std::thread::spawn(move || {
            let (t2, c2) = (tx.clone(), ctx.clone());
            let log = move |l: String| {
                let _ = t2.send(Msg::Line(l));
                if let Some(c) = &c2 {
                    c.request_repaint();
                }
            };
            // {:#} also shows what an anyhow error was doing when it failed.
            let r = f(&log).map_err(|e| anyhow::anyhow!("{e:#}"));
            let _ = tx.send(Msg::Done(r));
            if let Some(c) = &ctx {
                c.request_repaint();
            }
        });
    }
    fn poll(&mut self, ui: &egui::Ui) {
        let mut done = None;
        if let Some(j) = &self.job {
            while let Ok(m) = j.rx.try_recv() {
                match m {
                    Msg::Line(l) => self.log.push(l),
                    Msg::Done(r) => done = Some(r),
                }
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        if let Some(r) = done {
            let Some(j) = self.job.take() else { return };
            match r {
                Ok(m) => {
                    notify(Level::Success, &m);
                    self.log.push(m);
                    self.after_ok(j.after);
                }
                Err(e) => {
                    if !crate::github_login::ask_if_auth(&format!("{:#}", e)) {
                        notify(Level::Error, &format!("{:#}", e));
                    }
                    self.log.push(format!("Failed: {e}"));
                }
            }
        }
        if let Some(rx) = &self.repos_rx {
            if let Ok(r) = rx.try_recv() {
                self.repos_rx = None;
                if !self.cfg.token.is_empty() {
                    self.repos = Some(r);
                    self.update_cloud();
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        if let Some(rx) = &self.issues_rx {
            if let Ok(r) = rx.try_recv() {
                self.issues = Some(r);
                self.issues_rx = None;
            }
        }
    }
    fn after_ok(&mut self, a: After) {
        match a {
            After::None => {}
            After::Refresh => {
                self.refresh_selected();
            }
            After::Cloned(d) => {
                self.sel = Some(d);
                self.sel_cloud = None;
                self.clone = None;
                self.refresh();
            }
        }
    }
    fn invite_window(&mut self, ctx: &egui::Context, slug: Option<String>) {
        let Some(mut name) = self.invite.take() else { return };
        let Some(slug) = slug else { return };
        let (mut go, mut close) = (false, false);
        let window = window::Modal::new(egui::Id::unique("projects_invite")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Add a collaborator");
            ui.label(egui::RichText::new(format!("They will be able to push to {slug}.")).color(theme::TEXT_SECONDARY));
            let field =
                ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text("Their GitHub username").desired_width(f32::INFINITY));
            crate::theme::autofocus(&field);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ready = !name.trim().is_empty() && self.job.is_none();
                if crate::theme::primary_button_if(ui, ready, "", "Send invitation")
                    .on_disabled_hover_text("Type a username, or wait for the running task")
                    .clicked()
                    || (ready && crate::theme::enter_ctx(ui.ctx()))
                {
                    go = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    close = true;
                }
            });
        });
        if go {
            let (token, who) = (self.cfg.token.clone(), name.trim().to_string());
            self.spawn("Sending the invitation…", After::None, move |_| {
                let done = remote::add_collaborator(&token, &slug, &who)?;
                let mut team = crate::team::load();
                let login = who.trim_start_matches('@').to_string();
                team.add(crate::team::Member { name: login.clone(), github: format!("@{login}"), ..Default::default() });
                crate::team::store(&team)?;
                Ok::<_, anyhow::Error>(done)
            });
        } else if !(close || window.should_close()) {
            self.invite = Some(name);
        }
    }
    fn refresh_selected(&mut self) {
        if let Some(s) = self.sel.clone() {
            if let Some(pp) = self.list.iter_mut().find(|x| x.path == s) {
                pp.is_git = pp.path.join(".git").exists();
                core::fill_git(pp);
            }
        }
        self.shown = None;
    }
    fn load_repos(&mut self) {
        if self.cfg.token.is_empty() || self.repos_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let t = self.cfg.token.clone();
        let ctx = crate::ui::files::ctx();
        self.repos_rx = Some(rx);
        if !matches!(self.repos, Some(Ok(_))) {
            self.repos = None;
        }
        std::thread::spawn(move || {
            let _ = tx.send(net::repos(&t));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }
}

fn kind_col(k: Kind) -> Color32 {
    match k {
        Kind::Godot => crate::theme::GROUP_6,
        Kind::Web => crate::theme::SUCCESS,
        Kind::Software => crate::theme::WARNING,
        Kind::Blender => crate::theme::GROUP_2,
        Kind::Other => theme::TEXT_MUTED,
    }
}
fn lane_col(i: usize) -> Color32 {
    [theme::ACCENT, crate::theme::GROUP_6, crate::theme::SUCCESS, crate::theme::GROUP_7, crate::theme::WARNING, crate::theme::INFO][i % 6]
}

impl Tab for Projects {
    fn id(&self) -> &'static str {
        "projects"
    }
    fn help(&self) -> &'static str {
        "The history of the project you are working in: changes, commits, pull and push, branches, issues and releases. 'See every project on this computer' lists the rest"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(rx) = &self.rx {
            if let Ok(l) = rx.try_recv() {
                self.list = l;
                self.rx = None;
                self.update_cloud();
                if self.sel.is_none() {
                    self.sel = self.list.first().map(|p| p.path.clone());
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        self.poll(ui);
        self.poll_reading();
        crate::forge_ui::git_missing(ui);
        if self.signed != crate::github_login::generation() {
            self.signed = crate::github_login::generation();
            let fresh = net::load();
            self.cfg.token = fresh.token;
            self.cfg.login = fresh.login;
            self.repos = None;
            self.repos_rx = None;
            self.issues = None;
            self.shown = None;
            self.load_repos();
        }
        let here = crate::workspace::current_folder().filter(|f| f.is_dir());
        if self.local != here {
            self.local = here.clone();
            self.everything = false;
            self.shown = None;
            self.sel_cloud = None;
            if let Some(f) = &here {
                self.sel = Some(f.clone());
            }
        }
        let only = here.filter(|_| !self.everything);
        if let Some(folder) = &only {
            if !self.list.iter().any(|p| &p.path == folder) {
                self.list.insert(0, core::in_workspace(folder));
            }
            if self.sel.as_ref() != Some(folder) {
                self.sel = Some(folder.clone());
                self.shown = None;
            }
            self.sel_cloud = None;
        }
        let mut show_all: Option<bool> = None;
        let (mut want_new, mut want_refresh, mut want_clone, mut want_account) = (false, false, false, false);
        let mut want_tools: Option<tools::TTab> = None;
        let mut want_shell = false;
        let cur_git = self.current().is_some_and(|p| p.is_git);
        let scoped = only.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
        let in_project = self.local.is_some();
        theme::top_bar(
            ui,
            "projects",
            |ui| {
                if let Some(name) = &scoped {
                    ui.label(
                        egui::RichText::new(name).font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT),
                    );
                    if theme::quiet_button(ui, "See every project on this computer", "Leave this project's history and list all of them")
                        .clicked()
                    {
                        show_all = Some(true);
                    }
                    return;
                }
                if in_project && theme::quiet_button(ui, "◀ This project only", "Back to the project you are working in").clicked() {
                    show_all = Some(false);
                }
                theme::segmented(
                    ui,
                    &mut self.filter,
                    &[
                        (Filter::All, "All", "Every project"),
                        (Filter::Godot, "Godot", "Godot games"),
                        (Filter::Web, "Web", "Websites"),
                        (Filter::Software, "Software", "Programs"),
                        (Filter::Other, "Other", "Everything else"),
                        (Filter::Cloud, "Not cloned", "Repositories on GitHub that are not on this computer"),
                    ],
                );
                ui.add(crate::theme::kit::TextEdit::search(&mut self.search, "Search").desired_width(160.0));
            },
            |ui| {
                if theme::quiet_button(ui, "+ New project", "Start a project from a template").clicked() {
                    want_new = true;
                }
                crate::ui::menu::more(ui, "More", |ui| {
                    if crate::ui::menu::item(ui, "git", "Clone from GitHub…").clicked() {
                        want_clone = true;
                        ui.close();
                    }
                    let account =
                        if self.cfg.login.is_empty() { "Sign in to GitHub…".to_string() } else { format!("GitHub: {}", self.cfg.login) };
                    if crate::ui::menu::item(ui, "git", &account).clicked() {
                        want_account = true;
                        ui.close();
                    }
                    ui.separator();
                    crate::theme::enabled_group(ui, cur_git, "Pick a git project first", |ui| {
                        for (tab, name, tip) in tools::PAGES {
                            if crate::ui::menu::item(ui, "", &format!("{name}…")).on_hover_text(tip).clicked() {
                                want_tools = Some(tab);
                                ui.close();
                            }
                        }
                        if crate::ui::menu::item(ui, "open", "Open in terminal")
                            .on_hover_text("A shell in the project folder, for any other git command")
                            .clicked()
                        {
                            want_shell = true;
                            ui.close();
                        }
                    });
                    ui.separator();
                    if crate::ui::menu::item(ui, "loop", "Refresh").clicked() {
                        want_refresh = true;
                        ui.close();
                    }
                });
            },
        );
        if want_new {
            self.new = Some(NewForm { name: String::new(), template: 0 });
        }
        if want_clone {
            self.clone = Some(CloneForm { url: String::new(), name: String::new() });
            self.load_repos();
        }
        if want_account {
            if self.cfg.token.is_empty() {
                crate::github_login::ask("");
            } else {
                self.account = Some(String::new());
            }
        }
        if let Some(t) = want_tools {
            self.tools.open_at(t);
        }
        if want_shell
            && let Some(p) = self.current()
            && let Err(e) = remote::open_shell(&p.path)
        {
            notify(Level::Error, format!("Could not open a terminal: {e}"));
        }
        if want_refresh {
            self.refresh();
            self.load_repos();
        }
        let q = self.search.to_lowercase();
        let f = self.filter;
        let shown: Vec<usize> = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, p)| f != Filter::Cloud && f.takes(p.kind) && (q.is_empty() || p.name().to_lowercase().contains(&q)))
            .map(|(i, _)| i)
            .collect();
        let mut pick: Option<PathBuf> = None;
        let mut pick_cloud: Option<String> = None;
        let list_has_cloud: bool = matches!(f, Filter::All | Filter::Cloud) || !self.cloud_matches().is_empty();
        let no_match =
            (!self.list.is_empty() && shown.is_empty() && self.cloud_matches().is_empty() && (!q.is_empty() || f != Filter::All)).then(
                || if q.is_empty() { "No project in this filter".to_string() } else { format!("No project matches “{}”", self.search) },
            );
        // With nothing selected the middle of the screen says it, so the list stays quiet.
        let note = no_match.as_ref().filter(|_| self.current().is_some());
        let clear_label = if q.is_empty() { "Show all projects" } else { "Clear search" };
        let mut clear = false;
        if let Some(all) = show_all {
            self.everything = all;
            self.shown = None;
        }
        if only.is_none() {
            crate::ui::dock::movable::movable(
                ui,
                "projects_list",
                crate::ui::dock::Edge::Left,
                crate::theme::size::DOCK_WIDE,
                &spec("projects_list", PROJECTS_TAB),
                Default::default(),
                |ui| {
                    ui.label(
                        egui::RichText::new(if f == Filter::Cloud {
                            format!("{} not cloned", self.cloud_matches().len())
                        } else {
                            format!("{} projects", shown.len())
                        })
                        .color(theme::TEXT_MUTED),
                    );
                    if self.rx.is_some() {
                        ui.label(egui::RichText::new("Scanning…").color(theme::TEXT_MUTED));
                    }
                    if let Some(note) = note {
                        ui.label(egui::RichText::new(note).color(theme::TEXT_SECONDARY));
                        clear = theme::btn(ui, clear_label).clicked();
                    }
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for &i in &shown {
                            let p = &self.list[i];
                            let on = self.sel.as_ref() == Some(&p.path);
                            let (rect, resp) =
                                crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 46.0), egui::Sense::click(), "Project");
                            let pa = ui.painter();
                            if on || resp.hovered() {
                                pa.rect_filled(rect, 4.0, if on { theme::CONTROL } else { theme::DOCK });
                            }
                            pa.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 6.0), vec2(3.0, 34.0)), 1.5, kind_col(p.kind));
                            pa.text(
                                rect.min + vec2(12.0, 14.0),
                                egui::Align2::LEFT_CENTER,
                                p.name(),
                                egui::FontId::proportional(crate::theme::text::BODY),
                                theme::TEXT,
                            );
                            let st = if !p.is_git {
                                theme::TEXT_MUTED
                            } else if p.dirty > 0 {
                                crate::theme::WARNING
                            } else if p.ahead > 0 {
                                theme::ACCENT
                            } else {
                                theme::TEXT_SECONDARY
                            };
                            pa.text(
                                rect.min + vec2(12.0, 32.0),
                                egui::Align2::LEFT_CENTER,
                                format!("{} · {}", p.label(), p.status()),
                                egui::FontId::proportional(crate::theme::text::BODY),
                                st,
                            );
                            if resp.clicked() {
                                pick = Some(p.path.clone());
                            }
                        }
                        if list_has_cloud {
                            pick_cloud = self.cloud_section(ui, f == Filter::All);
                        }
                    });
                },
            );
        }
        if let Some(p) = pick {
            self.sel = Some(p);
            self.sel_cloud = None;
            self.shown = None;
        }
        if let Some(full_name) = pick_cloud {
            self.sel_cloud = Some(full_name);
        }
        if !self.log.is_empty() {
            let mut close = false;

            crate::ui::dock::movable::movable(
                ui,
                "projects_log",
                crate::ui::dock::Edge::Bottom,
                crate::theme::size::DOCK_BOTTOM,
                &spec("projects_log", OUTPUT_TAB),
                Default::default(),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if self.job.is_some() { "Working…" } else { "Finished" }).color(theme::TEXT_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.job.is_none() && theme::quiet_button(ui, "Close", "Hide this panel").clicked() {
                                close = true;
                            }
                        });
                    });
                    egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                        for l in self.log.iter().rev().take(400).rev() {
                            ui.label(egui::RichText::new(l).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                        }
                    });
                },
            );
            if close {
                self.log.clear();
            }
        }
        if let Some(full_name) = self.sel_cloud.clone() {
            match self.cloud.iter().find(|repo| repo.full == full_name).cloned() {
                Some(repo) => {
                    self.cloud_detail(ui, &repo);
                    self.windows(ui);
                    return;
                }
                None => self.sel_cloud = None,
            }
        }
        self.load_detail();
        let Some(p) = self.current().cloned() else {
            let r = ui.max_rect();
            if self.rx.is_some() {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("Scanning…").color(theme::TEXT_MUTED));
                });
            } else if let Some(note) = &no_match {
                clear |= theme::empty_state(ui, r, note, "", &[clear_label]).is_some();
            } else if let Some(k) =
                theme::empty_state(ui, r, "No projects found", "Clone one or make a new project.", &["New project", "Clone from GitHub…"])
            {
                if k == 0 {
                    self.new = Some(NewForm { name: String::new(), template: 0 });
                } else {
                    self.clone = Some(CloneForm { url: String::new(), name: String::new() });
                    self.load_repos();
                }
            }
            self.clear_search(clear);
            self.windows(ui);
            return;
        };
        self.clear_search(clear);
        let key = Self::key(&p.path);
        let mut pc = self.pcfg(&p.path);
        let before = serde_json::to_string(&pc).unwrap_or_default();
        let mut page = self.page;
        let mut acts: Vec<Act> = vec![];
        let busy = self.job.is_some();
        egui::Frame::NONE.inner_margin(14.0).show(ui, |ui| {
            {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Label::new(egui::RichText::new(p.name()).heading()).truncate());
                    ui.label(egui::RichText::new(p.label()).color(kind_col(p.kind)));
                });
                ui.horizontal_wrapped(|ui| {
                    if p.is_git {
                        crate::theme::enabled_group(ui, !busy, "Another task is still running", |ui| {
                            if p.remote.is_empty() {
                                if theme::primary_button(ui, "", "Publish to GitHub", "Create a GitHub repository and push").clicked() {
                                    acts.push(Act::Publish(self.private));
                                }
                                crate::forge_ui::toggle(ui, &mut self.private, "Private", "Only people you add can see it");
                            } else if p.behind > 0 {
                                let label = format!("Pull {} commit{}", p.behind, if p.behind == 1 { "" } else { "s" });
                                if theme::primary_button(ui, "", &label, "Get your teammates' work").clicked() {
                                    acts.push(Act::Pull);
                                }
                            } else if p.ahead > 0 {
                                let label = format!("Push {} commit{}", p.ahead, if p.ahead == 1 { "" } else { "s" });
                                if theme::primary_button(ui, "", &label, "Share your commits").clicked() {
                                    acts.push(Act::Push);
                                }
                            } else if theme::quiet_button(ui, "Check for new work", "Fetch from the server without changing your files")
                                .clicked()
                            {
                                acts.push(Act::Fetch);
                            }
                            if !p.remote.is_empty() && (p.behind > 0 || p.ahead > 0) {
                                if p.behind > 0 && p.ahead > 0 && theme::quiet_button(ui, "Push", "Send your commits").clicked() {
                                    acts.push(Act::Push);
                                }
                            } else if !p.remote.is_empty() && theme::quiet_button(ui, "Pull", "Get new commits from the server").clicked() {
                                acts.push(Act::Pull);
                            }
                        });
                    }
                    if let Some(url) = net::web_url(&p.remote)
                        && theme::quiet_button(ui, "Open in browser", "Open the repository's web page").clicked()
                    {
                        acts.push(Act::Url(url));
                    }
                    let (open_label, open_tip) = if !self.pcfg(&p.path).editor.trim().is_empty() {
                        ("Open in editor", "Open the project in the editor chosen in More > Project setup")
                    } else if p.kind == Kind::Godot {
                        ("Open in Godot", "Open the project in the Godot editor")
                    } else {
                        ("Open folder", "Show the project folder in your file manager")
                    };
                    if theme::quiet_button(ui, open_label, open_tip).clicked() {
                        acts.push(Act::Open);
                    }
                    if net::github_slug(&p.remote).is_some()
                        && theme::quiet_button(ui, "Add collaborator", "Invite someone on GitHub to this repository").clicked()
                    {
                        self.invite = Some(String::new());
                    }
                });
                ui.add(
                    egui::Label::new(egui::RichText::new(p.path.to_string_lossy()).color(theme::TEXT_MUTED).size(crate::theme::text::BODY))
                        .truncate(),
                );
                if p.is_git {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}  ·  {}{}",
                            if p.branch.is_empty() { "—" } else { &p.branch },
                            p.status(),
                            if p.remote.is_empty() { String::new() } else { format!("  ·  {}", p.remote) }
                        ))
                        .color(theme::TEXT_SECONDARY),
                    );
                }
                ui.add_space(6.0);
            }
            egui::ScrollArea::vertical().id_salt("proj_detail").auto_shrink([false, false]).show(ui, |ui| {
                let mut tabs = vec![
                    (Page::Changes, "Changes", "Edited files and commit"),
                    (Page::History, "History", "The commit graph"),
                    (Page::Branches, "Branches", "Switch or start a branch"),
                ];
                if net::github_slug(&p.remote).is_some() {
                    tabs.push((Page::Issues, "Issues & PRs", "Open issues and pull requests on GitHub"));
                }
                if p.kind == Kind::Godot {
                    tabs.push((Page::Release, "Release", "Build, itch.io, stores, changelog"));
                }
                theme::segmented(ui, &mut page, &tabs);
                ui.add_space(8.0);
                match self.page {
                    Page::Changes => {
                        if !p.is_git {
                            ui.label("Not a git repository yet.");
                            if crate::theme::btn(ui, "Start tracking with git").clicked() {
                                acts.push(Act::Init);
                            }
                            return;
                        }
                        self.commit.branch = p.branch.clone();
                        if self.commit.ui(ui) {
                            acts.push(Act::Reread);
                        }
                    }
                    Page::History => {
                        if self.rows.is_empty() {
                            crate::forge_ui::empty(ui, "plus", "No commits yet", "Tick files on the Changes page and commit them.");
                            return;
                        }
                        let lw = 14.0;
                        let rh = 24.0;
                        let gw = self
                            .rows
                            .iter()
                            .map(|r| r.below.iter().chain(&r.above).chain(&r.parents).copied().max().unwrap_or(0).max(r.col))
                            .max()
                            .unwrap_or(0) as f32
                            * lw
                            + 26.0;
                        let mut undo = None;
                        let team = crate::team::load();
                        for r in &self.rows {
                            let (rect, hit) =
                                crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), rh), egui::Sense::click(), "Commit");
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            if hit.hovered() {
                                ui.painter().rect_filled(rect, 4.0, theme::DOCK);
                            }
                            crate::ui::menu::right_click(&hit, |ui| {
                                if crate::ui::menu::item(ui, "undo", "Revert this commit…")
                                    .on_hover_text("A new commit that undoes it (git revert)")
                                    .clicked()
                                {
                                    undo = Some(commit::Danger::Revert { hash: r.hash.clone(), subject: r.subject.clone() });
                                    ui.close();
                                }
                                if crate::ui::menu::item(ui, "undo", "Reset hard to here…")
                                    .on_hover_text("Move the branch back to this commit (git reset --hard)")
                                    .clicked()
                                {
                                    undo = Some(commit::Danger::ResetTo { hash: r.hash.clone(), subject: r.subject.clone() });
                                    ui.close();
                                }
                                if crate::ui::menu::item(ui, "duplicate", "Copy hash").clicked() {
                                    ui.ctx().copy_text(r.hash.clone());
                                    ui.close();
                                }
                            });
                            let pa = ui.painter();
                            let x = |c: usize| rect.left() + 10.0 + c as f32 * lw;
                            let (top, mid, bot) = (rect.top(), rect.center().y, rect.bottom());
                            for &c in &r.above {
                                if c != r.col && !r.merges.contains(&c) && r.below.contains(&c) {
                                    pa.line_segment([pos2(x(c), top), pos2(x(c), bot)], Stroke::new(1.5, lane_col(c)));
                                }
                            }
                            if r.above.contains(&r.col) {
                                pa.line_segment([pos2(x(r.col), top), pos2(x(r.col), mid)], Stroke::new(1.5, lane_col(r.col)));
                            }
                            for &m in &r.merges {
                                pa.line_segment([pos2(x(m), top), pos2(x(r.col), mid)], Stroke::new(1.5, lane_col(m)));
                            }
                            for &c in &r.parents {
                                pa.line_segment([pos2(x(r.col), mid), pos2(x(c), bot)], Stroke::new(1.5, lane_col(c)));
                            }
                            pa.circle_filled(pos2(x(r.col), mid), 4.0, lane_col(r.col));
                            let mut tx = rect.left() + gw;
                            for n in &r.refs {
                                let g = pa.layout_no_wrap(n.clone(), egui::FontId::proportional(crate::theme::text::SMALL), theme::TEXT);
                                let br = Rect::from_min_size(pos2(tx, mid - 9.0), g.size() + vec2(10.0, 4.0));
                                pa.rect_filled(br, 3.0, theme::CONTROL);
                                pa.galley(br.min + vec2(5.0, 2.0), g, theme::TEXT);
                                tx = br.right() + 5.0;
                            }
                            let person = team.who(&r.email).or_else(|| team.who(&r.author));
                            let name = match person {
                                Some(m) if m.name == team.me => "You",
                                Some(m) => m.name.as_str(),
                                None => r.author.as_str(),
                            };
                            let who = pa.layout_no_wrap(
                                format!("{name} · {} · {}", r.when, r.hash),
                                egui::FontId::monospace(crate::theme::text::SMALL),
                                theme::TEXT_MUTED,
                            );
                            let left = rect.right() - 6.0 - who.size().x;
                            let room = (left - 20.0 - tx).max(30.0);
                            let subject = theme::elide(pa, &r.subject, &egui::FontId::proportional(crate::theme::text::BODY), room, false);
                            pa.text(
                                pos2(tx, mid),
                                egui::Align2::LEFT_CENTER,
                                subject,
                                egui::FontId::proportional(crate::theme::text::BODY),
                                theme::TEXT,
                            );
                            pa.galley(pos2(left, mid - who.size().y / 2.0), who, theme::TEXT_MUTED);
                            if let Some(m) = person {
                                pa.circle_filled(pos2(left - 9.0, mid), 4.5, Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]));
                            }
                        }
                        if let Some(danger) = undo {
                            self.commit.open(&p.path);
                            self.commit.ask(danger);
                        }
                    }
                    Page::Branches => {
                        theme::section(ui, "Branches");
                        for (b, cur) in &self.branches {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(b).color(if *cur { theme::ACCENT } else { theme::TEXT }));
                                if *cur {
                                    ui.label(egui::RichText::new("current").color(theme::TEXT_MUTED));
                                } else if theme::quiet_button(ui, "Switch", "Check this branch out").clicked() {
                                    acts.push(Act::Checkout(b.clone()));
                                }
                            });
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                crate::theme::kit::TextEdit::singleline(&mut self.branch_in)
                                    .hint_text("New branch name")
                                    .desired_width(200.0),
                            );
                            crate::theme::enabled_group(ui, !self.branch_in.trim().is_empty(), "Type a branch name first", |ui| {
                                if theme::quiet_button(ui, "Create and switch", "").clicked() {
                                    acts.push(Act::NewBranch);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("To bring a branch into this one:").color(theme::TEXT_SECONDARY));
                            if crate::theme::btn(ui, "Merge a branch…").clicked() {
                                self.tools.open_at(tools::TTab::Merge);
                            }
                        });
                    }
                    Page::Issues => {
                        if self.cfg.token.is_empty() {
                            ui.label("Sign in to GitHub (More) to see issues and pull requests.");
                            return;
                        }
                        match &self.issues {
                            None => {
                                ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
                            }
                            Some(Err(e)) => {
                                ui.label(egui::RichText::new(format!("{e:#}")).color(crate::theme::DANGER));
                            }
                            Some(Ok(v)) => {
                                if v.is_empty() {
                                    crate::forge_ui::empty(ui, "plus", "Nothing open", "");
                                }
                                for i in v {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(if i.pr { "PR" } else { "Issue" }).color(if i.pr {
                                            crate::theme::GROUP_7
                                        } else {
                                            crate::theme::SUCCESS
                                        }));
                                        if crate::theme::kit::link(ui, format!("#{} {}", i.number, i.title)).clicked() {
                                            acts.push(Act::Url(i.url.clone()));
                                        }
                                        ui.label(egui::RichText::new(&i.user).color(theme::TEXT_MUTED));
                                    });
                                }
                            }
                        }
                    }
                    Page::Release => {
                        theme::section(ui, "Build with Godot");
                        if self.presets.is_empty() {
                            crate::forge_ui::empty(
                                ui,
                                "plus",
                                "No export presets in this project yet",
                                "Add them in Godot (Project > Export).",
                            );
                        }
                        for (i, pr) in self.presets.iter().enumerate() {
                            let slug = release::slug(&pr.name);
                            let built = pc.last_build.get(&slug).cloned();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&pr.name).color(theme::TEXT));
                                ui.label(egui::RichText::new(&pr.platform).color(theme::TEXT_MUTED));
                                crate::theme::enabled_group(ui, !busy, "Another task is still running", |ui| {
                                    if theme::quiet_button(ui, "Build", "Export this preset with Godot").clicked() {
                                        acts.push(Act::Build(i));
                                    }
                                    let has = built.as_ref().is_some_and(|b| Path::new(b).exists());
                                    crate::theme::enabled_group(ui, has, "Build it first", |ui| {
                                        if theme::quiet_button(ui, "Push to itch", "Upload the last build with butler").clicked() {
                                            acts.push(Act::Itch(i));
                                        }
                                        if theme::quiet_button(ui, "Zip", "Package the last build as a .zip (DLsite, Fanza, Patreon)")
                                            .clicked()
                                        {
                                            acts.push(Act::Zip(i));
                                        }
                                    });
                                });
                                if let Some(b) = built {
                                    ui.label(egui::RichText::new(b).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
                                }
                            });
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("itch.io target");
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut pc.itch).hint_text("user/game").desired_width(200.0));
                            if theme::quiet_button(ui, "Set itch.io API key…", "The key butler uploads with, kept on this computer only")
                                .clicked()
                            {
                                acts.push(Act::Key);
                            }
                            ui.label(
                                egui::RichText::new("butler downloads itself on first push")
                                    .color(theme::TEXT_MUTED)
                                    .size(crate::theme::text::SMALL),
                            );
                        });
                        ui.add_space(10.0);
                        theme::section(ui, "Steam");
                        ui.horizontal(|ui| {
                            ui.label("App id");
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut pc.steam_app).desired_width(90.0));
                            ui.label("Depot id");
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut pc.steam_depot).desired_width(90.0));
                            ui.label("Account");
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.steam_user).desired_width(120.0));
                        });
                        ui.horizontal(|ui| {
                            crate::theme::enabled_group(ui, !busy, "Another task is still running", |ui| {
                                if theme::quiet_button(ui, "Write build files", "Make the SteamPipe .vdf files for the last build")
                                    .clicked()
                                {
                                    acts.push(Act::SteamPrep);
                                }
                                if theme::quiet_button(ui, "Upload with steamcmd", "Needs steamcmd installed").clicked() {
                                    acts.push(Act::SteamUp);
                                }
                            });
                        });
                        ui.add_space(10.0);
                        theme::section(
                            ui,
                            &format!("Changelog since {}", if self.changelog.0.is_empty() { "the start" } else { &self.changelog.0 }),
                        );
                        for l in self.changelog.1.iter().take(20) {
                            ui.label(egui::RichText::new(l).color(theme::TEXT_SECONDARY));
                        }
                        if self.changelog.1.is_empty() {
                            crate::forge_ui::empty(ui, "plus", "No commits yet", "Tick files on the Changes page and commit them.");
                        }
                        let text = self.changelog.1.join("\n");
                        let ver = net::version(&p.path);
                        ui.horizontal(|ui| {
                            if theme::quiet_button(ui, "Copy changelog", "").clicked() {
                                acts.push(Act::Copy(format!("{} {}\n\n{text}", p.name(), ver)));
                            }
                            if theme::quiet_button(ui, "Copy Patreon post", "A ready post: version, changes, download line").clicked() {
                                acts.push(Act::Copy(format!(
                                    "{} {} is out!\n\nWhat's new:\n{text}\n\nDownload: (add your link)",
                                    p.name(),
                                    ver
                                )));
                            }
                        });
                    }
                }
            });
        });
        self.page = page;
        self.invite_window(ui.ctx(), net::github_slug(&p.remote));
        if self.commit.confirm_window(ui.ctx()) {
            self.refresh_selected();
        }
        if serde_json::to_string(&pc).unwrap_or_default() != before {
            self.cfg.projects.insert(key, pc.clone());
            net::save(&self.cfg);
        }
        let tok = self.cfg.token.clone();
        let path = p.path.clone();
        for a in acts {
            match a {
                Act::Open => self.open_in_editor(&p),
                Act::Key => self.key_edit = Some(self.cfg.itch_key.clone()),
                Act::Reread => {
                    if let Some(entry) = self.list.iter_mut().find(|x| x.path == path) {
                        core::fill_git(entry);
                    }
                }
                Act::Init => match core::init_repo(&path) {
                    Ok(_) => self.refresh_selected(),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                },
                Act::Pull => {
                    let pa = path.clone();
                    self.spawn("Pulling…", After::Refresh, move |_| net::pull(&pa));
                }
                Act::Fetch => {
                    let pa = path.clone();
                    self.spawn("Checking for new work…", After::Refresh, move |_| net::fetch(&pa).map(|_| "Checked".into()));
                }
                Act::Push => {
                    let pa = path.clone();
                    self.spawn("Pushing…", After::Refresh, move |_| net::push(&pa));
                }
                Act::Publish(private) => {
                    if tok.is_empty() {
                        crate::github_login::ask("Sign in to publish this project");
                    } else {
                        let (pa, tk) = (path.clone(), tok.clone());
                        self.spawn("Creating the GitHub repository…", After::Refresh, move |_| {
                            net::create_repo(&tk, &pa, private).map(|u| format!("Published to {u}"))
                        });
                    }
                }
                Act::Checkout(b) => match net::checkout(&path, &b) {
                    Ok(_) => {
                        self.refresh_selected();
                    }
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                },
                Act::NewBranch => {
                    let n = std::mem::take(&mut self.branch_in);
                    match net::new_branch(&path, n.trim()) {
                        Ok(_) => self.refresh_selected(),
                        Err(e) => notify(Level::Error, format!("{e:#}")),
                    }
                }
                Act::Url(u) => open_url(&u),
                Act::Copy(t) => {
                    ui.ctx().copy_text(t);
                    notify(Level::Success, "Copied");
                }
                Act::Build(i) => {
                    let pr = self.presets[i].clone();
                    let pa = path.clone();
                    let slug = release::slug(&pr.name);
                    self.spawn(&format!("Building {}…", pr.name), After::None, move |log| {
                        release::godot_build(&pa, &pr, log).map(|d| d.to_string_lossy().into_owned())
                    });
                    let _ = slug;
                }
                Act::Itch(i) => {
                    let pr = self.presets[i].clone();
                    let slug = release::slug(&pr.name);
                    let Some(dir) = self.pcfg(&path).last_build.get(&slug).cloned() else { continue };
                    let (t, k, v) = (self.pcfg(&path).itch, self.cfg.itch_key.clone(), net::version(&path));
                    self.spawn("Pushing to itch.io…", After::None, move |log| {
                        release::itch_push(Path::new(&dir), &t, &release::channel(&pr), &k, &v, log).map(|_| "Pushed to itch.io".into())
                    });
                }
                Act::Zip(i) => {
                    let pr = self.presets[i].clone();
                    let slug = release::slug(&pr.name);
                    let Some(dir) = self.pcfg(&path).last_build.get(&slug).cloned() else { continue };
                    let out = Path::new(&dir).parent().unwrap_or(Path::new(".")).join(format!(
                        "{}-{}-{}.zip",
                        p.name(),
                        net::version(&path),
                        release::channel(&pr)
                    ));
                    self.spawn("Packaging…", After::None, move |log| {
                        release::package_zip(Path::new(&dir), &out, log).map(|o| format!("Wrote {}", o.display()))
                    });
                }
                Act::SteamPrep | Act::SteamUp => {
                    let Some((slug, dir)) = self.pcfg(&path).last_build.iter().next().map(|(a, b)| (a.clone(), b.clone())) else {
                        notify(Level::Warn, "There is no build to send yet. Press Build on a preset first");
                        continue;
                    };
                    let _ = slug;
                    let c = self.pcfg(&path);
                    match release::steam_files(Path::new(&dir), &c.steam_app, &c.steam_depot, &net::version(&path)) {
                        Err(e) => notify(Level::Error, format!("{e:#}")),
                        Ok(vdf) => {
                            if matches!(a, Act::SteamUp) {
                                let u = self.steam_user.clone();
                                self.spawn("Uploading to Steam…", After::None, move |log| {
                                    release::steam_push(&vdf, &u, log).map(|_| "Uploaded to Steam".into())
                                });
                            } else {
                                notify(Level::Success, format!("Wrote {}", vdf.display()));
                                self.log = vec![
                                    format!("Wrote {}", vdf.display()),
                                    "Run: steamcmd +login <account> +run_app_build <that file> +quit".into(),
                                ];
                            }
                        }
                    }
                }
            }
        }
        self.windows(ui);
    }
}

impl Projects {
    fn windows(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(p) = self.current().cloned() {
            if self.tools.open {
                let slug = net::github_slug(&p.remote);
                if self.tools.show(&ctx, &p.path, &p.branch, slug.as_deref(), &mut self.cfg) {
                    self.refresh_selected();
                }
            }
        }
        if (self.new.is_some() || self.clone.is_some() || self.account.is_some() || self.key_edit.is_some()) && theme::esc(&ctx) {
            if self.key_edit.take().is_none() && self.account.take().is_none() && self.clone.take().is_none() {
                self.new = None;
            }
        }
        if let Some(f) = &mut self.new {
            let (mut create, mut cancel) = (false, false);
            let err = core::valid_name(&f.name)
                .err()
                .map(|e| e.to_string())
                .or_else(|| self.root.join(&f.name).exists().then(|| "That folder already exists".to_string()));
            window::Window::new("New project")
                .room(theme::ROW_H)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    let name_box =
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).hint_text("Project name").desired_width(300.0));
                    theme::autofocus(&name_box);
                    if err.is_none() && theme::submitted(ui, &name_box) {
                        create = true;
                    }
                    crate::theme::kit::ComboBox::from_id_salt("proj_tpl")
                        .selected_text(core::TEMPLATES[f.template].1)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            for (i, t) in core::TEMPLATES.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut f.template, i, t.1);
                            }
                        });
                    ui.label(
                        egui::RichText::new(format!("Goes in {}", self.root.display()))
                            .color(theme::TEXT_MUTED)
                            .size(crate::theme::text::BODY),
                    );
                    if let (Some(e), false) = (&err, f.name.is_empty()) {
                        ui.label(egui::RichText::new(format!("{e:#}")).color(crate::theme::DANGER));
                    }
                    window::footer(ui, |ui| {
                        crate::theme::enabled_group(ui, err.is_none(), "Fix the problem shown above first", |ui| {
                            if theme::primary_button(ui, "", "Create", "Make the folder, starter files and a git repository").clicked() {
                                create = true;
                            }
                        });
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            if create {
                let dest = self.root.join(&f.name);
                let t = core::TEMPLATES[f.template].0;
                match core::scaffold(&dest, t) {
                    Ok(_) => {
                        notify(Level::Success, format!("Created {}", f.name));
                        self.sel = Some(dest);
                        self.new = None;
                        self.refresh();
                    }
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
            } else if cancel {
                self.new = None;
            }
        }
        if self.clone.is_some() {
            let (mut go, mut cancel) = (false, false);
            let mut pick: Option<(String, String)> = None;
            let busy = self.job.is_some();
            window::Window::new("Clone a repository")
                .room(theme::ROW_H)
                // Room for the list of repositories, which only comes when signed in.
                .min_height(if self.cfg.token.is_empty() { 0.0 } else { crate::theme::size::CARD_H })
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    match &self.repos {
                        _ if self.cfg.token.is_empty() => {
                            crate::forge_ui::callout(
                                ui,
                                crate::forge_ui::Tone::Teal,
                                "Sign in to GitHub (More) to pick from your repositories, or paste an https URL.",
                            );
                        }
                        None => {
                            ui.label(egui::RichText::new("Loading your repositories…").color(theme::TEXT_MUTED));
                        }
                        Some(Err(e)) => {
                            ui.label(egui::RichText::new(format!("{e:#}")).color(crate::theme::DANGER));
                        }
                        Some(Ok(v)) => {
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                for r in v {
                                    let exists = self.root.join(net::repo_name(&r.url)).exists();
                                    let txt = format!("{}{}  {}", r.full, if r.private { "  (private)" } else { "" }, r.updated);
                                    if ui
                                        .add_enabled(
                                            !exists,
                                            crate::theme::kit::Button::new(egui::RichText::new(txt).color(theme::TEXT)).frame(false),
                                        )
                                        .on_disabled_hover_text("A folder with that name is already there")
                                        .on_hover_text(if r.desc.is_empty() { "" } else { &r.desc })
                                        .clicked()
                                    {
                                        pick = Some((r.url.clone(), net::repo_name(&r.url)));
                                    }
                                }
                            });
                        }
                    }
                    if let Some(f) = &mut self.clone {
                        if let Some((u, n)) = pick {
                            f.url = u;
                            f.name = n;
                        }
                        let url_box = ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut f.url)
                                .hint_text("https://github.com/user/repo")
                                .desired_width(f32::INFINITY),
                        );
                        theme::autofocus(&url_box);
                        if f.name.is_empty() && !f.url.is_empty() {
                            f.name = net::repo_name(&f.url);
                        }
                        let name_box = ui
                            .horizontal(|ui| {
                                ui.label("Folder");
                                ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).desired_width(200.0))
                            })
                            .inner;
                        let err = if !net::clone_ok(&f.url) {
                            Some("Paste an https:// URL".to_string())
                        } else {
                            core::valid_name(&f.name)
                                .err()
                                .map(|e| e.to_string())
                                .or_else(|| self.root.join(&f.name).exists().then(|| "That folder already exists".to_string()))
                        };
                        if err.is_none() && !busy && (theme::submitted(ui, &url_box) || theme::submitted(ui, &name_box)) {
                            go = true;
                        }
                        window::footer_block(ui, |ui| {
                            if let Some(e) = err.as_ref().filter(|_| !f.url.is_empty()) {
                                ui.label(egui::RichText::new(e).color(crate::theme::DANGER));
                            }
                            ui.horizontal(|ui| {
                                crate::theme::enabled_group(
                                    ui,
                                    err.is_none() && !busy,
                                    "Fix the problem shown above, or wait for the running task",
                                    |ui| {
                                        if theme::primary_button(ui, "", "Clone", "Download the repository into your projects folder")
                                            .clicked()
                                        {
                                            go = true;
                                        }
                                    },
                                );
                                if crate::theme::btn(ui, "Cancel").clicked() {
                                    cancel = true;
                                }
                            });
                        });
                    }
                });
            if go {
                if let Some(f) = &self.clone {
                    let (url, dest) = (f.url.clone(), self.root.join(&f.name));
                    let d2 = dest.clone();
                    self.spawn("Cloning…", After::Cloned(d2), move |log| net::clone_logged(&url, &dest, log).map(|_| "Cloned".into()));
                }
            } else if cancel {
                self.clone = None;
            }
        }
        if self.account.is_some() {
            let mut cancel = false;
            window::Window::new("GitHub").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
                &ctx,
                |ui| {
                    ui.label(format!("Signed in as {}", self.cfg.login));
                    ui.horizontal(|ui| {
                        if crate::theme::btn_any(ui, egui::RichText::new("Sign out").color(theme::DANGER)).clicked() {
                            self.cfg.token.clear();
                            self.cfg.login.clear();
                            net::save(&self.cfg);
                            crate::github_login::signed_out();
                            self.repos_rx = None;
                            self.repos = None;
                            self.cloud.clear();
                            self.sel_cloud = None;
                            cancel = true;
                        }
                        if crate::theme::btn(ui, "Close").clicked() {
                            cancel = true;
                        }
                    });
                },
            );
            if cancel {
                self.account = None;
            }
        }
        if let Some(k) = &mut self.key_edit {
            let (mut save, mut cancel) = (false, false);
            window::Window::new("itch.io API key")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    crate::forge_ui::callout(
                        ui,
                        crate::forge_ui::Tone::Teal,
                        "Make a key at itch.io > Settings > API keys. Kiln uses it with butler to upload builds.",
                    );
                    ui.add(crate::theme::kit::TextEdit::singleline(k).password(true).desired_width(320.0));
                    ui.horizontal(|ui| {
                        if theme::primary_button(ui, "", "Save", "").clicked() {
                            save = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            cancel = true;
                        }
                        if crate::theme::kit::link(ui, "Open the page").clicked() {
                            open_url("https://itch.io/user/settings/api-keys");
                        }
                    });
                });
            if save {
                self.cfg.itch_key = k.trim().to_string();
                net::save(&self.cfg);
                self.key_edit = None;
            } else if cancel {
                self.key_edit = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/git/tabs/projects/buttons.rs"]
mod buttons;
