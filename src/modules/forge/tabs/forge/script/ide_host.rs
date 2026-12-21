use super::csharp_ui::{is_cs_path, item_of};
use super::*;
use crate::csharp::server::Suggestion;
use crate::modules::shared::ide::{Change, Cur, Host, Ide, Level as IdeLevel, Place};
use eframe::egui::Color32;

pub(super) struct Hosted<'a> {
    pub eng: &'a mut Engine,
    pub active: Option<&'a mut OpenFile>,
}

impl Hosted<'_> {
    fn file(&self, path: &Path) -> Option<&OpenFile> {
        match &self.active {
            Some(f) if f.path == path => self.active.as_deref(),
            _ => self.eng.open_files.iter().find(|f| f.path == path),
        }
    }

    fn with_file<R>(&mut self, path: &Path, op: impl FnOnce(&mut Engine, &mut OpenFile) -> R) -> Option<R> {
        if let Some(f) = self.active.as_deref_mut().filter(|f| f.path == path) {
            return Some(op(self.eng, f));
        }
        let i = self.eng.open_files.iter().position(|f| f.path == path)?;
        let mut f = self.eng.open_files.remove(i);
        let r = op(self.eng, &mut f);
        self.eng.open_files.insert(i, f);
        Some(r)
    }
}

impl Host for Hosted<'_> {
    fn root(&self) -> Option<PathBuf> {
        self.eng.proj.clone()
    }

    fn current(&self) -> Option<Cur> {
        let f = match &self.active {
            Some(f) => Some(&**f),
            None => self.eng.center.checked_sub(1).and_then(|i| self.eng.open_files.get(i)),
        }?;
        Some(Cur { path: f.path.clone(), text: f.text.clone(), cursor: f.cursor })
    }

    fn text_of(&self, file: &Path) -> Option<String> {
        self.file(file).map(|f| f.text.clone())
    }

    fn set_text(&mut self, file: &Path, text: String, why: Change) {
        self.with_file(file, |eng, f| {
            f.text = text;
            if why == Change::Refactor {
                eng.save_open_file(f);
            }
        });
    }

    fn set_caret(&mut self, file: &Path, at: usize) {
        self.with_file(file, |_, f| f.cursor = at);
        self.eng.pending_sel = Some((at, at));
    }

    fn set_diags(&mut self, file: &Path, diags: Vec<crate::ember::Diag>) {
        self.with_file(file, |_, f| f.diags = diags);
    }

    fn tokens_hash(&self, file: &Path) -> u64 {
        self.file(file).map_or(0, |f| f.tokens_hash)
    }

    fn set_tokens(&mut self, file: &Path, hash: u64, spans: Vec<(usize, usize, Color32)>) {
        self.with_file(file, |_, f| {
            f.tokens = spans;
            f.tokens_hash = hash;
        });
    }

    fn open_at(&mut self, file: &Path, line: usize, col: usize) {
        if self.with_file(file, |_, f| f.goto = Some((line, col))).is_some() {
            if let Some(i) = self.eng.open_files.iter().position(|f| f.path == file) {
                self.eng.center = i + 1;
            }
            return;
        }
        self.eng.run(Act::OpenFile(file.to_path_buf()));
        if let Some(i) = self.eng.open_files.iter().position(|f| f.path == file) {
            self.eng.open_files[i].goto = Some((line, col));
        }
    }

    fn goto_here(&mut self, line: usize) {
        if let Some(f) = self.active.as_deref_mut() {
            f.goto = Some((line, 0));
        } else if let Some(f) = self.eng.center.checked_sub(1).and_then(|i| self.eng.open_files.get_mut(i)) {
            f.goto = Some((line, 0));
        }
    }

    fn places(&mut self, title: String, rows: Vec<Place>) {
        let rows = rows.into_iter().map(|p| (p.file, p.line as u32, p.col as u32, p.text)).collect();
        self.eng.run(Act::Dlg(Dlg::Refs(title, rows)));
    }

    fn say(&mut self, level: IdeLevel, msg: String) {
        let level = match level {
            IdeLevel::Info => Level::Info,
            IdeLevel::Warn => Level::Warn,
            IdeLevel::Success => Level::Success,
            IdeLevel::Error => Level::Error,
        };
        notify(level, msg);
    }

    fn show_completion(&mut self, file: &Path, start: usize, typed: &str, items: Vec<Suggestion>) {
        let _ = typed;
        let shown = items.clone();
        let done = self.with_file(file, |_, f| {
            f.comp = Some(Comp { items: items.iter().map(item_of).collect(), sel: 0, start, at: f.cursor });
        });
        if done.is_some() {
            self.eng.xf.x.cs.shown = shown;
        }
    }

    fn hide_completion(&mut self) {
        if let Some(f) = self.active.as_deref_mut() {
            f.comp = None;
        } else if let Some(f) = self.eng.center.checked_sub(1).and_then(|i| self.eng.open_files.get_mut(i)) {
            f.comp = None;
        }
    }

    fn save(&mut self, file: &Path) -> anyhow::Result<()> {
        self.with_file(file, |eng, f| eng.save_open_file(f));
        Ok(())
    }

    fn csharp_setup(&self) -> Option<crate::csharp::Setup> {
        self.eng.xf.x.cs.setup.clone().filter(|s| s.ready() && self.eng.xf.x.cs.is_cs)
    }

    fn csharp_project(&self) -> Option<PathBuf> {
        self.eng.proj.as_deref().and_then(crate::csharp::project_file)
    }

    fn handles(&self, path: &Path) -> bool {
        is_cs_path(path)
    }

    fn written(&mut self, file: &Path, old: &str, new: &str) {
        self.eng.record_text(file, old, new);
    }

    fn symbols_here(&self) -> Vec<(String, usize)> {
        let Some(c) = self.current() else { return Vec::new() };
        let syms = crate::ui::code::outline::symbols_of(&c.text, crate::ui::code::widget::Lang::Cs.style(&c.text), true);
        crate::ui::code::outline::marks_from(&syms).into_iter().map(|m| (m.name, m.line)).collect()
    }

    fn fallback(&mut self, index: usize, _tell: bool) -> bool {
        match self.current() {
            Some(c) => self.eng.show_symbol_docs(&c.text, index),
            None => false,
        }
    }

    fn openable(&self, file: &Path) -> bool {
        file.is_file() && self.eng.proj.as_deref().is_some_and(|root| file.starts_with(root))
    }
}

impl Engine {
    pub(super) fn with_ide<R>(&mut self, active: Option<&mut OpenFile>, op: impl FnOnce(&mut Ide, &mut Hosted) -> R) -> R {
        let mut ide = std::mem::take(&mut self.xf.x.cs.ide);
        let result = op(&mut ide, &mut Hosted { eng: self, active });
        self.xf.x.cs.ide = ide;
        result
    }
}

pub(super) struct ScriptChecker<'a> {
    pub eng: &'a Engine,
    pub style: crate::ember::Style,
}

impl crate::modules::shared::ide::Checker for ScriptChecker<'_> {
    fn check(&mut self, path: &Path, text: &str) -> Vec<crate::ember::Diag> {
        let options = super::lint_settings::options_for(self.eng.project().as_deref(), path);
        let mut diags = crate::ember::ide::lint_with(text, self.style, &self.eng.db, &self.eng.project_classes, &options);
        if let Some(project) = self.eng.project() {
            diags.extend(super::engine_lint::kiln_extra_diags(&project, path, text));
        }
        diags
    }
}
