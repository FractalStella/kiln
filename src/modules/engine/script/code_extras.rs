use super::*;
use eframe::egui::text::{LayoutJob, LayoutSection, TextFormat};
use eframe::egui::{Color32, FontId, Rect, RichText, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet};
pub(super) use crate::ui::code::{carets::*, drag::*, fold::*, outline::*, refactor::*, spelling::*};
pub(super) use crate::ui::code::text::{convert_indent, ide_word, trim_lines};

#[derive(Clone, Default)]
pub struct CodeState {
    pub folds: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub bookmarks: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub carets: Vec<usize>,
    pub carets_for: PathBuf,
    pub scripts_open: bool,
    pub scripts_filter: String,
    pub split: Option<PathBuf>,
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
    let args: Vec<String> =
        parts.iter().map(|part| part.replace("{file}", &file.display().to_string()).replace("{line}", &(line + 1).to_string())).collect();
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
        let all: BTreeSet<usize> = if fold {
            (0..lines.len()).filter(|at| indent_of(lines[*at]) == 0 && block_end(&lines, *at).is_some()).collect()
        } else {
            BTreeSet::new()
        };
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
                let edge: usize =
                    if step < 0 { all.iter().copied().min().unwrap_or(f.cursor) } else { all.iter().copied().max().unwrap_or(f.cursor) };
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

    pub(super) fn code_more_menu(
        &mut self,
        ui: &mut egui::Ui,
        f: &mut OpenFile,
        selection: (usize, usize),
        acts: &mut Vec<Act>,
        (convert_name, convert, go_to_line): (&str, &mut bool, &mut bool),
    ) {
        let width: usize = self.xf.x.ep.prefs.tab_size as usize;
        let (line, _) = ide_ui::line_col(&f.text, f.cursor);
        ui.menu_button("More ▾", |ui| {
            if ui.add(egui::Button::new("Go to line").shortcut_text("Ctrl+G")).clicked() {
                *go_to_line = true;
                ui.close();
            }
            if ui.button(convert_name).on_hover_text("Rewrite this script in the other style").clicked() {
                *convert = true;
                ui.close();
            }
            ui.separator();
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
            if ui
                .add_enabled(!selected.trim().is_empty(), egui::Button::new("Work out the selection"))
                .on_disabled_hover_text("Select some text first")
                .on_hover_text("Replace a sum such as 60 * 60 * 24 with its result")
                .clicked()
            {
                acts.push(Act::Call("evaluate", json!([selected]), Rk::Evaluated(f.path.clone(), selection.0, selection.1)));
                ui.close();
            }
            let gd = Engine::style_of(f) == crate::ember::Style::Gd && f.kind != FKind::Cs;
            if ui
                .add_enabled(gd && !selected.trim().is_empty(), egui::Button::new("Make a function from the selection"))
                .on_disabled_hover_text("Select whole lines inside a function of a GDScript-style script")
                .clicked()
            {
                let mut n = 1;
                while f.text.contains(&format!("func extracted_{n}(")) {
                    n += 1;
                }
                match extract_function(&f.text, selection.0, selection.1, &format!("extracted_{n}")) {
                    Ok(next) => {
                        f.text = next;
                        crate::tabs::notify(crate::tabs::Level::Info, format!("Made extracted_{n}(). Rename it with F2"));
                    }
                    Err(why) => crate::tabs::notify(crate::tabs::Level::Warn, why),
                }
                ui.close();
            }
            ui.menu_button("Show another script beside it", |ui| {
                let others: Vec<PathBuf> = self.open_files.iter().map(|o| o.path.clone()).filter(|p| *p != f.path).collect();
                if others.is_empty() {
                    ui.label("Open a second script first");
                }
                for other in others {
                    let name = other.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if ui.selectable_label(self.xf.x.code.split.as_ref() == Some(&other), name).clicked() {
                        self.xf.x.code.split = Some(other);
                        ui.close();
                    }
                }
                if self.xf.x.code.split.is_some() && ui.button("Close the side view").clicked() {
                    self.xf.x.code.split = None;
                    ui.close();
                }
            });
            if ui
                .add_enabled(!self.xf.x.ep.prefs.external_editor.trim().is_empty(), egui::Button::new("Open in the external editor"))
                .on_disabled_hover_text("Set an external editor in Preferences first")
                .on_hover_text("Set the command in Editor settings, Text editor")
                .clicked()
            {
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
                let page: String = if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                    format!("classes/class_{}.html", word.to_lowercase())
                } else {
                    "index.html".into()
                };
                super::panels::open_path(Path::new(&format!("https://docs.godotengine.org/en/stable/{page}")));
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut self.xf.x.code.scripts_open, "Script list");
        });
    }

    pub(super) fn script_list(&mut self, ui: &mut egui::Ui, current: &Path, height: f32, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        let entries: Vec<super::scripts::ScriptEntry> = super::scripts::script_entries(&self.files);
        egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
            ui.set_width(180.0);
            ui.set_height(height);
            ui.vertical(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.xf.x.code.scripts_filter).hint_text("Find a script").desired_width(f32::INFINITY),
                );
                let wanted: String = self.xf.x.code.scripts_filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("ide_scripts").auto_shrink([false, false]).show(ui, |ui| {
                    for entry in &entries {
                        let relative: String = res_path(&project, &entry.path);
                        if !wanted.is_empty() && !relative.to_lowercase().contains(&wanted) {
                            continue;
                        }
                        let name: String = entry.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if ui
                            .add(egui::Button::selectable(entry.path == current, RichText::new(name).size(12.0)).truncate())
                            .on_hover_text(relative)
                            .clicked()
                        {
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
                painter.rect_filled(
                    Rect::from_min_size(pos2(rect.left() + 3.0 + lead, y), vec2(length.min(58.0 - lead).max(1.0), (step * 0.7).max(0.6))),
                    0.0,
                    theme::BONE3.gamma_multiply(0.7),
                );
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
        painter.rect_filled(
            Rect::from_min_size(pos2(rect.left(), rect.top() + current as f32 * step), vec2(rect.width(), step.max(2.0))),
            0.0,
            theme::EMBER.gamma_multiply(0.7),
        );
        let at = response.interact_pointer_pos()?;
        Some((((at.y - rect.top()) / step).max(0.0) as usize).min(lines.len().saturating_sub(1)))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/code_extras/tests.rs"]
mod tests;

