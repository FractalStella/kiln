use super::{Code, Row};
use crate::csharp::server::Suggestion;
use crate::gdscript::docs::Target;
use crate::lang::ide::{Cur, Host, Ide, Level, Place};
use crate::ui::code::text::{completed, splice};
use crate::ui::code::widget::Lang;
use crate::ui::tip::Tip;
use eframe::egui::{self, Color32, Key, Modifiers};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Comp {
    /// The file the list was asked for.
    pub file: PathBuf,
    pub start: usize,
    pub items: Vec<Suggestion>,
    pub sel: usize,
}

impl Host for Code {
    fn root(&self) -> Option<PathBuf> {
        self.root.clone()
    }

    fn current(&self) -> Option<Cur> {
        let d = self.docs.get(self.cur)?;
        Some(Cur { path: d.path.clone(), text: d.text.clone(), cursor: d.cursor })
    }

    fn text_of(&self, file: &Path) -> Option<String> {
        self.docs.iter().find(|d| d.path == file).map(|d| d.text.clone())
    }

    fn set_text(&mut self, file: &Path, text: String) {
        if let Some(i) = self.docs.iter().position(|d| d.path == file)
            && let Err(e) = self.give_text(i, text)
        {
            Code::say(self, format!("{} was not changed: {e}", file.display()));
        }
    }

    fn set_caret(&mut self, file: &Path, at: usize) {
        if let Some(d) = self.docs.iter_mut().find(|d| d.path == file) {
            d.cursor = at;
            d.select = Some((at, at));
        }
    }

    fn set_diags(&mut self, file: &Path, diags: Vec<crate::gdscript::Diag>) {
        if let Some(d) = self.docs.iter_mut().find(|d| d.path == file) {
            d.diags = diags;
        }
    }

    fn tokens_hash(&self, file: &Path) -> u64 {
        self.docs.iter().find(|d| d.path == file).map_or(0, |d| d.tokens_hash)
    }

    fn set_tokens(&mut self, file: &Path, hash: u64, spans: Vec<(usize, usize, Color32)>) {
        if let Some(d) = self.docs.iter_mut().find(|d| d.path == file) {
            d.tokens = spans;
            d.tokens_hash = hash;
        }
    }

    fn open_at(&mut self, file: &Path, line: usize, col: usize) {
        self.open_file(file, Some((line, col)));
    }

    fn open_page(&mut self, page: &str) {
        let target = match page.split_once(':') {
            Some(("godot", name)) => match name.split_once('.') {
                Some((class, member)) => Target::Member(class.into(), member.into()),
                None => Target::Class(name.into()),
            },
            Some((_, word)) => Target::Word(word.into()),
            None => return,
        };
        self.godot.reference.open_at(target);
    }

    fn goto_here(&mut self, line: usize) {
        if let Some(d) = self.docs.get_mut(self.cur) {
            d.goto = Some((line, 0));
        }
    }

    fn places(&mut self, title: String, rows: Vec<Place>) {
        self.list_places(
            title,
            rows.into_iter().map(|p| Row { file: p.file, line: p.line, col: p.col, text: p.text, warn: false }).collect(),
        );
    }

    fn say(&mut self, level: Level, msg: String) {
        if level != Level::Info {
            self.output.push(msg.clone());
        }
        Code::say(self, msg);
    }

    fn show_completion(&mut self, file: &Path, start: usize, _typed: &str, items: Vec<Suggestion>) {
        self.comp = Some(Comp { file: file.to_path_buf(), start, items, sel: 0 });
    }

    fn hide_completion(&mut self) {
        self.comp = None;
    }

    fn save(&mut self, file: &Path) -> anyhow::Result<()> {
        match self.docs.iter().position(|d| d.path == file) {
            Some(i) => Code::save(self, i),
            None => Ok(()),
        }
    }

    fn csharp_setup(&self) -> Option<crate::csharp::Setup> {
        crate::csharp::setup().filter(|s| s.dotnet_binary().is_file() && s.language_server().is_file())
    }

    fn csharp_project(&self) -> Option<PathBuf> {
        self.root.as_deref().and_then(super::run::find_project)
    }

    fn tab_size(&self) -> u32 {
        self.prefs.tab_size.max(1) as u32
    }

    fn change_files(&mut self, files: Vec<(PathBuf, String)>) -> usize {
        let mut written = vec![];
        for (file, text) in files {
            match self.change_file(&file, text) {
                Ok(file) => written.push(file),
                Err(e) => Host::say(self, Level::Error, format!("{} was not changed: {e:#}", file.display())),
            }
        }
        let count = written.len();
        self.changed_together(written);
        count
    }

    fn jumped(&mut self) {
        self.record_jump();
    }

    /// The language server knows nothing about the name: a Godot class still has its reference page.
    fn fallback(&mut self, index: usize, tell: bool) -> bool {
        let Some(text) = Code::current(self).filter(|d| d.lang() == Lang::Cs).map(|d| d.text.clone()) else { return false };
        let shown = self.game().is_some() && self.show_docs(&text, index);
        if !shown && tell {
            Code::say(self, "No definition was found for that name");
        }
        shown
    }

    fn symbols_here(&self) -> Vec<(String, usize)> {
        self.file_symbols()
    }
}

impl Code {
    pub(super) fn with_ide<R>(&mut self, f: impl FnOnce(&mut Ide, &mut Code) -> R) -> R {
        let mut ide = std::mem::take(&mut self.ide);
        let r = f(&mut ide, self);
        self.ide = ide;
        r
    }

