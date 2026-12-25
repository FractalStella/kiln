pub mod popups;

use crate::csharp::server::{self, Asked, FileEdits, Reply, Server, Spot, Suggestion};
use crate::gdscript::Diag;
use crate::lang::servers;
use crate::ui::code::text::{char_idx, hash_of, ide_word, in_string_or_comment, line_col, word_start};
use crate::ui::code::widget::{Lang, lang_of};
use crate::ui::tip::Tip;
use eframe::egui::{self, Color32};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const SHOWN: usize = 60;
/// How long a save waits for the text to be formatted first.
const FORMAT_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Info,
    Warn,
    Success,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Format,
    Refactor,
    Extra,
}

#[derive(Clone, Debug)]
pub struct Cur {
    pub path: PathBuf,
    pub text: String,
    pub cursor: usize,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub file: PathBuf,
    pub line: usize,
    pub col: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Peek {
    pub file: PathBuf,
    pub line: usize,
    pub first: usize,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Picker {
    pub project: bool,
    pub query: String,
    pub sel: usize,
    pub asked: Option<String>,
}

pub trait Host {
    fn root(&self) -> Option<PathBuf>;
    fn current(&self) -> Option<Cur>;
    fn text_of(&self, file: &Path) -> Option<String>;
    fn set_text(&mut self, file: &Path, text: String, why: Change);
    /// The file cannot be edited: a change to several files leaves it out and says so.
    fn locked(&self, _file: &Path) -> Option<String> {
        None
    }
    fn set_caret(&mut self, file: &Path, at: usize);
    fn set_diags(&mut self, file: &Path, diags: Vec<Diag>);
    fn tokens_hash(&self, file: &Path) -> u64;
    fn set_tokens(&mut self, file: &Path, hash: u64, spans: Vec<(usize, usize, Color32)>);
    fn open_at(&mut self, file: &Path, line: usize, col: usize);
    fn goto_here(&mut self, line: usize);
    fn places(&mut self, title: String, rows: Vec<Place>);
    fn say(&mut self, level: Level, msg: String);
    fn show_completion(&mut self, file: &Path, start: usize, typed: &str, items: Vec<Suggestion>);
    fn hide_completion(&mut self);
    fn save(&mut self, file: &Path) -> anyhow::Result<()>;
    fn csharp_setup(&self) -> Option<crate::csharp::Setup>;
    fn csharp_project(&self) -> Option<PathBuf>;
    fn handles(&self, path: &Path) -> bool {
        Ide::key_of(path).is_some()
    }
    fn tab_size(&self) -> u32 {
        4
    }
    /// A file that is not open was changed on the disk: keep the `old` text where the user can get it back.
    fn written(&mut self, file: &Path, old: &str, new: &str);
    fn jumped(&mut self) {}
    fn symbols_here(&self) -> Vec<(String, usize)> {
        Vec::new()
    }
    fn fallback(&mut self, _index: usize, _tell: bool) -> bool {
        false
    }
    /// Shows a page of the reference: `godot:Node2D.position` or `ember:tween`.
    fn open_page(&mut self, _page: &str) {}
    fn openable(&self, file: &Path) -> bool {
        file.is_file()
    }
}

pub trait Checker {
    fn check(&mut self, path: &Path, text: &str) -> Vec<Diag>;
}

pub struct ServerChecker<'a>(pub &'a Ide);

impl Checker for ServerChecker<'_> {
    fn check(&mut self, path: &Path, _text: &str) -> Vec<Diag> {
        let key = Ide::key_of(path);
        key.and_then(|k| self.0.servers.get(&k)).map(|s| diags_of(s.marks(path))).unwrap_or_default()
    }
}

pub fn run_check(host: &mut dyn Host, checker: &mut dyn Checker, path: &Path, text: &str) {
    let diags = checker.check(path, text);
    host.set_diags(path, diags);
}

