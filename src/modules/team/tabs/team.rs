//! Team: the list of people in the middle, the chosen person at the right and, below, who can open the project.

mod docks;
mod free;
mod person;
mod table;

use crate::{
    modules::{
        Tab, TabCtx,
        git::tabs::projects::{net, remote},
    },
    team::{self, Member, Team},
    theme,
    ui::{dock::tree::Side, menu},
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

/// The search field in the bar: wide enough for a name, and never narrower than a few letters.
const FIND_W: f32 = 220.0;
const FIND_MIN: f32 = 100.0;
/// How long the cards and commits shown for people are good for.
const WORK_AGE: f64 = 20.0;

type Fetched = mpsc::Receiver<anyhow::Result<remote::People>>;

/// The project's cards and commits, read in the background.
#[derive(Default)]
struct Work {
    folder: Option<PathBuf>,
    asked: f64,
    slot: Arc<Mutex<Option<crate::overview::Data>>>,
    data: crate::overview::Data,
}

impl Work {
    fn refresh(&mut self, ctx: &egui::Context, folder: Option<&Path>) {
        let now = ctx.input(|i| i.time);
        if self.folder.as_deref() != folder {
            *self = Work { folder: folder.map(Path::to_path_buf), asked: f64::NEG_INFINITY, ..Default::default() };
        }
        if let Some(fresh) = self.slot.lock().ok().and_then(|mut s| s.take()) {
            self.data = fresh;
        }
        let Some(folder) = folder else { return };
        if now - self.asked > WORK_AGE {
            self.asked = now;
            let (slot, folder, ctx) = (self.slot.clone(), folder.to_path_buf(), ctx.clone());
            std::thread::spawn(move || {
                let made = crate::overview::gather(&folder, "");
                if let Ok(mut s) = slot.lock() {
                    *s = Some(made);
                }
                ctx.request_repaint();
            });
        }
    }
}

/// Said on everything that would change a list that cannot be read.
const BLOCKED: &str = "The team list could not be read. Repair or restore it first";

/// Why the list in `file` cannot be read, so that an empty one is never saved over it. None when there is none yet.
fn unreadable(file: &Path) -> Option<String> {
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice::<Team>(&bytes).err().map(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(e.to_string()),
    }
}

/// The people saved before there was a project: only a project can copy them in.
fn earlier_people() -> Vec<Member> {
    if crate::workspace::current_folder().is_some() { team::earlier_people() } else { Vec::new() }
}

/// "1 person", "4 people".
fn head_count(n: usize) -> String {
    if n == 1 { "1 person".into() } else { format!("{n} people") }
}

/// Whether anything was typed for a person being added: an untouched one is dropped.
fn typed(m: &Member) -> bool {
    [&m.name, &m.role, &m.email, &m.github, &m.notes].iter().any(|t| !t.trim().is_empty())
}

pub struct TeamTab {
    team: Team,
    /// The list as last read, so a change made elsewhere (Settings, Home) is taken over.
    seen: Team,
    sel: usize,
    /// A person being added, not in the list until something is typed.
    draft: Option<Member>,
    /// Which one is you: while a name is typed, two people can have the same one.
    you: Option<usize>,
    /// You, while your own name field is empty: the next letters typed there are still your name.
    nameless_me: Option<usize>,
    focus_name: bool,
    error: String,
    /// Why the list cannot be read, and so not be saved either.
    blocked: Option<String>,
    from: Option<PathBuf>,
    fetching: Option<Fetched>,
    /// Who can open the project on GitHub, once asked.
    access: Option<remote::People>,
    earlier: Vec<Member>,
    work: Work,
    /// What the search field holds.
    find: String,
    /// How many weeks Who is free is moved from this one.
    weeks_on: i64,
}

pub fn new() -> Box<dyn Tab> {
    Box::new(TeamTab::of(team::load()))
}

impl TeamTab {
    fn of(team: Team) -> TeamTab {
        TeamTab {
            seen: team.clone(),
            team,
            sel: 0,
            draft: None,
            you: None,
            nameless_me: None,
            focus_name: false,
            error: String::new(),
            blocked: team::source().as_deref().and_then(unreadable),
            from: team::source(),
            fetching: None,
            access: None,
            earlier: earlier_people(),
            work: Work::default(),
            find: String::new(),
            weeks_on: 0,
        }
    }

    fn reload(&mut self) {
        if self.blocked.is_some() {
            self.check_readable();
            if self.blocked.is_none() {
                // What was kept of it is the empty list from before.
                team::forget();
            }
        }
        let fresh = team::load();
        if self.from != team::source() {
            self.from = team::source();
            (self.sel, self.draft, self.access) = (0, None, None);
            // An answer about the last project must not land in this one.
            (self.nameless_me, self.fetching) = (None, None);
            self.check_readable();
            self.earlier = earlier_people();
            self.error.clear();
            self.team = fresh.clone();
            self.seen = fresh;
        } else if fresh != self.seen {
            self.team = fresh.clone();
            self.seen = fresh;
        }
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));
        self.you = self.me_at();
    }

    fn check_readable(&mut self) {
        self.blocked = self.from.as_deref().and_then(unreadable);
    }

    /// Where you are in the list.
    fn me_at(&self) -> Option<usize> {
        let is_me = |m: &Member| !m.name.trim().is_empty() && m.name == self.team.me;
        self.you.filter(|k| self.team.members.get(*k).is_some_and(is_me)).or_else(|| self.team.members.iter().position(is_me))
    }

    fn myself(&self) -> Option<&Member> {
        self.me_at().map(|k| &self.team.members[k])
    }

    /// Saves the list, and also who you are on this computer when that is not `was` any more: commits carry it.
    fn save(&mut self, was: Option<&Member>) {
        self.check_readable();
        if self.blocked.is_some() {
            return;
        }
        // While your name field is empty you are still who you were.
        let changed = self.nameless_me.is_none() && self.myself() != was;
        let kept = if changed { team::set_identity(self.myself()) } else { Ok(()) };
        self.error = kept.and_then(|_| team::store(&self.team)).err().map(|e| format!("{e:#}")).unwrap_or_default();
    }

    /// The project's name on GitHub, as it was last read with the commits.
    fn slug(&self) -> Option<String> {
        self.work.data.git.as_ref().and_then(|g| net::github_slug(&g.remote))
    }

    /// Whether the search shows this person.
    fn found(&self, m: &Member) -> bool {
        let needle = self.find.trim().to_lowercase();
        needle.is_empty() || [&m.name, &m.role, &m.email, &m.github].iter().any(|t| t.to_lowercase().contains(&needle))
    }

    /// The person the right panel is about.
    fn shown_person(&self) -> Option<&Member> {
        self.draft.as_ref().or_else(|| self.team.members.get(self.sel))
    }

    /// Puts a person being added into the list, or drops one with nothing typed.
    fn settle_draft(&mut self) {
        if let Some(m) = self.draft.take()
            && typed(&m)
        {
            self.team.members.push(m);
        }
    }

    fn choose(&mut self, at: usize) {
        self.settle_draft();
        self.nameless_me = None;
        self.sel = at;
    }

    fn add_person(&mut self) {
        if self.draft.as_ref().is_none_or(typed) {
            self.settle_draft();
            let colour = team::COLOURS[self.team.members.len() % team::COLOURS.len()];
            self.draft = Some(Member { colour, ..Default::default() });
        }
        self.focus_name = true;
    }

    /// A person joins the list once anything is typed for them, so it is saved as it is typed.
    fn keep_typed_draft(&mut self) {
        if self.draft.as_ref().is_some_and(typed) {
            self.settle_draft();
            self.sel = self.team.members.len() - 1;
        }
    }

    fn remove_shown(&mut self) {
        if self.draft.take().is_some() || self.sel >= self.team.members.len() {
            return;
        }
        crate::modules::notify(crate::modules::Level::Info, "Removed from the team. Ctrl+Z brings them back");
        if self.me_at() == Some(self.sel) {
            self.claim(String::new());
        }
        self.team.members.remove(self.sel);
        (self.you, self.nameless_me) = (None, None);
        self.sel = self.sel.saturating_sub(1);
    }

    /// Keeps you marked as you while your own name changes (`you`: it is yours). An empty name changes nothing yet: it is
    /// nobody's, and a new person typed in must not become you.
    fn follow_rename(&mut self, you: bool, name: String) {
        let you = you || self.nameless_me == Some(self.sel);
        self.nameless_me = (you && name.trim().is_empty()).then_some(self.sel);
        if you && !name.trim().is_empty() {
            (self.you, self.team.me) = (Some(self.sel), name);
        }
    }

    /// The person on screen is you on this computer; "" for nobody.
    fn claim(&mut self, name: String) {
        (self.you, self.nameless_me) = (Some(self.sel), None);
        self.team.me = name;
    }

    /// Asks GitHub who can open the project, signing in first if needed.
    fn ask_github(&mut self, ctx: &egui::Context) {
        let Some(slug) = self.slug() else { return };
        let token = net::load().token;
        if token.is_empty() {
            crate::github_login::ask_then("Sign in to add your GitHub collaborators.", "team_people");
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.fetching = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(remote::project_people(&token, &slug));
            ctx.request_repaint();
        });
    }

    fn poll_github(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.fetching else { return };
        match rx.try_recv() {
            Ok(done) => {
                self.fetching = None;
                match done {
                    Ok(people) => {
                        self.error.clear();
                        self.access = Some(people);
                    }
                    Err(e) => {
                        if !crate::github_login::ask_if_auth(&format!("{e:#}")) {
                            self.error = format!("{e:#}");
                        }
                    }
                }
            }
            Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(250)),
        }
    }
}

