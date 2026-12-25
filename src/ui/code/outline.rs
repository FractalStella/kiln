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
        Lang::Cs => return crate::csharp::outline::symbols(text),
        Lang::Ember => return crate::lang::dot_ember::outline(text),
        _ => {}
    }
    let style = lang.style(text);
    let (mut script, _) = crate::gdscript::parse_lenient(text, style);
    if style == crate::gdscript::Style::Cs {
        crate::gdscript::names::cs_to_gd(&mut script);
    }
    crate::gdscript::ide::symbols(&script)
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

pub fn mark_above(marks: &[Mark], line: usize) -> Option<String> {
    marks.iter().filter(|mark| mark.line <= line).max_by_key(|mark| mark.line).map(|mark| mark.name.clone())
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