#[derive(Default)]
pub struct Ide {
    pub servers: HashMap<String, Server>,
    pub actions: Option<(PathBuf, Vec<serde_json::Value>, Asked)>,
    pub rename: Option<String>,
    /// The file to save once it is formatted, and since when it waits.
    pub save_after_format: Option<(PathBuf, Instant)>,
    pub peek: Option<Peek>,
    pub peek_wanted: bool,
    pub def_word: String,
    pub picker: Option<Picker>,
    pub project_syms: Vec<(String, String, Spot)>,
    pub rename_preview: Option<(FileEdits, Asked)>,
    root: Option<PathBuf>,
    tried: HashMap<String, Instant>,
    pool: Option<(PathBuf, usize, Vec<Suggestion>)>,
    hover: Option<((u64, usize), Option<Tip>)>,
    hover_asked: Option<(u64, usize)>,
    signature: Option<(PathBuf, String)>,
    sig_asked: Option<(PathBuf, u64, usize)>,
    tok_due: Option<(u64, Instant)>,
    tok_asked: Option<u64>,
}

pub fn modern_reason(code: &str) -> Option<&'static str> {
    Some(match code {
        "IDE0090" => "Newer C# can write this shorter: new()",
        "IDE0161" => "Newer C# can drop the namespace braces",
        "IDE0290" => "Newer C# can use a primary constructor here",
        "IDE0028" | "IDE0300" | "IDE0301" | "IDE0302" | "IDE0303" | "IDE0304" | "IDE0305" => "Newer C# can write this list as [ ... ]",
        "IDE0063" => "Newer C# can use a using line without braces",
        "IDE0066" => "Newer C# can make this a switch expression",
        "IDE0019" | "IDE0020" | "IDE0078" => "Newer C# can check this with a pattern",
        "IDE0057" => "Newer C# can slice with a range like [1..]",
        "IDE0074" => "This can use a compound assignment like +=",
        "IDE0270" => "This null check can be written with ??",
        _ => return None,
    })
}

pub fn diag_of(m: &server::Mark) -> Diag {
    Diag {
        line: m.line,
        col: m.col,
        end: if m.end_line == m.line { m.end.max(m.col + 1) } else { m.col + 1 },
        msg: match (m.code.as_str(), modern_reason(&m.code)) {
            (_, Some(reason)) => format!("{reason} ({})", m.code),
            // Its codes are names for `// ignore: name`, and the quick fix writes that.
            ("", None) => m.message.clone(),
            _ if m.raw["source"] == crate::lang::dot_ember::EXT => m.message.clone(),
            (code, None) => format!("{code}: {}", m.message),
        },
        warn: m.severity > 1,
        code: None,
        faded: m.faded,
    }
}

/// What to draw for these marks: a hint shows only when it is pointed at.
pub fn diags_of(marks: &[server::Mark]) -> Vec<Diag> {
    marks.iter().filter(|m| m.severity <= 3 || m.faded).map(diag_of).collect()
}

pub fn place_rows(host: &dyn Host, spots: &[Spot]) -> Vec<Place> {
    spots
        .iter()
        .map(|s| {
            let text = host.text_of(&s.file).or_else(|| std::fs::read_to_string(&s.file).ok()).unwrap_or_default();
            let line = text.split('\n').nth(s.line as usize).unwrap_or("").trim().to_string();
            Place { file: s.file.clone(), line: s.line as usize, col: s.col as usize, text: line }
        })
        .collect()
}

pub fn peek_of(text: &str, file: &Path, line: usize) -> Peek {
    let first = line.saturating_sub(3);
    Peek { file: file.to_path_buf(), line, first, lines: text.lines().skip(first).take(14).map(|l| l.to_string()).collect() }
}

pub fn fit_list(list: Vec<Suggestion>, typed: &str) -> Option<Vec<Suggestion>> {
    if list.is_empty() || (list.len() == 1 && list[0].insert == typed) { None } else { Some(list) }
}