impl TeamTab {
    /// The bar, the panels and the table of people.
    fn page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let title = match self.shown_person() {
            Some(m) if !m.name.trim().is_empty() => m.name.clone(),
            Some(_) => "New person".to_string(),
            None => "Person".to_string(),
        };
        let panels = docks::panels(&title);
        let host = docks::host(&panels);
        let (mut add, readable) = (false, self.blocked.is_none());
        let count = head_count(self.team.members.len());
        let free = self.cards_read().then(|| {
            let today = free::today();
            format!("{} free today, {}", self.free_today(today), crate::ui::date::long(today))
        });
        let mut find = std::mem::take(&mut self.find);
        theme::module_bar(
            ui,
            "team",
            |ui| {
                ui.label(egui::RichText::new(count).color(theme::TEXT_SECONDARY));
                if let Some(free) = free {
                    ui.label(egui::RichText::new(free).color(theme::TEXT_MUTED));
                }
            },
            |ui| {
                let button = |ui: &mut egui::Ui| theme::primary_button(ui, "plus", "Add person", "Add a teammate");
                add = theme::enabled_group(ui, readable, BLOCKED, button).inner.clicked();
                menu::named(ui, "docks", "Show", |ui| {
                    host.show_rows(ui, docks::default_tree, docks::home, |_| "");
                    ui.separator();
                    host.reset_row(ui, docks::default_tree);
                });
                let wide = ui.available_width().min(FIND_W).max(FIND_MIN);
                let field = theme::kit::TextEdit::search(&mut find, "Find a person").id(egui::Id::unique("team_find"));
                ui.add(field.desired_width(wide));
            },
        );
        self.find = find;
        if add {
            self.add_person();
            host.bring(&ctx, docks::default_tree, docks::PERSON, |t| docks::home(t, docks::PERSON));
        }
        self.status_bar(ui);

