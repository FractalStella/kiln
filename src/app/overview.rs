use crate::{
    modules::{
        Level,
        git::tabs::projects::{core, net},
        notify,
    },
    suite, team, theme, workspace,
};
use eframe::egui::{self, RichText, vec2};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Instant,
};

// The boxes, in the order they are shown: what is most urgent first.
pub const WIDGETS: [(&str, &str); 6] =
    [("jam", "Jam deadline"), ("mine", "Mine"), ("tasks", "Tasks"), ("git", "Latest changes"), ("bugs", "Playtest bugs"), ("team", "Team")];

/// The boxes that belong to one module go with it when it is hidden.
pub fn widget_shown(id: &str) -> bool {
    match id {
        "jam" => crate::suite::reachable("jams"),
        "bugs" => crate::suite::reachable("playtest"),
        _ => true,
    }
}

#[derive(Clone, Default, Debug)]
pub struct Commit {
    pub summary: String,
    pub who: String,
    pub email: String,
    pub at: i64,
}
#[derive(Clone, Default, Debug)]
pub struct Git {
    pub branch: String,
    pub dirty: usize,
    pub conflicts: usize,
    pub started: bool,
    pub ahead: usize,
    pub behind: usize,
    pub remote: String,
    pub commits: Vec<Commit>,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Task {
    pub title: String,
    pub column: String,
    pub state: u8,
    pub who: String,
    pub due: String,
    pub file: PathBuf,
    pub line: u32,
}

pub fn todo_in(line: &str, hash_comments: bool) -> Option<(String, String)> {
    let at = line.find("TODO")?;
    let before = line[..at].trim_end();
    let marker =
        if hash_comments { before.ends_with('#') } else { before.ends_with("//") || before.ends_with("/*") || before.ends_with('*') };
    if !marker && !before.ends_with("//") {
        return None;
    }
    let rest = &line[at + 4..];
    if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let (who, rest) = match rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((who, rest)) => (who.trim().to_string(), rest),
        None => (String::new(), rest),
    };
    let text = rest.trim_start_matches([':', '-', ' ']).trim_end_matches("*/").trim();
    Some((if text.is_empty() { "TODO".to_string() } else { text.chars().take(100).collect() }, who))
}

fn code_todos(file: &Path, out: &mut Vec<Task>) {
    let ext = file.extension().and_then(|x| x.to_str()).unwrap_or("");
    if !matches!(ext, "gd" | "kn" | "cs" | "gdshader") || std::fs::metadata(file).is_ok_and(|m| m.len() > 600_000) {
        return;
    }
    if ext == "gd" && file.with_extension("kn").is_file() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(file) else { return };
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for (i, line) in text.lines().enumerate() {
        if out.len() >= 200 {
            break;
        }
        let found = todo_in(line, matches!(ext, "gd" | "kn")).or_else(|| if ext == "kn" { todo_in(line, false) } else { None });
        if let Some((title, who)) = found {
            out.push(Task {
                title,
                column: format!("{name}:{}", i + 1),
                state: 1,
                who,
                due: String::new(),
                file: file.to_path_buf(),
                line: i as u32 + 1,
            });
        }
    }
}
#[derive(Clone, Default, Debug)]
pub struct Data {
    pub folder: PathBuf,
    pub git: Option<Git>,
    pub files: BTreeMap<&'static str, (usize, PathBuf)>,
    pub tasks: Vec<Task>,
    pub bugs: Vec<(String, u8, PathBuf)>,
    pub game: Option<(PathBuf, usize, usize)>,
    pub jam_end: Option<(String, i64)>,
}

