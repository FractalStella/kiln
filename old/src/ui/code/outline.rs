use super::widget::Lang;
use eframe::egui::{self, Color32};
use std::path::Path;

#[derive(Clone)]
pub struct Mark {
    pub line: usize,
    pub name: String,
    pub color: Color32,
}

pub fn symbols_of(text: &str, lang: Lang) -> crate::gdscript::ide::Syms {
    match lang {
        Lang::Cs => crate::csharp::outline::symbols(text),
        Lang::CLike if has_class(text) => crate::csharp::outline::symbols(text),
        Lang::CLike => Default::default(),
        Lang::Ember => crate::lang::dot_ember::outline(text),
        Lang::Gd | Lang::Script | Lang::Plain => crate::gdscript::ide::symbols(&crate::gdscript::parse_lenient(text).0),
    }
}

/// A file built around a class (Java, JavaScript, C++) reads close enough to C#. The rest (Rust, Go, shaders, JSON) would give wrong names.
fn has_class(text: &str) -> bool {
    const BEFORE: &[&str] = &["export", "default", "public", "abstract", "final", "open"];
    text.lines()
        .any(|line| !line.starts_with(char::is_whitespace) && line.split_whitespace().find(|word| !BEFORE.contains(word)) == Some("class"))
}

pub fn marks_from(found: &crate::gdscript::ide::Syms) -> Vec<Mark> {
    use crate::gdscript::ide::SymKind;
    found
        .members
        .iter()
        .filter_map(|member| {
            let color: Color32 = match member.kind {
                SymKind::Func => crate::theme::TEXT_SECONDARY,
                SymKind::Class | SymKind::Enum => crate::theme::GROUP_6,
                SymKind::Signal => crate::theme::GROUP_7,
                _ => return None,
            };
            Some(Mark { line: member.line as usize, name: member.name.clone(), color })
        })
        .collect()
}

/// The innermost function or class whose text goes on at `line`, with its first line above it.
pub fn scope_over<'a>(marks: &'a [Mark], text: &str, line: usize) -> Option<&'a Mark> {
    let lines: Vec<&str> = text.lines().collect();
    let around = |mark: &&Mark| mark.line < line && super::fold::block_end(&lines, mark.line).is_some_and(|end| end >= line);
    marks.iter().filter(around).max_by_key(|mark| mark.line)
}

pub fn minimap_marks(ui: &egui::Ui, path: &Path, text: &str, lang: Lang) -> std::sync::Arc<Vec<Mark>> {
    let id: egui::Id = egui::Id::unique(("minimap_marks", path));
    let key: u64 = super::text::hash_of(text);
    if let Some((had, marks)) = ui.data(|data| data.get_temp::<(u64, std::sync::Arc<Vec<Mark>>)>(id)) {
        if had == key {
            return marks;
        }
    }
    let marks: std::sync::Arc<Vec<Mark>> = std::sync::Arc::new(marks_from(&symbols_of(text, lang)));
    ui.data_mut(|data| data.insert_temp(id, (key, marks.clone())));
    marks
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/outline/tests.rs"]
mod tests;