pub fn call_depth(before: &str) -> i32 {
    before.chars().fold(0i32, |n, c| match c {
        '(' => n + 1,
        ')' => n - 1,
        _ => n,
    })
}

impl Ide {
    pub fn key_of(path: &Path) -> Option<String> {
        if lang_of(path) == Lang::Cs {
            return Some("csharp".into());
        }
        servers::spec_for(path).map(|s| s.key.to_string())
    }

    /// The marks of files that no editor has open.
    pub fn marks_elsewhere(&self) -> impl Iterator<Item = (&PathBuf, &Vec<server::Mark>)> {
        self.servers.values().flat_map(|s| s.marks_elsewhere())
    }

    pub fn reset(&mut self) {
        self.servers.clear();
        self.tried.clear();
        self.root = None;
        self.pool = None;
        self.actions = None;
        self.signature = None;
        self.hover = None;
        self.peek = None;
        self.picker = None;
        self.project_syms.clear();
        self.rename_preview = None;
    }

    fn here(&self, host: &dyn Host) -> Option<Cur> {
        host.current().filter(|c| host.handles(&c.path))
    }

    pub fn active(&self, host: &dyn Host) -> bool {
        self.here(host).is_some()
    }

    pub fn server_mut(&mut self, path: &Path) -> Option<&mut Server> {
        let key = Ide::key_of(path)?;
        self.servers.get_mut(&key)
    }

    pub fn ready(&mut self, path: &Path) -> Option<&mut Server> {
        self.server_mut(path).filter(|s| s.ready())
    }

    pub fn server(&mut self, ctx: &egui::Context, host: &dyn Host, path: &Path) -> Option<&mut Server> {
        let root = host.root()?;
        if self.root.as_ref() != Some(&root) {
            self.root = Some(root.clone());
            self.servers.clear();
            self.tried.clear();
        }
        let key = Ide::key_of(path)?;
        let retry = self.tried.get(&key).is_none_or(|t| t.elapsed() > Duration::from_secs(3));
        if !self.servers.contains_key(&key) && retry {
            self.tried.insert(key.clone(), Instant::now());
            let wake = ctx.clone();
            if key == "csharp" {
                if let (Some(setup), Some(project)) = (host.csharp_setup(), host.csharp_project()) {
                    if setup.dotnet_binary().is_file() && setup.language_server().is_file() {
                        self.servers.insert(key.clone(), Server::start(setup, root, project, move || wake.request_repaint()));
                    }
                }
            } else if let Some(spec) = servers::spec_for(path) {
                // Never downloaded unasked: Settings, Extra tools has the button.
                if let Some(bin) = servers::find(spec) {
                    let args = spec.args.iter().map(|a| a.to_string()).collect();
                    let language = servers::language_id(spec, path);
                    let mut server = Server::start_generic(bin, args, root, language, spec.name, move || wake.request_repaint());
                    server.whole_project = spec.whole_project;
                    self.servers.insert(key.clone(), server);
                }
            }
        }
        self.servers.get_mut(&key)
    }

    pub fn status(&self, host: &dyn Host, path: &Path) -> Option<String> {
        let key = Ide::key_of(path)?;
        if let Some(s) = self.servers.get(&key) {
            return Some(s.status());
        }
        if key == "csharp" {
            return Some(if host.csharp_project().is_none() {
                "C#: no .csproj in this folder".into()
            } else if host.csharp_setup().is_none() {
                "C#: not installed. Settings, under Extra tools, can add it".into()
            } else {
                "C#: waiting".into()
            });
        }
        let spec = servers::spec_for(path)?;
        Some(if servers::installing(spec) {
            format!("{}: getting the language server", spec.name)
        } else if spec.download.is_some() {
            format!("{}: not installed. Settings, under Extra tools, can add it", spec.name)
        } else {
            format!("{}: no language server ({})", spec.name, spec.install)
        })
    }

    pub fn status_here(&self, host: &dyn Host) -> Option<String> {
        let c = self.here(host)?;
        self.status(host, &c.path)
    }

