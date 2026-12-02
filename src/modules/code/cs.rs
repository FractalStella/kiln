use super::{Bottom, Code, Row};
use crate::csharp::server::{self, FileEdits, Reply, Server, Suggestion};
use crate::ember::Diag;
use crate::lang::servers;
use crate::ui::code::text::{char_idx, completed, hash_of, ide_word, in_string_or_comment, line_col, splice, word_start};
use crate::ui::code::widget::Lang;
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SHOWN: usize = 60;

#[derive(Clone, Debug)]
pub struct Comp {
    pub start: usize,
    pub items: Vec<Suggestion>,
    pub sel: usize,
}

impl Code {
    pub(super) fn key_of(path: &Path) -> Option<String> {
        if crate::ui::code::widget::lang_of(path) == Lang::Cs {
            return Some("csharp".into());
        }
        servers::spec_for(path).map(|s| s.key.to_string())
    }

    pub(super) fn server_mut(&mut self, path: &Path) -> Option<&mut Server> {
        let key = Code::key_of(path)?;
        self.servers.get_mut(&key)
    }

    pub(super) fn cs_here(&self) -> Option<(usize, PathBuf, String, usize)> {
        let d = self.docs.get(self.cur).filter(|d| Code::key_of(&d.path).is_some())?;
        Some((self.cur, d.path.clone(), d.text.clone(), d.cursor))
    }

    pub(super) fn cs_server(&mut self, ctx: &egui::Context) -> Option<&mut Server> {
        let root = self.root.clone()?;
        if self.server_root.as_ref() != Some(&root) {
            self.server_root = Some(root.clone());
            self.servers.clear();
            self.tried.clear();
        }
        let path = self.docs.get(self.cur)?.path.clone();
        let key = Code::key_of(&path)?;
        let retry = self.tried.get(&key).is_none_or(|t| t.elapsed() > Duration::from_secs(3));
        if !self.servers.contains_key(&key) && retry {
            self.tried.insert(key.clone(), Instant::now());
            let wake = ctx.clone();
            if key == "csharp" {
                if let (Some(setup), Some(project)) = (crate::csharp::setup(), super::run::find_project(&root)) {
                    if setup.dotnet_binary().is_file() && setup.language_server().is_file() {
                        self.servers.insert(key.clone(), Server::start(setup, root, project, move || wake.request_repaint()));
                    }
                }
            } else if let Some(spec) = servers::spec_for(&path) {
                match servers::find(spec) {
                    Some(bin) => {
                        let args = spec.args.iter().map(|a| a.to_string()).collect();
                        let server = Server::start_generic(bin, args, root, servers::language_id(spec, &path), spec.name, move || {
                            wake.request_repaint()
                        });
                        self.servers.insert(key.clone(), server);
                    }
                    None if spec.download.is_some() && !servers::installing(spec) && !self.tried_download.contains(&key) => {
                        self.tried_download.push(key.clone());
                        self.output.push(format!("Getting the {} language server", spec.name));
                        let notes = self.notes_in.clone();
                        let name = spec.name;
                        servers::start_install(spec, move |r| {
                            if let Ok(mut n) = notes.lock() {
                                n.push(match r {
                                    Ok(_) => format!("The {name} language server is ready"),
                                    Err(e) => format!("Could not get the {name} language server: {e}"),
                                });
                            }
                            wake.request_repaint();
                        });
                    }
                    None => {}
                }
            }
        }
        self.servers.get_mut(&key)
    }

    pub(super) fn ready_or_say(&mut self) -> Option<&mut Server> {
        let ok = self.cs_ready().is_some();
        if !ok {
            let note = match self.cs_status() {
                Some(m) => m,
                None => "There is no language support for this kind of file".to_string(),
            };
            self.say(note);
            return None;
        }
        self.cs_ready()
    }

    pub(super) fn csharp_missing(&self) -> bool {
        let cs = self.docs.get(self.cur).is_some_and(|d| d.lang() == Lang::Cs);
        cs && !crate::csharp::setup().is_some_and(|s| s.dotnet_binary().is_file() && s.language_server().is_file())
    }