pub enum Do {
    SignIn,
    Open(&'static suite::Module),
    OpenFile(&'static suite::Module, PathBuf),
    Pull,
    Fetch,
    Hidden(Vec<String>),
    CloseWelcome,
    FromGit,
    OpenCode(PathBuf, u32),
    Project(workspace::Ask),
}

#[derive(Default)]
pub struct Overview {
    pub data: Data,
    loading: Option<mpsc::Receiver<Data>>,
    loaded_at: Option<Instant>,
    fetching: Option<mpsc::Receiver<anyhow::Result<()>>>,
    fetched: Option<PathBuf>,
    fetched_at: Option<Instant>,
    pub relaxed: bool,
    pulling: Option<mpsc::Receiver<anyhow::Result<String>>>,
    pub welcome: Option<PathBuf>,
    pub changed: u64,
    pub needs_sign_in: Option<String>,
    signed: u64,
}

/// What the top bar's Git chip shows: one state, with an icon, a colour, a count and a plain tip.
pub struct GitChip {
    pub icon: &'static str,
    pub colour: egui::Color32,
    pub count: usize,
    pub tip: String,
}

fn files(n: usize) -> String {
    if n == 1 { "1 file".into() } else { crate::util::text::pl(format!("{n} file(s)")) }
}

/// The chip state, worst first: a choice to make, files changed, waiting to sync, all saved, not started.
pub fn git_chip(g: &Git) -> GitChip {
    let on = if g.branch.is_empty() { String::new() } else { format!(" You are on \u{201c}{}\u{201d}.", g.branch) };
    let (icon, colour, count, text) = if !g.started {
        ("dashed", theme::TEXT_MUTED, 0, "Not saved anywhere yet. Click to open Projects and start saving your work".to_string())
    } else if g.conflicts > 0 {
        ("warning", theme::DANGER, g.conflicts, format!("{} need your choice before you can go on", files(g.conflicts)))
    } else if g.dirty > 0 {
        ("pencil", theme::WARNING, g.dirty, format!("{} changed since the last save", files(g.dirty)))
    } else if g.ahead > 0 || g.behind > 0 {
        let word = |n: usize| if n == 1 { "change" } else { "changes" };
        let mut parts = Vec::new();
        if g.behind > 0 {
            parts.push(format!("{} saved {} waiting to come in from the cloud", g.behind, word(g.behind)));
        }
        if g.ahead > 0 {
            parts.push(format!("{} saved {} waiting to go to the cloud", g.ahead, word(g.ahead)));
        }
        ("sync", theme::INFO, if g.behind > 0 { g.behind } else { g.ahead }, parts.join(", "))
    } else {
        ("check", theme::SUCCESS, 0, "All saved".to_string())
    };
    GitChip { icon, colour, count, tip: format!("{text}.{on} Click for changes and history") }
}

pub fn read_git(folder: &Path) -> Option<Git> {
    if !folder.join(".git").exists() {
        return None;
    }
    let mut project = core::Project { path: folder.to_path_buf(), is_git: true, ..Default::default() };
    core::fill_git(&mut project);
    let commits = crate::platform::git::log(folder, &["--date-order", "-n", "30", "HEAD"])
        .into_iter()
        .map(|c| Commit { summary: c.subject, who: c.author, email: c.email, at: c.when })
        .collect();
    Some(Git {
        branch: project.branch,
        dirty: project.dirty,
        conflicts: project.conflicts,
        started: project.started,
        ahead: project.ahead,
        behind: project.behind,
        remote: project.remote,
        commits,
    })
}

type Cached = (std::time::SystemTime, u64, Option<std::sync::Arc<serde_json::Value>>);
static READ: std::sync::Mutex<Option<std::collections::HashMap<PathBuf, Cached>>> = std::sync::Mutex::new(None);
pub fn entry(file: &Path, name: &str) -> Option<std::sync::Arc<serde_json::Value>> {
    let meta = std::fs::metadata(file).ok()?;
    let stamp = (meta.modified().ok()?, meta.len());
    if let Some(known) = READ.lock().ok().and_then(|c| c.as_ref().and_then(|c| c.get(file).cloned()))
        && (known.0, known.1) == stamp
    {
        return known.2;
    }
    let made =
        crate::project::load_doc(file).ok().and_then(|z| z.get(name).and_then(|b| serde_json::from_slice(b).ok())).map(std::sync::Arc::new);
    if let Ok(mut cache) = READ.lock() {
        cache.get_or_insert_with(Default::default).insert(file.to_path_buf(), (stamp.0, stamp.1, made.clone()));
    }
    made
}

pub fn tasks_in(doc: &serde_json::Value, file: &Path) -> Vec<Task> {
    let mut out = vec![];
    for board in doc["boards"].as_array().into_iter().flatten() {
        for column in board["columns"].as_array().into_iter().flatten() {
            let state = column["state"].as_u64().unwrap_or(1) as u8;
            if state >= 3 {
                continue;
            }
            for card in column["cards"].as_array().into_iter().flatten().filter(|c| c["archived"] != true) {
                out.push(Task {
                    line: 0,
                    title: card["title"].as_str().unwrap_or("").to_string(),
                    column: column["name"].as_str().unwrap_or("").to_string(),
                    state,
                    who: card["who"].as_str().unwrap_or("").to_string(),
                    due: card["due"].as_str().unwrap_or("").to_string(),
                    file: file.to_path_buf(),
                });
            }
        }
    }
    out
}

pub fn bugs_in(doc: &serde_json::Value, file: &Path) -> Vec<(String, u8, PathBuf)> {
    doc["reports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["status"].as_u64().unwrap_or(0) < 2)
        .map(|r| (r["title"].as_str().unwrap_or("").to_string(), r["severity"].as_u64().unwrap_or(1) as u8, file.to_path_buf()))
        .collect()
}

pub fn gather(folder: &Path, jam: &str) -> Data {
    let mut data = Data { folder: folder.to_path_buf(), git: read_git(folder), ..Default::default() };
    for (_, path, module) in workspace::files(folder) {
        let slot = data.files.entry(module.id).or_insert((0, path.clone()));
        slot.0 += 1;
        if module.id == "board"
            && data.tasks.len() < 500
            && let Some(doc) = entry(&path, "board/boards.json")
        {
            data.tasks.extend(tasks_in(&doc, &path));
        }
        if module.id == "playtest"
            && let Some(doc) = entry(&path, "reports.json")
        {
            data.bugs.extend(bugs_in(&doc, &path));
        }
    }
    data.tasks.sort_by(|a, b| b.state.cmp(&a.state).then_with(|| (a.due.is_empty(), &a.due).cmp(&(b.due.is_empty(), &b.due))));
    data.bugs.sort_by(|a, b| b.1.cmp(&a.1));
    if let Some(game) = workspace::games_in(folder).into_iter().next() {
        fn count(dir: &Path, depth: u8, out: &mut (usize, usize), todos: &mut Vec<Task>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name == "addons" || name == "builds" {
                    continue;
                }
                if p.is_dir() {
                    if depth < 5 {
                        count(&p, depth + 1, out, todos);
                    }
                } else {
                    match p.extension().and_then(|x| x.to_str()) {
                        Some("tscn") => out.0 += 1,
                        Some("gd" | "cs" | "kn") => {
                            out.1 += 1;
                            code_todos(&p, todos);
                        }
                        _ => code_todos(&p, todos),
                    }
                }
            }
        }
        let mut found = (0, 0);
        let mut todos = vec![];
        count(&game, 0, &mut found, &mut todos);
        data.tasks.extend(todos);
        data.game = Some((game, found.0, found.1));
    }
    if !jam.is_empty()
        && let Some(store) = crate::shell::data_dir(cfg!(test)).map(|d| d.join("jams").join("jams.json"))
        && let Some(doc) = std::fs::read(store).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    {
        data.jam_end = doc["jams"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|j| j["url"].as_str() == Some(jam))
            .map(|j| (j["title"].as_str().unwrap_or("Jam").to_string(), j["end"].as_i64().unwrap_or(0)));
    }
    data
}

use crate::util::time::unix_now as now;
fn since(at: i64) -> String {
    crate::util::time::ago(at, crate::util::time::unix_now())
}
pub fn mine<'a>(team: &'a team::Team, text: &str, email: &str) -> bool {
    let Some(me) = team.mine() else { return false };
    [text, email].iter().any(|t| team.who(t).is_some_and(|m| m == me))
}

impl Overview {
    pub fn busy(&self) -> (bool, bool) {
        (self.fetching.is_some(), self.pulling.is_some())
    }
    pub fn pull(&mut self, ctx: &egui::Context) {
        if self.pulling.is_some() || self.data.folder.as_os_str().is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pulling = Some(rx);
        let folder = self.data.folder.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(net::pull(&folder).map_err(|e| anyhow::anyhow!("{e:#}")));
            ctx.request_repaint();
        });
    }
    pub fn fetch(&mut self, ctx: &egui::Context) {
        if self.fetching.is_some() || self.data.git.as_ref().is_none_or(|g| g.remote.is_empty()) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.fetching = Some(rx);
        self.fetched = Some(self.data.folder.clone());
        self.fetched_at = Some(Instant::now());
        let folder = self.data.folder.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(net::fetch(&folder).map_err(|e| anyhow::anyhow!("{e:#}")));
            ctx.request_repaint();
        });
    }
    pub fn tick(&mut self, folder: Option<&Path>, jam: &str, ctx: &egui::Context) {
        let Some(folder) = folder else {
            self.data = Data::default();
            self.loading = None;
            self.loaded_at = None;
            self.fetched = None;
            return;
        };
        if self.data.folder != folder {
            self.data = Data { folder: folder.to_path_buf(), ..Default::default() };
            self.loading = None;
            self.loaded_at = None;
            self.fetching = None;
            self.pulling = None;
            self.fetched = None;
            self.needs_sign_in = None;
        }
        if self.signed != crate::github_login::generation() {
            self.signed = crate::github_login::generation();
            if self.needs_sign_in.take().is_some() {
                self.fetched = None;
            }
        }
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(data) => {
                    self.loading = None;
                    if data.folder == folder {
                        self.data = data;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.loading = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let every = if self.relaxed { 30 } else { 8 };
        if self.loading.is_none() && self.loaded_at.is_none_or(|t| t.elapsed().as_secs() >= every) {
            let (tx, rx) = mpsc::channel();
            self.loading = Some(rx);
            self.loaded_at = Some(Instant::now());
            let (folder, jam, ctx) = (folder.to_path_buf(), jam.to_string(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(gather(&folder, &jam));
                ctx.request_repaint();
            });
        }
        let stale = self.fetched_at.is_some_and(|t| t.elapsed().as_secs() >= 180) && self.needs_sign_in.is_none();
        if (self.fetched.as_deref() != Some(folder) || stale) && self.data.git.as_ref().is_some_and(|g| !g.remote.is_empty()) && !cfg!(test)
        {
            self.fetch(ctx);
        }
        if let Some(rx) = &self.fetching
            && let Ok(done) = rx.try_recv()
        {
            self.fetching = None;
            self.loaded_at = None;
            if let Err(e) = done
                && crate::github_login::is_auth_error(&format!("{:#}", e))
            {
                self.needs_sign_in = Some(format!("{e:#}"));
            }
        }
        if let Some(rx) = &self.pulling
            && let Ok(done) = rx.try_recv()
        {
            self.pulling = None;
            self.loaded_at = None;
            match done {
                Ok(m) => {
                    self.changed += 1;
                    notify(Level::Success, m);
                }
                Err(e) => {
                    if !crate::github_login::ask_if_auth(&format!("{:#}", e)) {
                        notify(Level::Error, format!("{e:#}"))
                    }
                }
            }
        }
    }

    pub fn update_button(&self, ui: &mut egui::Ui, acts: &mut Vec<Do>) {
        let Some(git) = &self.data.git else { return };
        if self.pulling.is_some() {
            ui.spinner();
            ui.label(RichText::new("Updating…").color(theme::TEXT_SECONDARY));
        } else if self.needs_sign_in.is_some() {
            if crate::theme::btn(ui, "Sign in to check for changes").on_hover_text("The server asked who you are").clicked() {
                acts.push(Do::SignIn);
            }
        } else if git.behind > 0 {
            if ui
                .add(
                    crate::theme::kit::Button::new(
                        RichText::new(format!("↓  Get the team's work ({} new)", git.behind)).strong().color(theme::BACKGROUND),
                    )
                    .fill(theme::WARNING),
                )
                .on_hover_text("Your teammates pushed commits you don't have yet. This pulls them")
                .clicked()
            {
                acts.push(Do::Pull);
            }
        } else if self.fetching.is_some() {
            ui.spinner();
            ui.label(RichText::new("Checking for changes…").small().color(theme::TEXT_MUTED));
        } else if !git.remote.is_empty() {
            if ui
                .add(crate::theme::kit::Button::new(RichText::new("✔ Up to date").small().color(theme::SUCCESS)).frame(false))
                .on_hover_text("Click to check again")
                .clicked()
            {
                acts.push(Do::Fetch);
            }
        }
    }

    pub fn ui(&self, ui: &mut egui::Ui, width: f32, hidden: &[String], name: &str, acts: &mut Vec<Do>) {
        if self.data.folder.as_os_str().is_empty() {
            return;
        }
        let data = &self.data;
        let people = team::load();
        if self.welcome.as_deref() == Some(data.folder.as_path()) {
            self.welcome_card(ui, width, name, acts);
            ui.add_space(10.0);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).size(crate::theme::text::HEADING).strong().color(theme::TEXT));
            crate::theme::kit::menu_button(ui, (RichText::new("Show").small(), crate::theme::kit::arrow()), |ui| {
                for (id, title) in WIDGETS.into_iter().filter(|w| widget_shown(w.0)) {
                    let mut on = !hidden.iter().any(|h| h == id);
                    if crate::ui::menu::check(ui, &mut on, &title).changed() {
                        let mut next = hidden.to_vec();
                        next.retain(|h| h != id);
                        if !on {
                            next.push(id.to_string());
                        }
                        acts.push(Do::Hidden(next));
                    }
                }
            })
            .response
            .on_hover_text("Choose which boxes show here");
        });
        ui.add_space(4.0);
        let open = |acts: &mut Vec<Do>, id: &str| {
            if let Some(m) = suite::module(id) {
                acts.push(Do::Open(m));
            }
        };
        let mut cards: Vec<(&str, Box<dyn FnOnce(&mut egui::Ui, &mut Vec<Do>) + '_>)> = vec![];
        if let Some(git) = &data.git {
            let people = people.clone();
            cards.push((
                "git",
                Box::new(move |ui, acts| {
                    // read_git only knows the folder is a repository; without git its details are empty.
                    if !crate::theme::git_missing(ui) {
                        return;
                    }
                    quiet(
                        ui,
                        &format!(
                            "{} · {}{}",
                            git.branch,
                            if git.dirty == 0 {
                                "nothing to commit".to_string()
                            } else {
                                format!("{} {} changed", git.dirty, if git.dirty == 1 { "file" } else { "files" })
                            },
                            if git.ahead > 0 { format!(" · {} to push", git.ahead) } else { String::new() }
                        ),
                    );
                    for c in git.commits.iter().take(4) {
                        let (who, tint) = name_of(&people, &c.who, &c.email).unwrap_or((c.who.clone(), theme::INFO));
                        let side = format!("{who} · {}", since(c.at));
                        if row(ui, tint, &c.summary, &side).on_hover_text(format!("{}\nby {}", c.summary, c.who)).clicked() {
                            open(acts, "projects");
                        }
                    }
                    if git.commits.is_empty() {
                        quiet(ui, "No commits yet");
                    }
                    if crate::theme::btn(ui, "Open Git Tracker").clicked() {
                        open(acts, "projects");
                    }
                }),
            ));
        }
        let tasks_team = people.clone();
        cards.push((
            "tasks",
            Box::new(move |ui, acts| {
                let people = &tasks_team;
                let cards = data.tasks.iter().filter(|t| t.line == 0).take(5);
                let todos = data.tasks.iter().filter(|t| t.line > 0).take(5);
                for t in cards.chain(todos) {
                    let owner = name_of(people, &t.who, "");
                    let place = if t.due.is_empty() { t.column.clone() } else { t.due.clone() };
                    let side = match &owner {
                        Some((n, _)) => format!("{n} · {place}"),
                        None if !t.who.trim().is_empty() => format!("{} · {place}", t.who.trim()),
                        None => place,
                    };
                    let tint = owner.map_or(if t.state >= 2 { theme::ACCENT } else { theme::DECORATION }, |o| o.1);
                    if row(ui, tint, &t.title, &side).clicked() {
                        if t.line > 0 {
                            acts.push(Do::OpenCode(t.file.clone(), t.line));
                        } else if let Some(m) = suite::module("board") {
                            acts.push(Do::OpenFile(m, t.file.clone()));
                        }
                    }
                }
                if data.tasks.is_empty() {
                    quiet(ui, "No open tasks");
                    if crate::theme::btn(ui, "Open Board").clicked() {
                        open(acts, "board");
                    }
                } else if data.tasks.len() > 5 {
                    quiet(ui, &format!("and {} more", data.tasks.len() - 5));
                }
            }),
        ));
        if people.members.len() > 1 {
            let team_now = people.clone();
            cards.push((
                "team",
                Box::new(move |ui, acts| {
                    for m in team_now.members.iter().filter(|m| !m.name.trim().is_empty()).take(8) {
                        let solo = team::Team { members: vec![m.clone()], me: m.name.clone() };
                        let open_cards = data.tasks.iter().filter(|t| mine(&solo, &t.who, "")).count();
                        let commits = data.git.as_ref().map_or(0, |g| g.commits.iter().filter(|c| mine(&solo, &c.who, &c.email)).count());
                        let name = if m.name == team_now.me { format!("{} (you)", m.name) } else { m.name.clone() };
                        let side = format!("{open_cards} open · {commits} commit{}", if commits == 1 { "" } else { "s" });
                        if row(ui, egui::Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]), &name, &side)
                            .on_hover_text(if m.role.is_empty() { "Open Team".to_string() } else { format!("{}. Open Team", m.role) })
                            .clicked()
                        {
                            open(acts, "team");
                        }
                    }
                }),
            ));
        }
        let who = people.clone();
        cards.push((
            "mine",
            Box::new(move |ui, acts| {
                let Some(me) = who.mine() else {
                    quiet(ui, "Who are you? Your commits and cards will carry your name.");
                    ui.horizontal_wrapped(|ui| {
                        for m in who.members.iter().filter(|m| !m.name.trim().is_empty()).take(6) {
                            if crate::theme::btn_any(ui, format!("I'm {}", m.name)).clicked() {
                                let mut picked = who.clone();
                                picked.me = m.name.clone();
                                if let Err(e) = team::set_identity(picked.mine()).and_then(|_| team::store(&picked)) {
                                    crate::modules::notify(crate::modules::Level::Error, format!("{e:#}"));
                                }
                            }
                        }
                        if crate::theme::btn(ui, "Someone else…").clicked() {
                            open(acts, "team");
                        }
                    });
                    return;
                };
                quiet(ui, &format!("You are {}", me.name));
                let cards: Vec<&Task> = data.tasks.iter().filter(|t| mine(&who, &t.who, "")).collect();
                for t in cards.iter().take(4) {
                    if row(ui, theme::ACCENT, &t.title, &t.column).clicked() {
                        if t.line > 0 {
                            acts.push(Do::OpenCode(t.file.clone(), t.line));
                        } else if let Some(m) = suite::module("board") {
                            acts.push(Do::OpenFile(m, t.file.clone()));
                        }
                    }
                }
                if cards.is_empty() {
                    quiet(ui, "No open cards with your name");
                }
                if let Some(git) = &data.git {
                    let done = git.commits.iter().filter(|c| mine(&who, &c.who, &c.email)).count();
                    quiet(ui, &crate::util::text::pl(format!("{done} of the last {} commit(s) are yours", git.commits.len())));
                }
            }),
        ));
        if !data.bugs.is_empty() {
            cards.push((
                "bugs",
                Box::new(|ui, acts| {
                    for (title, severity, file) in data.bugs.iter().take(5) {
                        let tint = match severity {
                            3 => theme::DANGER,
                            2 => theme::WARNING,
                            _ => theme::TEXT_MUTED,
                        };
                        if row(ui, tint, title, ["Low", "Normal", "High", "Blocker"][(*severity).min(3) as usize]).clicked()
                            && let Some(m) = suite::module("playtest")
                        {
                            acts.push(Do::OpenFile(m, file.clone()));
                        }
                    }
                    quiet(ui, &format!("{} open", data.bugs.len()));
                }),
            ));
        }
        if let Some((title, end)) = &data.jam_end {
            cards.push((
                "jam",
                Box::new(move |ui, acts| {
                    let left = end - now();
                    ui.label(
                        RichText::new(if left <= 0 {
                            "Over".to_string()
                        } else if left > 172_800 {
                            format!("{} days left", left / 86_400)
                        } else {
                            format!("{} hours left", left / 3600)
                        })
                        .size(crate::theme::text::TITLE)
                        .color(if left < 86_400 { theme::WARNING } else { theme::TEXT }),
                    );
                    quiet(ui, title);
                    if crate::suite::reachable("jams") && crate::theme::btn(ui, "Open Jams").clicked() {
                        open(acts, "jams");
                    }
                }),
            ));
        }
        cards.retain(|c| !hidden.iter().any(|h| h == c.0) && widget_shown(c.0));
        cards.sort_by_key(|c| WIDGETS.iter().position(|w| w.0 == c.0));
        let columns = ((width / 300.0).floor() as usize).clamp(1, 4);
        let each = (width - 10.0 * (columns as f32 - 1.0)) / columns as f32;
        let mut queue = cards.into_iter().peekable();
        while queue.peek().is_some() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for _ in 0..columns {
                    let Some((id, body)) = queue.next() else { break };
                    ui.allocate_ui_with_layout(vec2(each, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        theme::card().show(ui, |ui| {
                            ui.set_width(each - 24.0);
                            ui.set_min_height(120.0);
                            ui.label(
                                RichText::new(WIDGETS.iter().find(|w| w.0 == id).map_or("", |w| w.1))
                                    .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                    .color(theme::TEXT),
                            );
                            ui.add_space(2.0);
                            body(ui, acts);
                        });
                    });
                }
            });
            ui.add_space(10.0);
        }
    }

    /// The side column with no project open: what "No project" means, and the ways into a project.
    pub fn no_project(ui: &mut egui::Ui, width: f32, ws: &workspace::Workspace, acts: &mut Vec<Do>) {
        ui.label(RichText::new("No project").size(crate::theme::text::HEADING).strong().color(theme::TEXT));
        quiet(ui, "For quick one-off work. New files go into the general Kiln folder.");
        ui.add_space(8.0);
        theme::card().show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.label(RichText::new("Projects").font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT));
            ui.add_space(2.0);
            // No cap: the column scrolls, and a "more in the menu" line would only point elsewhere.
            let list = ws.listed();
            for p in &list {
                if row(ui, workspace::rgb(p.colour), &p.about.name, if p.pinned { "📌" } else { "" })
                    .on_hover_text(format!("Open {}", p.folder.display()))
                    .clicked()
                {
                    acts.push(Do::Project(workspace::Ask::Switch(Some(p.folder.clone()))));
                }
            }
            if list.is_empty() {
                quiet(ui, "No projects yet");
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "New project").on_hover_text("Starts an empty project in the default folder").clicked() {
                    acts.push(Do::Project(workspace::Ask::New));
                }
                if crate::theme::btn(ui, "Open folder").on_hover_text("Makes a folder of work you already have a project").clicked() {
                    acts.push(Do::Project(workspace::Ask::AddFolder));
                }
            });
        });
    }

    fn welcome_card(&self, ui: &mut egui::Ui, width: f32, name: &str, acts: &mut Vec<Do>) {
        let data = &self.data;
        egui::Frame::new()
            .fill(theme::DOCK)
            .stroke(egui::Stroke::new(1.5, theme::ACCENT))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(width - 30.0);
                ui.label(
                    RichText::new(format!("✔ {name} is in Kiln. What next?")).size(crate::theme::text::HEADING).strong().color(theme::TEXT),
                );
                let found = match &data.game {
                    Some((_, scenes, scripts)) => crate::util::text::pl(format!(
                        "It is a game with {scenes} scene(s) and {scripts} script(s). Forge is loaded in the tabs above."
                    )),
                    None => {
                        crate::util::text::pl(format!("It has {} file(s) Kiln can open.", data.files.values().map(|f| f.0).sum::<usize>()))
                    }
                };
                ui.add(egui::Label::new(RichText::new(found).color(theme::TEXT_SECONDARY)).wrap());
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if data.game.is_some()
                        && theme::primary_button(ui, "play", "Open the game in Forge", "See scenes, scripts and press Play").clicked()
                        && let Some(m) = suite::module("engine")
                    {
                        acts.push(Do::Open(m));
                    }
                    if crate::theme::btn(ui, "Plan the work on Board").clicked()
                        && let Some(m) = suite::module("board")
                    {
                        acts.push(Do::Open(m));
                    }
                    if data.git.is_some()
                        && crate::theme::btn(ui, "See its history").clicked()
                        && let Some(m) = suite::module("projects")
                    {
                        acts.push(Do::Open(m));
                    }
                    if ui
                        .add(egui::Label::new(RichText::new("Got it").color(theme::TEXT_SECONDARY).underline()).sense(egui::Sense::click()))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Hide this card")
                        .clicked()
                    {
                        acts.push(Do::CloseWelcome);
                    }
                });
            });
    }
}

