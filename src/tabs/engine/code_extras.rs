use super::*;
use eframe::egui::text::{LayoutJob, LayoutSection, TextFormat};
use eframe::egui::{pos2, vec2, Color32, FontId, Rect, RichText};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub struct CodeState {
    pub folds: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub bookmarks: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub carets: Vec<usize>,
    pub carets_for: PathBuf,
    pub scripts_open: bool,
    pub scripts_filter: String,
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

#[derive(Clone)]
pub(super) struct Mark {
    pub line: usize,
    pub name: String,
    pub color: Color32,
}

pub(super) fn symbols_of(text: &str, style: crate::ember::Style, real_cs: bool) -> crate::ember::ide::Syms {
    if real_cs {
        return crate::csharp::outline::symbols(text);
    }
    let (mut script, _) = crate::ember::parse_lenient(text, style);
    if style == crate::ember::Style::Cs {
        crate::ember::names::cs_to_gd(&mut script);
    }
    crate::ember::ide::symbols(&script)
}

fn marks_from(found: &crate::ember::ide::Syms) -> Vec<Mark> {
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

pub(super) fn mark_above(marks: &[Mark], line: usize) -> Option<String> {
    marks.iter().filter(|mark| mark.line <= line).max_by_key(|mark| mark.line).map(|mark| mark.name.clone())
}

pub(super) fn minimap_marks(ui: &egui::Ui, path: &Path, text: &str, style: crate::ember::Style, real_cs: bool) -> std::sync::Arc<Vec<Mark>> {
    let id: egui::Id = egui::Id::new(("minimap_marks", path));
    let key: u64 = super::ide_ui::hash_of(text);
    if let Some((had, marks)) = ui.data(|data| data.get_temp::<(u64, std::sync::Arc<Vec<Mark>>)>(id)) {
        if had == key {
            return marks;
        }
    }
    let marks: std::sync::Arc<Vec<Mark>> = std::sync::Arc::new(marks_from(&symbols_of(text, style, real_cs)));
    ui.data_mut(|data| data.insert_temp(id, (key, marks.clone())));
    marks
}

pub(super) fn block_end(lines: &[&str], header: usize) -> Option<usize> {
    let first: &str = lines.get(header)?;
    if first.trim().is_empty() {
        return None;
    }
    let base: usize = indent_of(first);
    let mut last: Option<usize> = None;
    for (at, line) in lines.iter().enumerate().skip(header + 1) {
        if line.trim().is_empty() {
            continue;
        }
        let closes: bool = matches!(line.trim(), "}" | "{");
        if indent_of(line) > base || (closes && indent_of(line) == base && line.trim() == "{" && at == header + 1) {
            last = Some(at);
        } else {
            break;
        }
    }
    last
}

pub(super) fn hidden_lines(text: &str, folds: &BTreeSet<usize>) -> BTreeSet<usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: BTreeSet<usize> = BTreeSet::new();
    for header in folds {
        if let Some(end) = block_end(&lines, *header) {
            out.extend(header + 1..=end);
        }
    }
    out
}

pub(super) fn hide_lines(job: &mut LayoutJob, hidden: &BTreeSet<usize>) {
    if hidden.is_empty() {
        return;
    }
    let mut ranges: Vec<(usize, usize)> = vec![];
    let mut start: usize = 0;
    for (line, part) in job.text.split('\n').enumerate() {
        let end: usize = (start + part.len() + 1).min(job.text.len());
        if hidden.contains(&line) && end > start {
            ranges.push((start, end));
        }
        start += part.len() + 1;
    }
    let tiny: TextFormat = TextFormat { font_id: FontId::monospace(0.5), color: Color32::TRANSPARENT, line_height: Some(0.01), ..Default::default() };
    let mut sections: Vec<LayoutSection> = vec![];
    for section in std::mem::take(&mut job.sections) {
        let (from, to): (usize, usize) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut cuts: Vec<usize> = vec![from, to];
        for (a, b) in &ranges {
            for edge in [*a, *b] {
                if edge > from && edge < to {
                    cuts.push(edge);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let inside: bool = ranges.iter().any(|(a, b)| pair[0] >= *a && pair[1] <= *b);
            sections.push(LayoutSection {
                leading_space: if pair[0] == from { section.leading_space } else { 0.0 },
                byte_range: pair[0].into()..pair[1].into(),
                format: if inside { tiny.clone() } else { section.format.clone() },
            });
        }
    }
    job.sections = sections;
}

pub(super) fn shift_marks(old: &str, new: &str, marks: &mut BTreeSet<usize>) {
    let (before, after): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    if before.len() == after.len() || marks.is_empty() {
        return;
    }
    let same: usize = before.iter().zip(&after).take_while(|(a, b)| a == b).count();
    let delta: isize = after.len() as isize - before.len() as isize;
    let moved: BTreeSet<usize> = marks
        .iter()
        .filter_map(|line| {
            if *line < same {
                Some(*line)
            } else if delta < 0 && *line < same + (-delta) as usize {
                None
            } else {
                Some((*line as isize + delta).max(0) as usize)
            }
        })
        .collect();
    *marks = moved;
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Op {
    Insert(String),
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

pub(super) fn apply_carets(text: &mut String, carets: &mut Vec<usize>, op: &Op) {
    let mut chars: Vec<char> = text.chars().collect();
    carets.sort_unstable();
    carets.dedup();
    let mut shift: isize = 0;
    for index in 0..carets.len() {
        let mut at: usize = (carets[index] as isize + shift).clamp(0, chars.len() as isize) as usize;
        match op {
            Op::Insert(added) => {
                let new: Vec<char> = added.chars().collect();
                let count: usize = new.len();
                chars.splice(at..at, new);
                at += count;
                shift += count as isize;
            }
            Op::Backspace => {
                if at > 0 {
                    chars.remove(at - 1);
                    at -= 1;
                    shift -= 1;
                }
            }
            Op::Delete => {
                if at < chars.len() {
                    chars.remove(at);
                    shift -= 1;
                }
            }
            Op::Left => at = at.saturating_sub(1),
            Op::Right => at = (at + 1).min(chars.len()),
            Op::Home => {
                while at > 0 && chars[at - 1] != '\n' {
                    at -= 1;
                }
            }
            Op::End => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            Op::Up | Op::Down => {
                let now: String = chars.iter().collect();
                let (line, column): (usize, usize) = ide_ui::line_col(&now, at);
                let target: usize = if *op == Op::Up { line.saturating_sub(1) } else { line + 1 };
                at = ide_ui::char_idx(&now, target, column);
            }
        }
        carets[index] = at;
    }
    carets.dedup();
    *text = chars.into_iter().collect();
}

pub(super) fn convert_indent(text: &str, to_tabs: bool, width: usize) -> String {
    let width: usize = width.max(1);
    text.split('\n')
        .map(|line| {
            let lead: usize = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
            let columns: usize = line.chars().take(lead).map(|c| if c == '\t' { width } else { 1 }).sum();
            let indent: String = if to_tabs { format!("{}{}", "\t".repeat(columns / width), " ".repeat(columns % width)) } else { " ".repeat(columns) };
            format!("{indent}{}", &line[lead..])
        })
        .collect::<Vec<String>>()
        .join("\n")
}

pub(super) fn trim_lines(text: &str) -> String {
    text.split('\n').map(|line| line.trim_end_matches([' ', '\t', '\r'])).collect::<Vec<&str>>().join("\n")
}

pub(super) fn external_command(template: &str, file: &Path, line: usize) -> Option<(String, Vec<String>)> {
    let mut parts: Vec<String> = template.split_whitespace().map(String::from).collect();
    if parts.is_empty() {
        return None;
    }
    if !template.contains("{file}") {
        parts.push("{file}".into());
    }
    let program: String = parts.remove(0);
    let args: Vec<String> = parts.iter().map(|part| part.replace("{file}", &file.display().to_string()).replace("{line}", &(line + 1).to_string())).collect();
    Some((program, args))
}

impl Engine {
    pub(super) fn open_external(&mut self, file: &Path, line: usize) -> bool {
        let template: String = self.xf.x.ep.prefs.external_editor.trim().to_string();
        let Some((program, args)) = external_command(&template, file, line) else { return false };
        let found = super::ide_pick::find_program(&program).unwrap_or_else(|| PathBuf::from(&program));
        match std::process::Command::new(&found).args(args).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                true
            }
            Err(error) => {
                notify(Level::Error, format!("Could not start {program}: {error}"));
                false
            }
        }
    }

    pub(super) fn toggle_bookmark(&mut self, path: &Path, line: usize) {
        let marks: &mut BTreeSet<usize> = self.xf.x.code.bookmarks.entry(path.to_path_buf()).or_default();
        if !marks.remove(&line) {
            marks.insert(line);
        }
    }

    pub(super) fn next_bookmark(&self, path: &Path, line: usize, forward: bool) -> Option<usize> {
        let marks: &BTreeSet<usize> = self.xf.x.code.bookmarks.get(path)?;
        if forward {
            marks.range(line + 1..).next().or_else(|| marks.iter().next()).copied()
        } else {
            marks.range(..line).next_back().or_else(|| marks.iter().next_back()).copied()
        }
    }

    pub(super) fn fold_all(&mut self, path: &Path, text: &str, fold: bool) {
        let lines: Vec<&str> = text.split('\n').collect();
        let all: BTreeSet<usize> = if fold { (0..lines.len()).filter(|at| indent_of(lines[*at]) == 0 && block_end(&lines, *at).is_some()).collect() } else { BTreeSet::new() };
        self.xf.x.code.folds.insert(path.to_path_buf(), all);
    }

    pub(super) fn unfold_at(&mut self, path: &Path, text: &str, line: usize) {
        let lines: Vec<&str> = text.split('\n').collect();
        if let Some(folds) = self.xf.x.code.folds.get_mut(path) {
            folds.retain(|header| !block_end(&lines, *header).is_some_and(|end| line > *header && line <= end));
        }
    }

    pub(super) fn multi_caret_keys(&mut self, ctx: &egui::Context, f: &mut OpenFile, id: egui::Id) {
        use egui::{Event, Key, Modifiers};
        if self.xf.x.code.carets_for != f.path {
            self.xf.x.code.carets.clear();
            self.xf.x.code.carets_for = f.path.clone();
        }
        for (key, step) in [(Key::ArrowUp, -1isize), (Key::ArrowDown, 1)] {
            if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::ALT, key)) {
                let mut all: Vec<usize> = self.xf.x.code.carets.clone();
                all.push(f.cursor);
                let edge: usize = if step < 0 { all.iter().copied().min().unwrap_or(f.cursor) } else { all.iter().copied().max().unwrap_or(f.cursor) };
                let (line, _) = ide_ui::line_col(&f.text, edge);
                let (_, column) = ide_ui::line_col(&f.text, f.cursor);
                let target: isize = line as isize + step;
                if target >= 0 && (target as usize) < f.text.split('\n').count() {
                    self.xf.x.code.carets.push(ide_ui::char_idx(&f.text, target as usize, column));
                }
                return;
            }
        }
        if self.xf.x.code.carets.is_empty() {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            self.xf.x.code.carets.clear();
            return;
        }
        let mut operations: Vec<Op> = vec![];
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                let operation: Option<Op> = match event {
                    Event::Text(added) | Event::Paste(added) => Some(Op::Insert(added.clone())),
                    Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.alt => match key {
                        Key::Backspace => Some(Op::Backspace),
                        Key::Delete => Some(Op::Delete),
                        Key::ArrowLeft => Some(Op::Left),
                        Key::ArrowRight => Some(Op::Right),
                        Key::ArrowUp => Some(Op::Up),
                        Key::ArrowDown => Some(Op::Down),
                        Key::Home => Some(Op::Home),
                        Key::End => Some(Op::End),
                        Key::Enter => Some(Op::Insert("\n".into())),
                        Key::Tab => Some(Op::Insert("\t".into())),
                        _ => None,
                    },
                    _ => None,
                };
                match operation {
                    Some(found) => {
                        operations.push(found);
                        false
                    }
                    None => true,
                }
            });
        });
        for operation in operations {
            let mut all: Vec<usize> = self.xf.x.code.carets.clone();
            all.push(f.cursor);
            all.sort_unstable();
            all.dedup();
            let main: usize = all.iter().position(|at| *at == f.cursor).unwrap_or(0);
            let before: usize = all.len();
            apply_carets(&mut f.text, &mut all, &operation);
            let index: usize = if all.len() == before { main } else { main.min(all.len().saturating_sub(1)) };
            f.cursor = all.get(index).copied().unwrap_or(0);
            self.xf.x.code.carets = all.into_iter().filter(|at| *at != f.cursor).collect();
            let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(f.cursor))));
            state.store(ctx, id);
        }
    }

    pub(super) fn code_more_menu(&mut self, ui: &mut egui::Ui, f: &mut OpenFile, selection: (usize, usize), acts: &mut Vec<Act>) {
        let width: usize = self.xf.x.ep.prefs.tab_size as usize;
        let (line, _) = ide_ui::line_col(&f.text, f.cursor);
        ui.menu_button("More ▾", |ui| {
            if ui.button("Fold all").clicked() {
                self.fold_all(&f.path, &f.text, true);
                ui.close();
            }
            if ui.button("Unfold all").clicked() {
                self.fold_all(&f.path, &f.text, false);
                ui.close();
            }
            ui.separator();
            if ui.add(egui::Button::new("Bookmark this line").shortcut_text("Ctrl+Alt+B")).clicked() {
                self.toggle_bookmark(&f.path, line);
                ui.close();
            }
            for (label, keys, forward) in [("Next bookmark", "Ctrl+B", true), ("Previous bookmark", "Ctrl+Shift+B", false)] {
                if ui.add(egui::Button::new(label).shortcut_text(keys)).clicked() {
                    if let Some(target) = self.next_bookmark(&f.path, line, forward) {
                        f.goto = Some((target, 0));
                    }
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Indent with tabs").clicked() {
                f.text = convert_indent(&f.text, true, width);
                ui.close();
            }
            if ui.button("Indent with spaces").clicked() {
                f.text = convert_indent(&f.text, false, width);
                ui.close();
            }
            if ui.button("Trim spaces at line ends").clicked() {
                f.text = trim_lines(&f.text);
                ui.close();
            }
            ui.separator();
            let selected: String = f.text.chars().skip(selection.0).take(selection.1 - selection.0).collect();
            if ui.add_enabled(!selected.trim().is_empty(), egui::Button::new("Work out the selection")).on_disabled_hover_text("Select some text first").on_hover_text("Replace a sum such as 60 * 60 * 24 with its result").clicked() {
                acts.push(Act::Call("evaluate", json!([selected]), Rk::Evaluated(f.path.clone(), selection.0, selection.1)));
                ui.close();
            }
            if ui.add_enabled(!self.xf.x.ep.prefs.external_editor.trim().is_empty(), egui::Button::new("Open in the external editor")).on_disabled_hover_text("Set an external editor in Preferences first").on_hover_text("Set the command in Editor settings, Text editor").clicked() {
                self.open_external(&f.path, line);
                ui.close();
            }
            if let Some(stand_in) = super::addons::editor_script(&f.text) {
                if ui.button("Run as an editor script").on_hover_text("Runs _run() on the open scene").clicked() {
                    acts.push(Act::Call("editor_script", json!([stand_in]), Rk::Toast));
                    ui.close();
                }
            }
            if ui.button("Online class reference").clicked() {
                let word: String = ide_word(&f.text, f.cursor);
                let page: String = if word.starts_with(|c: char| c.is_ascii_uppercase()) { format!("classes/class_{}.html", word.to_lowercase()) } else { "index.html".into() };
                super::panels::open_path(Path::new(&format!("https://docs.godotengine.org/en/stable/{page}")));
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut self.xf.x.code.scripts_open, "Script list");
            ui.label(RichText::new("Alt+click adds a caret. Ctrl+Alt+Up or Down adds one above or below. Esc keeps one.").size(11.0).color(theme::BONE3));
        });
    }

    pub(super) fn script_list(&mut self, ui: &mut egui::Ui, current: &Path, height: f32, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        let entries: Vec<super::scripts::ScriptEntry> = super::scripts::script_entries(&self.files);
        egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
            ui.set_width(180.0);
            ui.set_height(height);
            ui.vertical(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.code.scripts_filter).hint_text("Find a script").desired_width(f32::INFINITY));
                let wanted: String = self.xf.x.code.scripts_filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("ide_scripts").auto_shrink([false, false]).show(ui, |ui| {
                    for entry in &entries {
                        let relative: String = res_path(&project, &entry.path);
                        if !wanted.is_empty() && !relative.to_lowercase().contains(&wanted) {
                            continue;
                        }
                        let name: String = entry.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if ui.add(egui::Button::selectable(entry.path == current, RichText::new(name).size(12.0)).truncate()).on_hover_text(relative).clicked() {
                            acts.push(Act::OpenFile(entry.path.clone()));
                        }
                    }
                });
            });
        });
    }

    pub(super) fn minimap(ui: &mut egui::Ui, text: &str, current: usize, height: f32, marks: &[Mark]) -> Option<usize> {
        let (rect, response) = ui.allocate_exact_size(vec2(64.0, height), egui::Sense::click_and_drag());
        let lines: Vec<&str> = text.split('\n').collect();
        let step: f32 = (rect.height() / lines.len().max(1) as f32).min(3.0);
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 2.0, theme::INK1);
        for (at, line) in lines.iter().enumerate() {
            let y: f32 = rect.top() + at as f32 * step;
            if y > rect.bottom() {
                break;
            }
            let lead: f32 = indent_of(line) as f32 * 0.8;
            let length: f32 = line.trim().chars().count() as f32 * 0.8;
            if length > 0.0 {
                painter.rect_filled(Rect::from_min_size(pos2(rect.left() + 3.0 + lead, y), vec2(length.min(58.0 - lead).max(1.0), (step * 0.7).max(0.6))), 0.0, theme::BONE3.gamma_multiply(0.7));
            }
        }
        for mark in marks {
            let y: f32 = rect.top() + mark.line as f32 * step;
            if y > rect.bottom() {
                continue;
            }
            let length: f32 = (mark.name.chars().count() as f32 * 2.4).clamp(10.0, 56.0);
            painter.rect_filled(Rect::from_min_size(pos2(rect.left() + 3.0, y), vec2(length, step.max(2.0))), 0.0, mark.color);
        }
        if let Some(over) = response.hover_pos() {
            let line: usize = ((over.y - rect.top()) / step).max(0.0) as usize;
            if let Some(name) = mark_above(marks, line) {
                response.clone().on_hover_text_at_pointer(name);
            }
        }
        painter.rect_filled(Rect::from_min_size(pos2(rect.left(), rect.top() + current as f32 * step), vec2(rect.width(), step.max(2.0))), 0.0, theme::EMBER.gamma_multiply(0.7));
        let at = response.interact_pointer_pos()?;
        Some((((at.y - rect.top()) / step).max(0.0) as usize).min(lines.len().saturating_sub(1)))
    }
}