    fn ready_say(&mut self, host: &mut dyn Host, path: &Path) -> Option<&mut Server> {
        if self.ready(path).is_none() {
            let note = self.status(host, path).unwrap_or_else(|| "There is no language support for this kind of file".to_string());
            host.say(Level::Info, note);
            return None;
        }
        self.ready(path)
    }

    fn at_cursor(&mut self, host: &mut dyn Host, f: impl FnOnce(&mut Server, &Cur, usize, usize, &str)) {
        let Some(c) = self.here(host) else { return };
        let (line, col) = line_col(&c.text, c.cursor);
        let word = ide_word(&c.text, c.cursor);
        if let Some(s) = self.ready_say(host, &c.path) {
            // An answer may change other open files too.
            s.sync_all(|f| host.text_of(f));
            s.sync(&c.path, &c.text);
            f(s, &c, line, col, &word);
        }
    }

    /// Saves the file that waits for its formatting, formatted or not.
    fn save_waiting(&mut self, host: &mut dyn Host, file: &Path) {
        if self.save_after_format.take_if(|(waiting, _)| waiting == file).is_some()
            && let Err(e) = host.save(file)
        {
            host.say(Level::Error, format!("Could not save: {e}"));
        }
    }

    /// Saves the file that waits when its formatting takes too long or the server is gone.
    fn save_overdue(&mut self, host: &mut dyn Host) {
        let Some((file, since)) = self.save_after_format.clone() else { return };
        if since.elapsed() < FORMAT_WAIT && self.ready(&file).is_some() {
            return;
        }
        if let Some(s) = self.server_mut(&file) {
            s.forget_format();
        }
        self.save_waiting(host, &file);
        host.say(Level::Warn, "Saved without formatting: the language server did not answer".into());
    }

    pub fn pump(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        self.save_overdue(host);
        let cur = self.here(host);
        let current = cur.as_ref().and_then(|c| Ide::key_of(&c.path));
        let mut stray: Vec<Reply> = Vec::new();
        for (k, s) in self.servers.iter_mut() {
            if Some(k) != current.as_ref() {
                stray.extend(
                    s.poll().into_iter().filter(|r| !matches!(r, Reply::Completion { .. } | Reply::Hover { .. } | Reply::Signature { .. })),
                );
            }
        }
        for r in stray {
            self.reply(ctx, host, r);
        }
        let Some(Cur { path, text, .. }) = cur else { return };
        let h = hash_of(&text);
        let due = match self.tok_due {
            Some((old, at)) if old == h => at.elapsed() > Duration::from_millis(400),
            _ => {
                self.tok_due = Some((h, Instant::now()));
                false
            }
        };
        let ready = self.server_mut(&path).is_some_and(|s| s.ready());
        let ask_tokens = ready && due && host.tokens_hash(&path) != h && self.tok_asked != Some(h);
        if ask_tokens {
            self.tok_asked = Some(h);
        }
        self.refresh(ctx, host, &path, &text, ask_tokens);
    }

    fn refresh(&mut self, ctx: &egui::Context, host: &mut dyn Host, path: &Path, text: &str, tokens: bool) {
        let Some(server) = self.server(ctx, host, path) else { return };
        server.sync(path, text);
        if tokens {
            server.semantic_tokens(path, hash_of(text));
        }
        let replies = server.poll();
        // A change in one file can bring or solve a mistake in another that is open too.
        let mut fresh = std::mem::take(&mut server.fresh_marks);
        let any_fresh = !fresh.is_empty();
        fresh.retain(|file| file != path);
        fresh.push(path.to_path_buf());
        let diags: Vec<_> = fresh.into_iter().map(|file| (diags_of(server.marks(&file)), file)).collect();
        if server.busy() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if any_fresh {
            ctx.request_repaint();
        }
        for (found, file) in diags {
            host.set_diags(&file, found);
        }
        for r in replies {
            self.reply(ctx, host, r);
        }
    }