    pub(super) fn banners(&mut self, ui: &mut egui::Ui) {
        use crate::csharp::install;
        if self.csharp_missing() {
            let job = install::job();
            ui.horizontal(|ui| {
                match &job {
                    install::Job::Working(step) => {
                        ui.label(RichText::new(format!("Getting C# support: {step}")).color(theme::BONE2));
                        ui.add(egui::ProgressBar::new(install::fraction()).desired_width(160.0));
                        ui.ctx().request_repaint_after(Duration::from_millis(300));
                    }
                    other => {
                        ui.label(RichText::new("C# completion, errors and go to definition need a one-time download.").color(theme::BONE2));
                        if let install::Job::Failed(e) = other {
                            ui.label(RichText::new(format!("It failed: {e}")).color(theme::DANGER));
                        }
                        if install::supported() && ui.add(egui::Button::new(RichText::new("Download C# support").strong()).fill(theme::ACTION_FILL)).clicked() {
                            if let Some(setup) = crate::csharp::setup() {
                                let wake = ui.ctx().clone();
                                install::start(setup, None, move || wake.request_repaint());
                            }
                        }
                    }
                }
            });
        } else if self.hints_off
            && !self.hints_dismissed
            && self.docs.get(self.cur).is_some_and(|d| d.lang() == Lang::Cs)
            && self.root.as_deref().and_then(super::run::find_project).is_some()
        {
            let mut add = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Show hints when code can use newer C# (shorter new(), file-scoped namespaces, list [ ] and more)?").color(theme::BONE2));
                if ui.add(egui::Button::new(RichText::new("Turn on").strong()).fill(theme::ACTION_FILL)).clicked() {
                    add = true;
                }
                if crate::theme::btn(ui, "Not now").clicked() {
                    self.hints_dismissed = true;
                }
            });
            if add {
                self.add_editorconfig();
                self.hints_off = false;
            }
        } else if let Some((msg, at)) = self.notice.clone() {
            if at.elapsed() > Duration::from_secs(8) {
                self.notice = None;
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(msg).color(theme::GOLD));
                    if theme::quiet_button(ui, "x", "Dismiss").clicked() {
                        self.notice = None;
                    }
                });
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        }
    }

    pub(super) fn cs_ready(&mut self) -> Option<&mut Server> {
        let path = self.docs.get(self.cur)?.path.clone();
        self.server_mut(&path).filter(|s| s.ready())
    }

    pub(super) fn cs_status(&self) -> Option<String> {
        let d = self.docs.get(self.cur)?;
        let key = Code::key_of(&d.path)?;
        if let Some(s) = self.servers.get(&key) {
            return Some(s.status());
        }
        if key == "csharp" {
            return Some(if self.root.as_deref().and_then(super::run::find_project).is_none() {
                "C#: no .csproj in this folder".into()
            } else {
                "C#: not installed. Settings, under Storage, can add it".into()
            });
        }
        let spec = servers::spec_for(&d.path)?;
        Some(if servers::installing(spec) {
            format!("{}: getting the language server", spec.name)
        } else if spec.install.is_empty() {
            format!("{}: no language server", spec.name)
        } else {
            format!("{}: no language server ({})", spec.name, spec.install)
        })
    }

    pub(super) fn pump_cs(&mut self, ctx: &egui::Context) {
        let current = self.cs_here().and_then(|h| Code::key_of(&h.1));
        let mut stray: Vec<Reply> = Vec::new();
        for (k, s) in self.servers.iter_mut() {
            if Some(k) != current.as_ref() {
                stray.extend(
                    s.poll().into_iter().filter(|r| !matches!(r, Reply::Completion { .. } | Reply::Hover { .. } | Reply::Signature { .. })),
                );
            }
        }
        for r in stray {
            self.cs_reply(r);
        }
        let Some((i, path, text, _)) = self.cs_here() else {
            return;
        };
        let h = hash_of(&text);
        let due = match self.tok_due {
            Some((old, at)) if old == h => at.elapsed() > Duration::from_millis(400),
            _ => {
                self.tok_due = Some((h, Instant::now()));
                false
            }
        };
        let ready = self.server_mut(&path).is_some_and(|s| s.ready());
        let ask_tokens = ready && due && self.docs[i].tokens_hash != h && self.tok_asked != Some(h);
        if ask_tokens {
            self.tok_asked = Some(h);
        }
        let Some(server) = self.cs_server(ctx) else { return };
        server.sync(&path, &text);
        let diags: Vec<Diag> = server
            .marks(&path)
            .iter()
            .map(|m| Diag {
                line: m.line,
                col: m.col,
                end: if m.end_line == m.line { m.end.max(m.col + 1) } else { m.col + 1 },
                msg: match (m.code.as_str(), super::nav::modern_reason(&m.code)) {
                    (_, Some(reason)) => format!("{reason} ({})", m.code),
                    ("", None) => m.message.clone(),
                    (code, None) => format!("{code}: {}", m.message),
                },
                warn: m.severity > 1,
                code: None,
            })
            .collect();
        if ask_tokens {
            server.semantic_tokens(&path, h);
        }
        let replies = server.poll();
        self.docs[i].diags = diags;
        for reply in replies {
            self.cs_reply(reply);
        }
    }

    fn cs_reply(&mut self, reply: Reply) {
        match reply {
            Reply::Hover { key, text, .. } => self.hover = Some((key, text)),
            Reply::Completion { file, text, cursor, items } => {
                let Some(d) = self.docs.get(self.cur).filter(|d| d.path == file) else { return };
                let start = word_start(&text, cursor);
                let same_before = d.text.chars().take(start).eq(text.chars().take(start));
                if !same_before || d.cursor < start || word_start(&d.text, d.cursor) != start {
                    return;
                }
                let typed: String = d.text.chars().skip(start).take(d.cursor - start).collect();
                let list = server::narrow(&items, &typed, SHOWN);
                self.pool = Some((file, start, items));
                self.show_comp(start, &typed, list);
            }
            Reply::Extra { file, edits } => {
                let Some(d) = self.docs.iter_mut().find(|d| d.path == file) else { return };
                let (line, col) = line_col(&d.text, d.cursor);
                let added: usize = edits
                    .iter()
                    .filter(|e| (e.to.0 as usize) < line)
                    .map(|e| e.text.matches('\n').count().saturating_sub((e.to.0 - e.from.0) as usize))
                    .sum();
                d.text = server::apply(&d.text, &edits);
                let at = char_idx(&d.text, line + added, col);
                d.cursor = at;
                d.select = Some((at, at));
            }
            Reply::Signature { file, text } => self.signature = text.map(|t| (file, t)),
            Reply::Definition { spots, .. } if self.nav.peek_wanted => {
                self.nav.peek_wanted = false;
                if let Some(s) = spots.first().filter(|s| s.file.is_file()) {
                    let s = s.clone();
                    self.show_peek(&s);
                }
            }
            Reply::Definition { spots, .. } => {
                if let Some(s) = spots.first().filter(|s| s.file.is_file()) {
                    let (file, line, col) = (s.file.clone(), s.line as usize, s.col as usize);
                    self.open_file(&file, Some((line, col)));
                } else if let Some(s) = self.nav.project_syms.iter().find(|(name, _, spot)| *name == self.nav.def_word && spot.file.is_file()).map(|(_, _, s)| s.clone()) {
                    self.open_file(&s.file, Some((s.line as usize, s.col as usize)));
                } else {
                    self.say("No definition found there. It may be in code Kiln cannot open (a library).");
                }
            }
            Reply::References { word, spots } => {
                self.found_title = format!("Where {word} is used");
                self.found = spots
                    .iter()
                    .map(|s| {
                        let text = std::fs::read_to_string(&s.file)
                            .ok()
                            .and_then(|t| t.lines().nth(s.line as usize).map(|l| l.trim().to_string()))
                            .unwrap_or_default();
                        Row { file: s.file.clone(), line: s.line as usize, col: s.col as usize, text, warn: false }
                    })
                    .collect();
                self.bottom = Bottom::Found;
            }
            Reply::Renamed { edits } => {
                if edits.iter().all(|(_, e)| e.is_empty()) {
                    self.output.push("Nothing there can be renamed".into());
                } else {
                    self.nav.rename_preview = Some(edits);
                }
            }
            Reply::Formatted { file, edits } => {
                if let Some(d) = self.docs.iter_mut().find(|d| d.path == file) {
                    d.text = server::apply(&d.text, &edits);
                }
                if self.save_after_format.as_ref() == Some(&file) {
                    self.save_after_format = None;
                    if let Some(i) = self.docs.iter().position(|d| d.path == file) {
                        if let Err(e) = self.save(i) {
                            self.output.push(format!("Could not save: {e}"));
                        }
                    }
                }
            }
            Reply::Actions { file, actions } => {
                if actions.is_empty() {
                    self.output.push("No quick fix for this line".into());
                } else {
                    self.actions = Some((file, actions));
                }
            }
            Reply::Applied { title, edits } => {
                if self.apply_edits(edits) == 0 {
                    self.output.push(format!("'{title}' needs more steps than Kiln can do yet"));
                }
            }
            Reply::Failed { what, message } => {
                self.output.push(format!("C# could not {what}: {message}"));
                self.say(format!("Could not {what}: {message}"));
                if matches!(what, "list callers" | "list related types" | "find where it is implemented") {
                    self.find_references();
                }
            }
            Reply::Places { title, spots } => self.places(title, spots),
            Reply::Tokens { file, hash, spans } => {
                if let Some(d) = self.docs.iter_mut().find(|d| d.path == file && hash_of(&d.text) == hash) {
                    d.tokens = spans
                        .iter()
                        .filter_map(|(line, a, b, kind)| {
                            let col = crate::ui::code::highlight::token_colour(kind)?;
                            Some((char_idx(&d.text, *line as usize, *a as usize), char_idx(&d.text, *line as usize, *b as usize), col))
                        })
                        .collect();
                    d.tokens_hash = hash;
                }
            }
            Reply::Symbols { items, .. } => {
                if let Some(p) = &mut self.nav.picker {
                    p.sel = 0;
                }
                self.nav.project_syms = items;
            }
        }
    }

    pub(super) fn apply_edits(&mut self, edits: FileEdits) -> usize {
        let root = self.root.clone();
        let mut changed = 0;
        for (file, list) in edits {
            if list.is_empty() || !root.as_ref().is_some_and(|r| file.starts_with(r)) {
                continue;
            }
            if let Some(d) = self.docs.iter_mut().find(|d| d.path == file) {
                d.text = server::apply(&d.text, &list);
                changed += 1;
            } else if let Ok(text) = std::fs::read_to_string(&file) {
                let next = server::apply(&text, &list);
                if next != text {
                    match crate::project::write_bytes_atomic(&file, next.as_bytes()) {
                        Ok(()) => changed += 1,
                        Err(e) => self.output.push(format!("Could not change {}: {e}", file.display())),
                    }
                }
            }
        }
        changed
    }

    fn show_comp(&mut self, start: usize, typed: &str, list: Vec<Suggestion>) {
        if list.is_empty() || (list.len() == 1 && list[0].insert == typed) {
            self.comp = None;
            return;
        }
        self.comp = Some(Comp { start, items: list, sel: 0 });
    }

    pub(super) fn cs_typed(&mut self) {
        let Some((_, path, text, cursor)) = self.cs_here() else { return };
        let start = word_start(&text, cursor);
        let typed: String = text.chars().skip(start).take(cursor - start).collect();
        let (line, col) = line_col(&text, cursor);
        let before: String = text.split('\n').nth(line).unwrap_or("").chars().take(col).collect();
        let last = before.chars().last();
        let dot = last == Some('.');
        if !(dot || last.is_some_and(|c| c.is_alphanumeric() || c == '_'))
            || in_string_or_comment(&before)
            || typed.starts_with(|c: char| c.is_ascii_digit())
        {
            self.comp = None;
            return;
        }
        let cached = self
            .pool
            .as_ref()
            .filter(|(p, s, _)| *p == path && *s == start && !typed.is_empty())
            .map(|(_, _, items)| server::narrow(items, &typed, SHOWN));
        match cached {
            Some(list) => self.show_comp(start, &typed, list),
            None => {
                self.comp = None;
                if let Some(s) = self.server_mut(&path)
                    && (dot || !s.completing())
                {
                    s.sync(&path, &text);
                    s.complete(&path, line, col, cursor, dot.then_some('.'));
                }
            }
        }
    }

    pub(super) fn ask_completion(&mut self) {
        let Some((_, path, text, cursor)) = self.cs_here() else { return };
        let (line, col) = line_col(&text, cursor);
        if let Some(s) = self.ready_or_say() {
            s.sync(&path, &text);
            s.complete(&path, line, col, cursor, None);
        }
    }

    pub(super) fn accept_comp(&mut self) {
        let Some(c) = self.comp.take() else { return };
        let Some(item) = c.items.get(c.sel).cloned() else { return };
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let next = d.text.chars().nth(d.cursor);
        let (insert, idx) = completed(&item.insert, next);
        let end = d.cursor.max(c.start);
        splice(&mut d.text, c.start, end, &insert);
        let at = c.start + idx;
        d.cursor = at;
        d.select = Some((at, at));
        let (path, text) = (d.path.clone(), d.text.clone());
        self.pool = None;
        if let Some(s) = self.server_mut(&path) {
            s.sync(&path, &text);
            s.resolve(&path, &item.raw);
        }
    }

    pub(super) fn comp_keys(&mut self, ctx: &egui::Context) {
        let Some(c) = &mut self.comp else { return };
        let kc = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if kc(Key::ArrowDown) {
            c.sel = (c.sel + 1).min(c.items.len().saturating_sub(1));
        } else if kc(Key::ArrowUp) {
            c.sel = c.sel.saturating_sub(1);
        } else if kc(Key::Escape) {
            self.comp = None;
        } else if kc(Key::Enter) || kc(Key::Tab) {
            self.accept_comp();
        }
    }

    pub(super) fn signature_text(&mut self) -> Option<String> {
        let (_, path, text, cursor) = self.cs_here()?;
        let (line, col) = line_col(&text, cursor);
        let before: String = text.split('\n').nth(line).unwrap_or("").chars().take(col).collect();
        let open = before.chars().fold(0i32, |n, c| match c {
            '(' => n + 1,
            ')' => n - 1,
            _ => n,
        });
        if open <= 0 {
            self.signature = None;
            self.sig_asked = None;
            return None;
        }
        let key = (path.clone(), hash_of(&text), cursor);
        if self.sig_asked.as_ref() != Some(&key) {
            if let Some(s) = self.cs_ready() {
                s.sync(&path, &text);
                s.signature(&path, line, col);
                self.sig_asked = Some(key);
            }
        }
        self.signature.as_ref().filter(|(p, _)| *p == path).map(|(_, t)| t.clone())
    }

    pub(super) fn cs_hover_text(&mut self, index: usize) -> Option<String> {
        let (_, path, text, _) = self.cs_here()?;
        if ide_word(&text, index).is_empty() {
            return None;
        }
        let key = (hash_of(&text), word_start(&text, index));
        if self.hover_asked != Some(key) {
            let (line, col) = line_col(&text, index);
            if let Some(s) = self.cs_ready() {
                s.hover(&path, line, col, key);
                self.hover_asked = Some(key);
            }
        }
        self.hover.as_ref().filter(|(k, _)| *k == key).and_then(|(_, t)| t.clone())
    }

    pub(super) fn go_definition(&mut self, index: usize) {
        let Some((_, path, text, _)) = self.cs_here() else { return };
        let (line, col) = line_col(&text, index);
        self.nav.def_word = ide_word(&text, index);
        if let Some(s) = self.ready_or_say() {
            s.sync(&path, &text);
            s.definition(&path, line, col, true);
        }
    }

    pub(super) fn find_references(&mut self) {
        let Some((_, path, text, cursor)) = self.cs_here() else { return };
        let (line, col) = line_col(&text, cursor);
        let word = ide_word(&text, cursor);
        if let Some(s) = self.ready_or_say() {
            s.sync(&path, &text);
            s.references(&path, line, col, &word);
        }
    }

    pub(super) fn format(&mut self) {
        let Some((_, path, text, _)) = self.cs_here() else { return };
        let tab = self.prefs.tab_size.max(1) as u32;
        if let Some(s) = self.ready_or_say() {
            s.sync(&path, &text);
            s.format(&path, tab);
        }
    }

    pub(super) fn quick_fixes(&mut self) {
        let Some((_, path, text, cursor)) = self.cs_here() else { return };
        let (line, col) = line_col(&text, cursor);
        if let Some(s) = self.ready_or_say() {
            s.sync(&path, &text);
            s.actions(&path, line, col);
        }
    }

    pub(super) fn start_rename(&mut self) {
        let Some((_, _, text, cursor)) = self.cs_here() else { return };
        let word = ide_word(&text, cursor);
        if !word.is_empty() {
            self.rename = Some(word);
        }
    }

    fn do_rename(&mut self, to: &str) {
        let Some((_, path, text, cursor)) = self.cs_here() else { return };
        let (line, col) = line_col(&text, cursor);
        if let Some(s) = self.ready_or_say() {
            s.sync(&path, &text);
            s.rename(&path, line, col, to);
        }
    }

    pub(super) fn cs_keys(&mut self, ctx: &egui::Context) {
        if self.cs_here().is_none() {
            return;
        }
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::COMMAND, Key::Space) {
            self.ask_completion();
        }
        if kc(Modifiers::ALT | Modifiers::SHIFT, Key::F) {
            self.format();
        }
        if kc(Modifiers::COMMAND, Key::Period) || kc(Modifiers::ALT, Key::Enter) {
            self.quick_fixes();
        }
        if kc(Modifiers::NONE, Key::F2) {
            self.start_rename();
        }
    }

    pub(super) fn cs_popups(&mut self, ctx: &egui::Context, caret: Option<egui::Pos2>) {
        if let (Some(c), Some(at)) = (self.comp.clone(), caret) {
            let mut pick: Option<usize> = None;
            egui::Area::new(egui::Id::new("code_comp")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_max_width(420.0);
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for (i, s) in c.items.iter().enumerate() {
                            let text = RichText::new(format!("{}  {}", s.kind, s.label)).monospace().size(12.0);
                            let r = ui.selectable_label(i == c.sel, text);
                            if i == c.sel {
                                r.scroll_to_me(None);
                            }
                            let r = if s.detail.is_empty() { r } else { r.on_hover_text(&s.detail) };
                            if r.clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                });
            });
            if let Some(i) = pick {
                if let Some(c) = &mut self.comp {
                    c.sel = i;
                }
                self.accept_comp();
            }
        } else if let (Some(sig), Some(at)) = (self.signature_text(), caret) {
            egui::Area::new(egui::Id::new("code_sig")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_max_width(520.0);
                    ui.label(RichText::new(sig).monospace().size(12.0).color(theme::BONE2));
                });
            });
        }
        if let Some((file, actions)) = self.actions.clone() {
            let mut run: Option<serde_json::Value> = None;
            let mut close = false;
            egui::Window::new("Quick fixes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(
                ctx,
                |ui| {
                    theme::dialog_look(ui);
                    for a in &actions {
                        let title = a.get("title").and_then(|t| t.as_str()).unwrap_or("Fix");
                        if crate::theme::btn_any(ui, title).clicked() {
                            run = Some(a.clone());
                        }
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                },
            );
            if let Some(a) = run {
                if let Some(d) = self.docs.iter().find(|d| d.path == file) {
                    let (p, t) = (d.path.clone(), d.text.clone());
                    if let Some(s) = self.cs_ready() {
                        s.sync(&p, &t);
                        s.run_action(&a);
                    }
                }
                close = true;
            }
            if close {
                self.actions = None;
            }
        }
        if let Some(mut to) = self.rename.clone() {
            let mut go = false;
            let mut close = false;
            egui::Window::new("Rename").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(ctx, |ui| {
                theme::dialog_look(ui);
                let r = ui.add(egui::TextEdit::singleline(&mut to).desired_width(280.0));
                r.request_focus();
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    go = true;
                }
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Rename").fill(theme::ACTION_FILL)).clicked() {
                        go = true;
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });
            if go && !to.trim().is_empty() {
                self.do_rename(to.trim());
                close = true;
            }
            self.rename = if close { None } else { Some(to) };
        }
    }
}
