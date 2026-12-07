use eframe::egui::{self, Color32};
use std::path::Path;

#[derive(Clone)]
pub struct Mark {
    pub line: usize,
    pub name: String,
    pub color: Color32,
}

pub fn symbols_of(text: &str, style: crate::ember::Style, real_cs: bool) -> crate::ember::ide::Syms {
    if real_cs {
        return crate::csharp::outline::symbols(text);
    }
    let (mut script, _) = crate::ember::parse_lenient(text, style);
    if style == crate::ember::Style::Cs {
        crate::ember::names::cs_to_gd(&mut script);
    }
    crate::ember::ide::symbols(&script)
}

pub fn marks_from(found: &crate::ember::ide::Syms) -> Vec<Mark> {
    use crate::ember::ide::SymKind;
    found
        .members
        .iter()
        .filter_map(|member| {
            let color: Color32 = match member.kind {
                SymKind::Func => Color32::from_rgb(235, 220, 170),
                SymKind::Class | SymKind::Enum => Color32::from_rgb(110, 175, 240),
                SymKind::Signal => Color32::from_rgb(190, 150, 230),
                _ => return None,
            };
            Some(Mark { line: member.line as usize, name: member.name.clone(), color })
        })
        .collect()
}

pub fn mark_above(marks: &[Mark], line: usize) -> Option<String> {
    marks.iter().filter(|mark| mark.line <= line).max_by_key(|mark| mark.line).map(|mark| mark.name.clone())
}

pub fn minimap_marks(ui: &egui::Ui, path: &Path, text: &str, style: crate::ember::Style, real_cs: bool) -> std::sync::Arc<Vec<Mark>> {
    let id: egui::Id = egui::Id::unique(("minimap_marks", path));
    let key: u64 = super::text::hash_of(text);
    if let Some((had, marks)) = ui.data(|data| data.get_temp::<(u64, std::sync::Arc<Vec<Mark>>)>(id)) {
        if had == key {
            return marks;
        }
    }
    let marks: std::sync::Arc<Vec<Mark>> = std::sync::Arc::new(marks_from(&symbols_of(text, style, real_cs)));
    ui.data_mut(|data| data.insert_temp(id, (key, marks.clone())));
    marks
}