fn ide_word(text: &str, cursor: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut a: usize = cursor.min(chars.len());
    let mut b: usize = a;
    while a > 0 && is_word(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is_word(chars[b]) {
        b += 1;
    }
    chars[a..b].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_block_hides_its_body() {
        let text: &str = "func a():\n\tpass\n\n\tpass\nfunc b():\n\tpass";
        let folds: BTreeSet<usize> = [0].into_iter().collect();
        assert_eq!(hidden_lines(text, &folds).into_iter().collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn folded_rows_take_almost_no_height() {
        let ctx = egui::Context::default();
        let text: String = "func a():\n\tpass\n\tpass\n\tpass\nvar x = 1".into();
        let mut heights: Vec<f32> = vec![];
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for folds in [BTreeSet::new(), [0].into_iter().collect()] {
                let mut job = super::super::ide_ui::highlight(&text, crate::ember::Style::Gd, false, FontId::monospace(13.0));
                hide_lines(&mut job, &hidden_lines(&text, &folds));
                heights.push(ui.ctx().fonts_mut(|fonts| fonts.layout_job(job)).size().y);
            }
        });
        output.textures_delta.clear();
        assert!(heights[1] < heights[0] * 0.55, "{heights:?}");
    }

    #[test]
    fn every_caret_gets_the_same_edit() {
        let mut text: String = "aa\nbb".into();
        let mut carets: Vec<usize> = vec![2, 5];
        apply_carets(&mut text, &mut carets, &Op::Insert("!".into()));
        assert_eq!(text, "aa!\nbb!");
        assert_eq!(carets, vec![3, 7]);
        apply_carets(&mut text, &mut carets, &Op::Backspace);
        assert_eq!(text, "aa\nbb");
    }

    #[test]
    fn marks_move_with_the_lines() {
        let mut marks: BTreeSet<usize> = [0, 3].into_iter().collect();
        shift_marks("a\nb\nc\nd", "a\nnew\nb\nc\nd", &mut marks);
        assert_eq!(marks.into_iter().collect::<Vec<_>>(), vec![0, 4]);
    }

    #[test]
    fn indents_convert_both_ways() {
        assert_eq!(convert_indent("    a\n        b", true, 4), "\ta\n\t\tb");
        assert_eq!(convert_indent("\ta", false, 2), "  a");
    }
}
