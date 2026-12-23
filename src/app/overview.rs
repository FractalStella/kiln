use crate::{
    modules::{
        Level,
        git::tabs::projects::{core, net},
        notify,
    },
    suite, team, theme, workspace,
};
use eframe::egui::{self, RichText};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Instant,
};

// The kinds of To do card, each of which can be switched off.
pub const WIDGETS: [(&str, &str); 5] =
    [("jam", "Jam deadline"), ("mine", "Choose your name"), ("tasks", "Cards and TODOs"), ("git", "Commits"), ("bugs", "Playtest bugs")];

/// The kinds that belong to one module go with it when it is hidden.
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

/// One To do card on Home.
pub struct Item {
    pub icon: &'static str,
    pub title: String,
    pub sub: String,
    pub urgent: bool,
    pub go: Do,
}

pub enum Do {
    SignIn,
    Open(&'static suite::Module),
    OpenFile(&'static suite::Module, PathBuf),
    Pull,
    Fetch,
    CloseWelcome,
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
    if n == 1 { "1 file".into() } else { format!("{n} files") }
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

    /// The project's To do cards, most urgent first. `hidden` holds the kinds switched off under Show.
    pub fn todo(&self, people: &team::Team, hidden: &[String], now: i64) -> Vec<Item> {
        let data = &self.data;
        let shows = |id: &str| widget_shown(id) && !hidden.iter().any(|h| h == id);
        let today = now.div_euclid(86_400);
        // (rank, card): the lower rank goes first; equal ranks keep their order.
        let mut out: Vec<(i64, Item)> = vec![];
        let mut add = |rank: i64, icon: &'static str, title: String, sub: String, urgent: bool, go: Do| {
            out.push((rank, Item { icon, title, sub, urgent, go }));
        };
        let module = |id: &str| suite::module(id).map(Do::Open);
        if shows("git")
            && let Some(git) = &data.git
        {
            let commits = |n: usize| if n == 1 { "1 commit".to_string() } else { format!("{n} commits") };
            if git.conflicts > 0
                && let Some(go) = module("projects")
            {
                add(0, "git", format!("{} in conflict", files(git.conflicts)), git.branch.clone(), true, go);
            }
            if self.needs_sign_in.is_some() {
                add(1, "git", "Sign in to check for changes".into(), "The server asked who you are".into(), true, Do::SignIn);
            }
            if git.ahead > 0
                && let Some(go) = module("projects")
            {
                add(4_000_000, "export", format!("{} to push", commits(git.ahead)), git.branch.clone(), false, go);
            }
            if git.behind > 0 {
                add(4_000_001, "import", format!("{} to pull", commits(git.behind)), git.branch.clone(), false, Do::Pull);
            }
        }
        if shows("jam")
            && let Some((title, end)) = &data.jam_end
            && let Some(go) = module("jams")
        {
            let left = end - now;
            let sub = if left <= 0 {
                "Over".to_string()
            } else if left > 172_800 {
                format!("{} days left", left / 86_400)
            } else {
                format!("{} hours left", left / 3600)
            };
            add(if left < 86_400 { 2 } else { 4_000_002 }, "bolt", title.clone(), sub, left < 86_400, go);
        }
        if shows("mine")
            && people.mine().is_none()
            && people.members.len() > 1
            && let Some(go) = module("team")
        {
            add(3, "user", "Choose your name".into(), "So your commits and cards carry it".into(), false, go);
        }
        if shows("bugs")
            && let Some((_, severity, file)) = data.bugs.first()
            && let Some(m) = suite::module("playtest")
        {
            let n = data.bugs.len();
            let title = if n == 1 { "1 playtest bug".to_string() } else { format!("{n} playtest bugs") };
            add(5_000_000, "warning", title, "Open".into(), *severity >= 3, Do::OpenFile(m, file.clone()));
        }
        if shows("tasks") {
            for t in data.tasks.iter().take(40) {
                let due = crate::util::time::days(&t.due).map(|d| d - today);
                let (rank, mut sub, urgent) = match due {
                    // Dated cards: by day, the overdue first.
                    Some(d) if d < 0 => (1_000_000 + d, "Overdue".to_string(), true),
                    Some(0) => (1_000_000, "Due today".to_string(), true),
                    Some(1) => (1_000_001, "Due tomorrow".to_string(), false),
                    Some(d) => (1_000_000 + d.min(900_000), format!("Due {}", t.due), false),
                    None if t.line > 0 => (7_000_000, t.column.clone(), false),
                    None if mine(people, &t.who, "") => (5_500_000, t.column.clone(), false),
                    None => (6_000_000, t.column.clone(), false),
                };
                if let Some((who, _)) = name_of(people, &t.who, "") {
                    sub = format!("{sub} · {who}");
                }
                let go = if t.line > 0 {
                    Some(Do::OpenCode(t.file.clone(), t.line))
                } else {
                    suite::module("board").map(|m| Do::OpenFile(m, t.file.clone()))
                };
                if let Some(go) = go {
                    add(rank, if t.line > 0 { "text" } else { "grid" }, t.title.clone(), sub, urgent, go);
                }
            }
        }
        out.sort_by_key(|x| x.0);
        out.into_iter().map(|x| x.1).collect()
    }

    pub fn welcome_card(&self, ui: &mut egui::Ui, width: f32, name: &str, acts: &mut Vec<Do>) {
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
                    Some((_, scenes, scripts)) => {
                        format!("It is a game with {scenes} scenes and {scripts} scripts. Forge is loaded in the tabs above.")
                    }
                    None => format!("It has {} files Kiln can open.", data.files.values().map(|f| f.0).sum::<usize>()),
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

fn name_of(team: &team::Team, text: &str, email: &str) -> Option<(String, egui::Color32)> {
    let m = team.who(email).or_else(|| team.who(text))?;
    let name = if m.name == team.me { "you".to_string() } else { m.name.split_whitespace().next().unwrap_or(&m.name).to_string() };
    Some((name, egui::Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2])))
}

#[cfg(test)]
#[path = "../../tests/unit/app/overview/tests.rs"]
mod tests;
