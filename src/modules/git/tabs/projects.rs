use crate::ui::dialog::{Answer, Dialog};
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme::{self, size},
    ui::files::repaint,
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};
mod acts;
mod branches_ui;
mod cloud;
mod cloud_ui;
pub(crate) mod commit;
pub(crate) mod core;
mod dialogs;
mod docks;
mod headline;
pub mod history;
mod history_ui;
mod ignored;
mod issues_ui;
pub mod kiln_merge;
mod list_ui;
pub mod net;
pub(crate) mod release;
mod release_ui;
pub mod remote;
pub(crate) mod shelf;
mod tools;
pub mod vcs;
use acts::Act;
use core::{Kind, Project, Row};

/// How many commits the History panel reads at first, and how many more each "Show older commits" adds.
const COMMITS_SHOWN: usize = 300;

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Godot,
    Web,
    Software,
    Other,
    Cloud,
    /// Taken off the list by the user.
    Removed,
}
impl Filter {
    fn takes(self, kind: Kind) -> bool {
        match self {
            Filter::All | Filter::Cloud => true,
            // Not a kind: the list looks these up itself.
            Filter::Removed => false,
            Filter::Godot => kind == Kind::Godot,
            Filter::Web => kind == Kind::Web,
            Filter::Software => kind == Kind::Software,
            Filter::Other => matches!(kind, Kind::Other | Kind::Blender),
        }
    }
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
    /// Reads this project again, also after a task that failed half way.
    Refresh(PathBuf),
    Cloned(PathBuf),
    Created(PathBuf),
    /// Remembers the folder that the job made as this project's last build of an export preset.
    Built(PathBuf, core::Preset),
}
struct Job {
    rx: mpsc::Receiver<Msg>,
    after: After,
}
/// What the History, Branches and Release panels show, read in the background: every read runs the git program.
#[derive(Default)]
struct Repo {
    rows: Vec<Row>,
    branches: Vec<(String, bool)>,
    tags: Vec<String>,
    stashes: Vec<vcs::Stash>,
    /// The name of this version, the version before it and what is new since then.
    version: String,
    changelog: (String, Vec<String>),
}

impl Repo {
    fn read(p: &Path, commits: usize) -> Self {
        // What is stored in a larger repository can be from any folder of it.
        let stashes = if crate::platform::git::larger(p).is_some() { vec![] } else { vcs::stash_list(p) };
        Self {
            rows: core::graph(p, commits),
            branches: vcs::branches(p),
            tags: vcs::tags(p),
            stashes,
            version: net::version(p),
            changelog: net::changelog(p),
        }
    }
}

pub struct Projects {
    root: PathBuf,
    list: Vec<Project>,
    rx: Option<mpsc::Receiver<Vec<Project>>>,
    sel: Option<PathBuf>,
    search: String,
    filter: Filter,
    repo: Repo,
    /// The project `repo` is of.
    repo_of: Option<PathBuf>,
    commits_shown: usize,
    reading: Option<mpsc::Receiver<(Project, Repo)>>,
    new: Option<NewForm>,
    /// The project the panels were read for; None reads them again.
    shown: Option<PathBuf>,
    presets: Vec<core::Preset>,
    /// When the export presets were last written as the Release panel read them; None reads them again.
    release_read: Option<Option<std::time::SystemTime>>,
    cfg: net::Cfg,
    job: Option<Job>,
    /// The running job printed something, so its output came to the front.
    told: bool,
    log: Vec<String>,
    clone: Option<CloneForm>,
    repos: Option<anyhow::Result<Vec<net::Repo>>>,
    repos_rx: Option<mpsc::Receiver<anyhow::Result<Vec<net::Repo>>>>,
    key_edit: Option<String>,
    ask: Option<branches_ui::Ask>,
    issues_asked: bool,
    issues: Option<anyhow::Result<Vec<net::Issue>>>,
    issues_rx: Option<mpsc::Receiver<anyhow::Result<Vec<net::Issue>>>>,
    steam_user: String,
    private: bool,
    /// The question who may see it, before the project goes to GitHub.
    publish: bool,
    step: release_ui::Step,
    tools: tools::GitTools,
    commit: commit::Commit,
    /// Files waited for a choice in the last frame.
    clashed: bool,
    cloud: Vec<net::Repo>,
    sel_cloud: Option<String>,
    everything: bool,
    local: Option<PathBuf>,
    invite: Option<String>,
    signed: u64,
    /// What the panels asked for in this frame.
    acts: Vec<Act>,
    /// A panel to bring to the front at the next frame.
    want: Option<&'static str>,
    /// Where the Add project menu of the empty screen is open, and whether it opened in this frame.
    add_at: Option<(Pos2, bool)>,
}