    pub fn saved(&mut self, path: &Path) {
        if let Some(s) = self.server_mut(path) {
            s.saved(path);
        }
    }

    pub fn reply(&mut self, ctx: &egui::Context, host: &mut dyn Host, reply: Reply) {
        ctx.request_repaint();
        match reply {
            Reply::Hover { key, tip, .. } => self.hover = Some((key, tip)),
            Reply::Told { warning, message } => host.say(if warning { Level::Warn } else { Level::Error }, message),
            Reply::Page(page) => {
                self.peek_wanted = false;
                host.open_page(&page);
            }
            Reply::Completion { file, text, cursor, items } => {
                let Some(c) = host.current().filter(|c| c.path == file) else { return };
                let Some((start, typed)) = server::completion_fit(&c.text, c.cursor, &text, cursor) else { return };
                let list = server::narrow(&items, &typed, SHOWN);
                // An empty answer says nothing about the words that start here: they are asked for once a letter is typed.
                self.pool = (!items.is_empty()).then(|| (file.clone(), start, items));
                match fit_list(list, &typed) {
                    Some(list) => host.show_completion(&file, start, &typed, list),
                    None => host.hide_completion(),
                }
            }
            Reply::Extra { file, text: asked, edits } => {
                let Some(text) = host.text_of(&file) else { return };
                // Typing below the edits, as after accepting a completion, does not move them.
                let last = edits.iter().map(|e| e.to.0).max().unwrap_or(0) as usize + 1;
                if !text.split('\n').take(last).eq(asked.split('\n').take(last)) {
                    host.say(Level::Info, "The import was not added: the text above changed".into());
                    return;
                }
                let cursor = host.current().filter(|c| c.path == file).map_or(0, |c| c.cursor);
                let (new_text, at) = server::apply_extra(&text, cursor, &edits);
                host.set_text(&file, new_text, Change::Extra);
                host.set_caret(&file, at);
            }
            Reply::Signature { file, text } => self.signature = text.map(|t| (file, t)),
            Reply::Definition { spots, .. } if self.peek_wanted => {
                self.peek_wanted = false;
                if let Some(s) = spots.first().filter(|s| s.file.is_file()) {
                    let text = host.text_of(&s.file).or_else(|| std::fs::read_to_string(&s.file).ok());
                    self.peek = text.map(|t| peek_of(&t, &s.file, s.line as usize));
                }
            }
            Reply::Definition { spots, tell } => {
                if let Some(s) = spots.first().filter(|s| host.openable(&s.file)) {
                    host.jumped();
                    host.open_at(&s.file, s.line as usize, s.col as usize);
                } else if let Some(s) = self
                    .project_syms
                    .iter()
                    .find(|(name, _, spot)| *name == self.def_word && host.openable(&spot.file))
                    .map(|(_, _, s)| s.clone())
                {
                    host.jumped();
                    host.open_at(&s.file, s.line as usize, s.col as usize);
                } else {
                    let index = host.current().map_or(0, |c| c.cursor);
                    if !host.fallback(index, tell) && tell {
                        host.say(Level::Info, "No definition found there. It may be in code Kiln cannot open (a library).".into());
                    }
                }
            }
            Reply::References { word, spots } => host.places(format!("Where {word} is used"), place_rows(host, &spots)),
            Reply::Renamed { edits, asked } => {
                if edits.iter().all(|(_, e)| e.is_empty()) {
                    host.say(Level::Info, "Nothing there can be renamed".into());
                } else {
                    self.rename_preview = Some((edits, asked));
                }
            }
            Reply::Formatted { file, edits, asked } => {
                match host.text_of(&file) {
                    Some(text) if asked.fits(&file, &text) => {
                        host.set_text(&file, server::apply(&text, &edits), Change::Format);
                    }
                    Some(_) => host.say(Level::Info, "Not formatted: the text changed in the meantime".into()),
                    None => {}
                }
                self.save_waiting(host, &file);
            }
            Reply::Actions { file, actions, asked } => {
                if actions.is_empty() {
                    host.say(Level::Info, "No quick fix for this line".into());
                } else {
                    self.actions = Some((file, actions, asked));
                }
            }
            Reply::Applied { title, edits, asked } => {
                let nothing = edits.iter().all(|(_, e)| e.is_empty());
                self.apply_files(host, edits, &asked);
                if nothing {
                    host.say(Level::Info, format!("'{title}' needs more steps than Kiln can do yet"));
                }
            }
            Reply::Failed { what, message } => {
                host.say(Level::Warn, format!("Could not {what}: {message}"));
                if what == "format"
                    && let Some((file, _)) = self.save_after_format.clone()
                {
                    self.save_waiting(host, &file);
                }
                if matches!(what, "list callers" | "list related types" | "find where it is implemented") {
                    self.references(host);
                }
            }
            Reply::Places { title, spots } => {
                if spots.len() == 1 && title.starts_with("Where") && title.ends_with("implemented") {
                    let s = &spots[0];
                    host.jumped();
                    host.open_at(&s.file, s.line as usize, s.col as usize);
                    return;
                }
                let mut title = title;
                if spots.is_empty() {
                    title.push_str(": none found");
                }
                host.places(title, place_rows(host, &spots));
            }
            Reply::Tokens { file, hash, spans } => {
                let Some(text) = host.text_of(&file).filter(|t| hash_of(t) == hash) else { return };
                let spans = spans
                    .iter()
                    .filter_map(|(line, a, b, kind)| {
                        let col = crate::ui::code::highlight::token_colour(kind)?;
                        Some((char_idx(&text, *line as usize, *a as usize), char_idx(&text, *line as usize, *b as usize), col))
                    })
                    .collect();
                host.set_tokens(&file, hash, spans);
            }
            Reply::Symbols { items, .. } => {
                if let Some(p) = &mut self.picker {
                    p.sel = 0;
                }
                self.project_syms = items;
            }
        }
    }