fn quiet(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().color(theme::TEXT_MUTED)).wrap());
}
fn name_of(team: &team::Team, text: &str, email: &str) -> Option<(String, egui::Color32)> {
    let m = team.who(email).or_else(|| team.who(text))?;
    let name = if m.name == team.me { "you".to_string() } else { m.name.split_whitespace().next().unwrap_or(&m.name).to_string() };
    Some((name, egui::Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2])))
}

fn row(ui: &mut egui::Ui, tint: egui::Color32, title: &str, side: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title} {side}")));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 4.0, theme::CONTROL);
    }
    p.rect_filled(egui::Rect::from_min_size(rect.min + vec2(2.0, 5.0), vec2(3.0, 12.0)), 1.0, tint);
    let side_font = egui::FontId::proportional(crate::theme::text::SMALL);
    let side_text = theme::elide(p, side, &side_font, rect.width() * 0.4, false);
    let side_width = p.layout_no_wrap(side_text.clone(), side_font.clone(), theme::TEXT_MUTED).size().x;
    theme::text_fit(
        p,
        rect.left_center() + vec2(11.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(crate::theme::text::BODY),
        theme::TEXT,
        (rect.width() - side_width - 26.0).max(20.0),
        false,
    );
    p.text(rect.right_center() - vec2(5.0, 0.0), egui::Align2::RIGHT_CENTER, side_text, side_font, theme::TEXT_MUTED);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
#[path = "../../tests/unit/app/overview/tests.rs"]
mod tests;