fn default_root() -> PathBuf {
    crate::workspace::home().join("Projects")
}

fn with_root(root: PathBuf) -> Projects {
    Projects {
        root,
        list: vec![],
        rx: None,
        sel: None,
        search: String::new(),
        filter: Filter::All,
        repo: Repo::default(),
        repo_of: None,
        commits_shown: COMMITS_SHOWN,
        reading: None,
        new: None,
        shown: None,
        presets: vec![],
        release_read: None,
        cfg: net::load(),
        job: None,
        told: false,
        log: vec![],
        clone: None,
        repos: None,
        repos_rx: None,
        key_edit: None,
        ask: None,
        issues_asked: false,
        issues: None,
        issues_rx: None,
        steam_user: String::new(),
        private: true,
        publish: false,
        step: release_ui::Step::Build,
        tools: Default::default(),
        commit: Default::default(),
        clashed: false,
        cloud: vec![],
        sel_cloud: None,
        everything: false,
        local: None,
        invite: None,
        signed: crate::github_login::generation(),
        acts: vec![],
        want: None,
        add_at: None,
    }
}

pub fn new() -> Box<dyn Tab> {
    let mut projects: Projects = with_root(projects_root());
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
        // Clones the user put outside the projects folder.
        let elsewhere: Vec<PathBuf> = self.cfg.elsewhere.values().cloned().collect();
        self.rx = Some(rx);
        self.shown = None;
        std::thread::spawn(move || {
            let mut list = core::scan(&root);
            for folder in crate::workspace::folders().into_iter().chain(elsewhere) {
                if !list.iter().any(|p| p.path == folder) && folder.is_dir() {
                    list.insert(0, core::in_workspace(&folder));
                }
            }
            let _ = tx.send(list);
            repaint();
        });
    }
    fn current(&self) -> Option<&Project> {
        self.sel.as_ref().and_then(|s| self.list.iter().find(|p| &p.path == s))
    }
    /// The project on screen: none while a repository that is only on GitHub is selected.
    fn open_project(&self) -> Option<&Project> {
        self.current().filter(|_| self.sel_cloud.is_none())
    }
    fn open_git(&self) -> Option<&Project> {
        self.open_project().filter(|p| p.is_git)
    }
    fn key(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }
    fn pcfg(&self, p: &Path) -> net::ProjCfg {
        self.cfg.projects.get(&Self::key(p)).cloned().unwrap_or_default()
    }
    /// Reads what the panels show, for a project that was just selected or that a command changed.
    fn load_detail(&mut self) {
        let Some(path) = self.current().map(|p| p.path.clone()) else { return };
        if self.shown.as_ref() == Some(&path) {
            return;
        }
        if self.repo_of.as_ref() != Some(&path) {
            self.repo = Repo::default();
            self.repo_of = Some(path.clone());
            self.commits_shown = COMMITS_SHOWN;
            self.forget_issues();
        }
        self.release_read = None;
        self.commit.open(&path);
        self.shown = Some(path);
        self.read_repo();
    }
    fn forget_issues(&mut self) {
        self.issues = None;
        self.issues_rx = None;
        self.issues_asked = false;
    }
    /// Reads how the project stands and its history.
    fn read_repo(&mut self) {
        let Some(mut project) = self.current().cloned() else {
            self.reading = None;
            return;
        };
        let (tx, rx) = mpsc::channel();
        let commits = self.commits_shown;
        self.reading = Some(rx);
        std::thread::spawn(move || {
            core::fill_git(&mut project);
            let repo = if project.is_git { Repo::read(&project.path, commits) } else { Repo::default() };
            let _ = tx.send((project, repo));
            repaint();
        });
    }
    fn poll_reading(&mut self) {
        let Some(rx) = &self.reading else { return };
        match rx.try_recv() {
            Ok((project, repo)) => {
                self.reading = None;
                // The selection may have moved on meanwhile.
                if self.repo_of.as_ref() == Some(&project.path) {
                    self.repo = repo;
                }
                if let Some(entry) = self.list.iter_mut().find(|p| p.path == project.path) {
                    *entry = project;
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => self.reading = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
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
        self.told = false;
        let (tx, rx) = mpsc::channel();
        self.job = Some(Job { rx, after });
        std::thread::spawn(move || {
            let lines = tx.clone();
            let log = move |l: String| {
                let _ = lines.send(Msg::Line(l));
                repaint();
            };
            // {:#} also shows what an anyhow error was doing when it failed.
            let r = f(&log).map_err(|e| anyhow::anyhow!("{e:#}"));
            let _ = tx.send(Msg::Done(r));
            repaint();
        });
    }
    fn poll(&mut self, ui: &egui::Ui) {
        let mut done = None;
        if let Some(j) = &self.job {
            while let Ok(m) = j.rx.try_recv() {
                match m {
                    Msg::Line(l) => {
                        self.log.push(l);
                        // Only a task with something to read covers the history.
                        if !std::mem::replace(&mut self.told, true) {
                            self.want = Some(docks::OUTPUT);
                        }
                    }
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
                    self.after_ok(j.after, &m);
                    self.log.push(m);
                }
                Err(e) => {
                    let why = format!("{e:#}");
                    // A login that git itself needs is not the one Kiln can ask for.
                    if !(why.contains(net::TOKEN_REFUSED) && crate::github_login::ask_if_auth(&why)) {
                        notify(Level::Error, &why);
                    }
                    self.log.push(format!("Failed: {why}"));
                    if let After::Refresh(project) = j.after {
                        self.refresh_project(&project);
                    }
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
    /// `said` is what the finished job gave back.
    fn after_ok(&mut self, a: After, said: &str) {
        match a {
            After::None => {}
            After::Refresh(project) => self.refresh_project(&project),
            After::Cloned(d) => {
                self.clone = None;
                self.go_to(d);
            }
            After::Created(d) => {
                self.new = None;
                self.go_to(d);
            }
            After::Built(project, preset) => self.remember_build(&project, &preset, Some(said)),
        }
    }
    /// Notes where the last build of an export preset is, or that there is none.
    fn remember_build(&mut self, project: &Path, preset: &core::Preset, folder: Option<&str>) {
        let builds = &mut self.cfg.projects.entry(Self::key(project)).or_default().last_build;
        let slug = release::slug(&preset.name);
        match folder {
            Some(folder) => builds.insert(slug, folder.to_string()),
            None => builds.remove(&slug),
        };
        net::save(&self.cfg);
    }
    /// Selects a project that has just come to this computer.
    fn go_to(&mut self, folder: PathBuf) {
        self.sel = Some(folder);
        self.sel_cloud = None;
        // It is not the one you are working in, which would take the selection back.
        self.everything = true;
        self.refresh();
    }
    /// Reads a project again, after something changed it.
    fn refresh_project(&mut self, path: &Path) {
        if self.sel.as_deref() == Some(path) {
            self.shown = None;
        } else {
            self.refresh();
        }
    }
    fn load_repos(&mut self) {
        if self.cfg.token.is_empty() || self.repos_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let t = self.cfg.token.clone();
        self.repos_rx = Some(rx);
        if !matches!(self.repos, Some(Ok(_))) {
            self.repos = None;
        }
        std::thread::spawn(move || {
            let _ = tx.send(net::repos(&t));
            repaint();
        });
    }
}

fn kind_col(k: Kind) -> Color32 {
    match k {
        Kind::Godot => crate::theme::GROUP_6,
        Kind::Web => crate::theme::GROUP_4,
        Kind::Software => crate::theme::GROUP_3,
        Kind::Blender => crate::theme::GROUP_2,
        Kind::Other => theme::TEXT_MUTED,
    }
}
fn lane_col(i: usize) -> Color32 {
    use crate::theme::*;
    [GROUP_2, GROUP_6, GROUP_4, GROUP_7, GROUP_3, GROUP_5][i % 6]
}

impl Tab for Projects {
    fn id(&self) -> &'static str {
        "projects"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let account = if self.cfg.login.is_empty() { "Sign in to GitHub…".to_string() } else { format!("GitHub: {}", self.cfg.login) };
        if crate::ui::menu::item(ui, "user", &account).clicked() {
            crate::github_login::account();
            ui.close();
        }
        // What is needed rarely, once there is a project to do it to.
        if self.open_git().is_some() {
            if self.add_rows(ui) {
                ui.close();
            }
            ui.separator();
            for (page, icon, name, tip) in tools::PAGES {
                if crate::ui::menu::item(ui, icon, &format!("{name}…")).on_hover_text(tip).clicked() {
                    self.tools.open_at(page);
                    ui.close();
                }
            }
        }
        ui.separator();
        Self::panel_rows(ui);
        if crate::ui::menu::item(ui, "refresh", "Refresh").clicked() {
            self.forget_issues();
            self.refresh();
            self.load_repos();
            ui.close();
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(rx) = &self.rx {
            if let Ok(l) = rx.try_recv() {
                self.list = l;
                self.rx = None;
                self.update_cloud();
                if self.sel.is_none() {
                    self.select_first();
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        self.poll(ui);
        self.poll_reading();
        self.commit.busy = self.job.is_some();
        theme::git_missing(ui);
        if self.signed != crate::github_login::generation() {
            self.signed = crate::github_login::generation();
            let fresh = net::load();
            self.cfg.token = fresh.token;
            self.cfg.login = fresh.login;
            self.repos = None;
            self.repos_rx = None;
            if self.cfg.token.is_empty() {
                self.cloud.clear();
                self.sel_cloud = None;
            }
            self.forget_issues();
            self.load_repos();
        }
        if crate::github_login::ready("git_publish") {
            self.publish = true;
        }
        self.follow_workspace();
        self.load_detail();
        let ctx = ui.ctx().clone();
        let branch = self.open_git().map(|p| p.branch.clone());
        // A task also ends while a repository on GitHub is on screen, or when it was what started tracking the project.
        if branch.is_some() || self.commit.doing().is_some() {
            self.commit.branch = branch.unwrap_or_default();
            if self.commit.keep_up(&ctx) {
                self.acts.push(Act::Reread);
            }
        }
        // Half way through a merge every file that both sides changed is a clash.
        if !self.commit.busy() {
            let clashes = self.commit.clashes();
            if clashes && !std::mem::replace(&mut self.clashed, clashes) {
                self.want = Some(docks::CHANGES);
            }
            self.clashed = clashes;
        }
        self.headline(ui);
        self.status_bar(ui);
        self.docks_ui(ui);
        self.work_area(ui);
        self.do_acts(&ctx);
        self.windows(&ctx);
    }
}

impl Projects {
    /// Keeps to the project you are working in, unless every project was asked for.
    fn follow_workspace(&mut self) {
        let here = crate::workspace::current_folder().filter(|f| f.is_dir());
        if self.local != here {
            self.local = here.clone();
            self.everything = false;
            self.sel_cloud = None;
            if let Some(f) = &here {
                self.sel = Some(f.clone());
            }
        }
        if let Some(folder) = here.filter(|_| !self.everything) {
            if !self.list.iter().any(|p| p.path == folder) {
                // How it stands with git comes with the history.
                self.list.insert(0, core::found(&folder));
            }
            self.sel = Some(folder);
            self.sel_cloud = None;
        }
    }

    /// What the panels leave free: the selected file, or what to do first when there is none.
    fn work_area(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 0.0, theme::BACKGROUND);
        if let Some(full_name) = self.sel_cloud.clone() {
            match self.cloud.iter().find(|repo| repo.full == full_name).cloned() {
                Some(repo) => return self.cloud_detail(ui, &repo),
                None => self.sel_cloud = None,
            }
        }
        if self.open_git().is_some() {
            self.commit.look_at(ui);
        } else if self.current().is_some_and(|p| !p.read) {
            ui.centered_and_justified(|ui| ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED)));
        } else if self.current().is_some() {
            let say = "Git keeps every version of your files, so you can always go back.";
            if theme::empty_state(ui, area, "Not tracked with git yet", say, &["Start tracking with git"]).is_some() {
                self.acts.push(Act::Init);
            }
        } else if self.rx.is_some() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("Scanning…").color(theme::TEXT_MUTED));
            });
        } else if let Some(note) = self.no_match() {
            if theme::empty_state(ui, area, &note, "", &[self.clear_label()]).is_some() {
                self.clear_search();
            }
        } else if theme::empty_state(ui, area, "No projects found", "Make a new one, or clone one from GitHub.", &["Add project"]).is_some()
        {
            let at = ui.ctx().pointer_interact_pos().unwrap_or(area.center());
            self.add_at = Some((at, true));
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/git/tabs/projects/buttons.rs"]
mod buttons;