    pub(super) fn cs_status(&self) -> Option<String> {
        self.ide.status_here(self)
    }

    pub(super) fn cs_active(&self) -> bool {
        self.docs.get(self.cur).is_some_and(|d| Ide::key_of(&d.path).is_some())
    }

    pub(super) fn pump_cs(&mut self, ctx: &egui::Context) {
        self.with_ide(|ide, c| ide.pump(ctx, c));
    }

    pub(super) fn cs_typed(&mut self) {
        if self.script_here() {
            return self.script_typed();
        }
        self.with_ide(|ide, c| ide.typed(c));
    }

    pub(super) fn hover_texts(&mut self, index: usize) -> Vec<Tip> {
        if self.script_here() {
            return self.script_hover(index).into_iter().map(Tip::Plain).collect();
        }
        self.with_ide(|ide, c| ide.hover(&*c, index)).into_iter().collect()
    }

    pub(super) fn go_definition(&mut self, index: usize) {
        if self.script_here() {
            self.record_jump();
            return self.script_definition(index);
        }
        self.with_ide(|ide, c| ide.definition(c, index, true));
    }

    pub(super) fn find_references(&mut self) {
        if self.script_here() {
            return self.script_references();
        }
        self.with_ide(|ide, c| ide.references(c));
    }

    pub(super) fn go_implementations(&mut self) {
        if self.script_here() {
            return self.script_implementations();
        }
        self.with_ide(|ide, c| ide.implementations(c));
    }

    pub(super) fn go_callers(&mut self) {
        if self.script_here() {
            return self.script_callers();
        }
        self.with_ide(|ide, c| ide.callers(c));
    }

    pub(super) fn go_types(&mut self, derived: bool) {
        self.with_ide(|ide, c| ide.types(c, derived));
    }

    pub(super) fn peek_definition(&mut self) {
        self.with_ide(|ide, c| ide.peek_definition(c));
    }

    pub(super) fn format(&mut self) {
        if self.script_here() {
            return self.script_format();
        }
        self.with_ide(|ide, c| ide.format(c));
    }

    pub(super) fn quick_fixes(&mut self) {
        self.with_ide(|ide, c| ide.quick_fixes(c));
    }

    pub(super) fn organize_usings(&mut self) {
        self.with_ide(|ide, c| ide.organize(c));
    }

    pub(super) fn start_rename(&mut self) {
        if self.script_here() {
            return self.start_script_rename();
        }
        self.with_ide(|ide, c| ide.start_rename(&*c));
    }

    pub(super) fn cs_keys(&mut self, ctx: &egui::Context) {
        self.with_ide(|ide, c| ide.keys(ctx, c));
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
        self.ide.accepted(&path, &text, &item.raw);
    }

    /// The list still belongs to the word at the caret: the same file, and nothing but a name since its start.
    fn comp_fits(&self) -> bool {
        let (Some(c), Some(d)) = (&self.comp, self.docs.get(self.cur)) else { return false };
        d.path == c.file
            && d.cursor >= c.start
            && d.text.chars().skip(c.start).take(d.cursor - c.start).all(|ch| ch.is_alphanumeric() || ch == '_')
    }

    pub(super) fn comp_keys(&mut self, ctx: &egui::Context) {
        if self.comp.is_some() && !self.comp_fits() {
            self.comp = None;
        }
        // Another field with the keyboard keeps its arrows and Enter.
        let editing = self.docs.get(self.cur).is_some_and(|d| ctx.memory(|m| m.has_focus(d.id())));
        let Some(c) = &mut self.comp else { return };
        if !editing {
            return;
        }
        let kc = |k: Key| super::take_key(ctx, Modifiers::NONE, k);
        if kc(Key::ArrowDown) {
            c.sel = (c.sel + 1).min(c.items.len().saturating_sub(1));
        } else if kc(Key::ArrowUp) {
            c.sel = c.sel.saturating_sub(1);
        } else if kc(Key::Escape) {
            self.shut_list();
        } else if kc(Key::Enter) || kc(Key::Tab) {
            self.accept_comp();
        }
    }

    pub(super) fn csharp_missing(&self) -> bool {
        let cs = self.docs.get(self.cur).is_some_and(|d| d.lang() == Lang::Cs);
        cs && !crate::csharp::setup().is_some_and(|s| s.dotnet_binary().is_file() && s.language_server().is_file())
    }

    pub(super) fn cs_popups(&mut self, ctx: &egui::Context, caret: Option<egui::Pos2>) {
        if let (Some(c), Some(at)) = (self.comp.clone(), caret) {
            let rows: Vec<(char, &str, &str)> = c.items.iter().map(|s| (s.kind, s.label.as_str(), s.detail.as_str())).collect();
            if let Some(i) = crate::lang::ide::popups::completion_popup(ctx, egui::Id::unique("code_comp"), at, &rows, c.sel) {
                if let Some(c) = &mut self.comp {
                    c.sel = i;
                }
                self.accept_comp();
            }
        } else if let (Some(sig), Some(at)) = (self.with_ide(|ide, c| ide.signature(&*c)), caret) {
            crate::lang::ide::popups::signature_card(ctx, egui::Id::unique("code_sig"), at, &sig);
        }
        self.with_ide(|ide, c| ide.popups(ctx, c, caret));
    }
}