        host.adopt(&ctx, docks::default_tree, docks::WHO, |t| docks::home(t, docks::WHO));
        let tree = host.load(&ctx, docks::default_tree);
        let away = Side::ALL.map(|s| tree.edge(s).is_some_and(|n| n.names().iter().all(|p| !self.relevant(p))));
        let hidden = crate::ui::dock::adaptive::tab_hides(&ctx);
        host.show(ui, docks::default_tree, hidden, &mut docks::Panels { tab: self, away });
        self.keep_typed_draft();

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK)).show(ui, |ui| self.table(ui));
    }
}

impl Tab for TeamTab {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        vec![("team.json".to_string(), serde_json::to_vec(&self.team).unwrap_or_default())]
    }
    fn undo_restore(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if self.blocked.is_some() {
            return;
        }
        let Some(team) = e.get("team.json").and_then(|b| serde_json::from_slice::<Team>(b).ok()) else { return };
        let was = self.myself().cloned();
        self.team = team;
        (self.draft, self.you, self.nameless_me) = (None, None, None);
        self.sel = self.sel.min(self.team.members.len().saturating_sub(1));
        self.save(was.as_ref());
    }
    fn id(&self) -> &'static str {
        "team"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.reload();
        let project = crate::workspace::current_folder();
        self.work.refresh(&ctx, project.as_deref());
        self.poll_github(&ctx);
        if crate::github_login::ready("team_people") {
            self.ask_github(&ctx);
        }
        let (before, was) = (self.team.clone(), self.myself().cloned());
        let (delete, rename) = if self.blocked.is_none() { theme::list_keys(&ctx) } else { (false, false) };
        if delete {
            self.remove_shown();
        }
        if rename {
            self.focus_name = true;
        }
        self.page(ui);
        if self.team != before {
            self.save(was.as_ref());
        }
    }
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/team/tabs/team/tests.rs"]
mod tests;