    /// Makes the changes and answers with the number of files changed. None are made when one of the files is no longer
    /// what the server answered about (`asked`); files outside the folder are left out, and named.
    pub fn apply_files(&mut self, host: &mut dyn Host, edits: FileEdits, asked: &Asked) -> usize {
        let root = host.root();
        let (edits, outside): (FileEdits, FileEdits) = edits
            .into_iter()
            .map(|(file, list)| (file, list.into_iter().filter(|e| e.ticked != Some(false)).collect::<Vec<_>>()))
            .filter(|(_, list)| !list.is_empty())
            .partition(|(file, _)| root.as_ref().is_some_and(|r| file.starts_with(r)));
        if edits.iter().any(|(file, _)| host.text_of(file).is_some_and(|text| !asked.fits(file, &text))) {
            host.say(Level::Warn, "Nothing was changed: the text is no longer what it was when you asked. Try again".into());
            return 0;
        }
        if !outside.is_empty() {
            let names: Vec<String> = outside.iter().map(|(file, _)| file.display().to_string()).collect();
            host.say(Level::Warn, format!("Not changed, outside this folder: {}", names.join(", ")));
        }
        let mut changed = 0;
        for (file, list) in edits {
            if let Some(why) = host.locked(&file) {
                host.say(Level::Warn, format!("{} was not changed: {why}", file.display()));
            } else if let Some(text) = host.text_of(&file) {
                host.set_text(&file, server::apply(&text, &list), Change::Refactor);
                changed += 1;
            } else if let Ok(text) = std::fs::read_to_string(&file) {
                let next = server::apply(&text, &list);
                if next != text {
                    match crate::util::files::save_file(&file, next.as_bytes()) {
                        Ok(()) => {
                            host.written(&file, &text, &next);
                            changed += 1;
                        }
                        Err(e) => host.say(Level::Error, format!("Could not change {}: {e}", file.display())),
                    }
                }
            }
        }
        changed
    }

    pub fn typed(&mut self, host: &mut dyn Host) {
        let Some(Cur { path, text, cursor }) = self.here(host) else { return };
        let start = word_start(&text, cursor);
        let typed: String = text.chars().skip(start).take(cursor - start).collect();
        let (line, col) = line_col(&text, cursor);
        let before: String = text.split('\n').nth(line).unwrap_or("").chars().take(col).collect();
        let last = before.chars().last();
        let eager = Ide::key_of(&path).is_some_and(|k| k == crate::lang::dot_ember::EXT);
        let asks = |c: char| c == '.' || eager && self.servers.get(crate::lang::dot_ember::EXT).is_some_and(|s| s.suggests_after(c));
        let trigger = last.filter(|c| asks(*c));
        if !(trigger.is_some() || last.is_some_and(|c| c.is_alphanumeric() || c == '_'))
            || !eager && in_string_or_comment(&before)
            || typed.starts_with(|c: char| c.is_ascii_digit())
        {
            host.hide_completion();
            return;
        }
        let cached = self
            .pool
            .as_ref()
            .filter(|(p, s, _)| *p == path && *s == start && !typed.is_empty())
            .map(|(_, _, items)| server::narrow(items, &typed, SHOWN));
        match cached {
            Some(list) => match fit_list(list, &typed) {
                Some(list) => host.show_completion(&path, start, &typed, list),
                None => host.hide_completion(),
            },
            None => {
                host.hide_completion();
                if let Some(s) = self.server_mut(&path)
                    && (trigger.is_some() || !s.completing())
                {
                    s.sync(&path, &text);
                    s.complete(&path, line, col, cursor, trigger);
                }
            }
        }
    }

    pub fn ask_completion(&mut self, host: &mut dyn Host) {
        self.at_cursor(host, |s, c, line, col, _| s.complete(&c.path, line, col, c.cursor, None));
    }

    pub fn accepted(&mut self, path: &Path, text: &str, raw: &serde_json::Value) {
        self.pool = None;
        if let Some(s) = self.server_mut(path) {
            s.sync(path, text);
            s.resolve(path, raw);
        }
    }

    pub fn signature(&mut self, host: &dyn Host) -> Option<String> {
        let Cur { path, text, cursor } = self.here(host)?;
        let (line, col) = line_col(&text, cursor);
        let before: String = text.split('\n').nth(line).unwrap_or("").chars().take(col).collect();
        if call_depth(&before) <= 0 {
            self.signature = None;
            self.sig_asked = None;
            return None;
        }
        let key = (path.clone(), hash_of(&text), cursor);
        if self.sig_asked.as_ref() != Some(&key) {
            if let Some(s) = self.ready(&path) {
                s.sync(&path, &text);
                s.signature(&path, line, col);
                self.sig_asked = Some(key);
            }
        }
        self.signature.as_ref().filter(|(p, _)| *p == path).map(|(_, t)| t.clone())
    }

    pub fn hover(&mut self, host: &dyn Host, index: usize) -> Option<Tip> {
        let Cur { path, text, .. } = self.here(host)?;
        let (line, col) = line_col(&text, index);
        let key = if !ide_word(&text, index).is_empty() {
            (hash_of(&text), word_start(&text, index))
        } else if self.ready(&path).is_some_and(|s| s.marks(&path).iter().any(|m| diag_of(m).covers(line, col))) {
            (hash_of(&text), index)
        } else {
            return None;
        };
        if self.hover_asked != Some(key) {
            if let Some(s) = self.ready(&path) {
                s.hover(&path, line, col, key);
                self.hover_asked = Some(key);
            }
        }
        self.hover.as_ref().filter(|(k, _)| *k == key).and_then(|(_, t)| t.clone())
    }

    pub fn definition(&mut self, host: &mut dyn Host, index: usize, tell: bool) {
        let Some(Cur { path, text, .. }) = self.here(host) else { return };
        let (line, col) = line_col(&text, index);
        self.def_word = ide_word(&text, index);
        if self.ready(&path).is_none() {
            if !host.fallback(index, tell) && tell {
                let note = self.status(host, &path).unwrap_or_else(|| "There is no language support for this kind of file".into());
                host.say(Level::Info, note);
            }
            return;
        }
        if let Some(s) = self.ready(&path) {
            s.sync(&path, &text);
            s.definition(&path, line, col, tell);
        }
    }

    pub fn peek_definition(&mut self, host: &mut dyn Host) {
        let mut asked = false;
        self.at_cursor(host, |s, c, line, col, _| {
            s.definition(&c.path, line, col, false);
            asked = true;
        });
        self.peek_wanted = asked;
    }

    pub fn references(&mut self, host: &mut dyn Host) {
        self.at_cursor(host, |s, c, line, col, word| s.references(&c.path, line, col, word));
    }

    pub fn implementations(&mut self, host: &mut dyn Host) {
        self.at_cursor(host, |s, c, line, col, word| s.implementations(&c.path, line, col, word));
    }

    pub fn callers(&mut self, host: &mut dyn Host) {
        self.at_cursor(host, |s, c, line, col, word| s.callers(&c.path, line, col, word));
    }

    pub fn types(&mut self, host: &mut dyn Host, derived: bool) {
        self.at_cursor(host, |s, c, line, col, word| s.types(&c.path, line, col, word, derived));
    }

    pub fn format(&mut self, host: &mut dyn Host) {
        let tab = host.tab_size().max(1);
        self.at_cursor(host, |s, c, _, _, _| s.format(&c.path, tab));
    }

    pub fn format_then_save(&mut self, host: &mut dyn Host, file: &Path) -> bool {
        let Some(c) = self.here(host).filter(|c| c.path == file) else { return false };
        if self.ready(&c.path).is_none() {
            return false;
        }
        self.save_after_format = Some((file.to_path_buf(), Instant::now()));
        self.format(host);
        true
    }

    pub fn quick_fixes(&mut self, host: &mut dyn Host) {
        self.at_cursor(host, |s, c, line, col, _| s.actions(&c.path, line, col));
    }

    pub fn organize(&mut self, host: &mut dyn Host) {
        self.at_cursor(host, |s, c, _, _, _| s.organize(&c.path));
    }

    pub fn start_rename(&mut self, host: &dyn Host) {
        let Some(c) = self.here(host) else { return };
        let word = ide_word(&c.text, c.cursor);
        if !word.is_empty() {
            self.rename = Some(word);
        }
    }

    pub fn rename_to(&mut self, host: &mut dyn Host, to: &str) {
        self.at_cursor(host, |s, c, line, col, _| s.rename(&c.path, line, col, to));
    }

    pub fn open_symbols(&mut self, project: bool) {
        self.picker = Some(Picker { project, ..Default::default() });
    }

    pub fn run_action(&mut self, host: &mut dyn Host, file: &Path, action: &serde_json::Value, asked: Asked) {
        if let Some(text) = host.text_of(file) {
            if let Some(s) = self.ready(file) {
                s.sync(file, &text);
                s.run_action(action, asked);
            }
        }
    }

    pub fn keys(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        use egui::{Key, Modifiers};
        if !self.active(host) {
            return;
        }
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::COMMAND, Key::Space) {
            self.ask_completion(host);
        }
        if kc(Modifiers::ALT | Modifiers::SHIFT, Key::F) {
            self.format(host);
        }
        if kc(Modifiers::COMMAND, Key::Period) {
            self.quick_fixes(host);
        }
        if kc(Modifiers::NONE, Key::F2) {
            self.start_rename(host);
        }
        if self.peek.is_some() && kc(Modifiers::NONE, Key::Escape) {
            self.peek = None;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/ide/tests.rs"]
mod tests;
