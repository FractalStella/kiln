use super::*;
#[cfg(test)]
use crate::ui::code::carets::{Op, apply_carets};
pub(super) use crate::ui::code::text::{convert_indent, ide_word, trim_lines};
pub(super) use crate::ui::code::{drag::*, fold::*, outline::*, refactor::*, spelling::*};
#[cfg(test)]
use eframe::egui::FontId;
use eframe::egui::RichText;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub struct CodeState {
    pub folds: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub bookmarks: BTreeMap<PathBuf, BTreeSet<usize>>,
    pub carets: Vec<usize>,
    pub carets_for: PathBuf,
    pub addons: bool,
    pub scripts_open: bool,
    pub scripts_filter: String,
    pub split: Option<PathBuf>,
}

impl Default for CodeState {
    fn default() -> Self {
        CodeState {
            folds: BTreeMap::new(),
            bookmarks: BTreeMap::new(),
            carets: vec![],
            carets_for: PathBuf::new(),
            addons: false,
            scripts_open: true,
            scripts_filter: String::new(),
            split: None,
        }
    }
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
        // Not quiet_command: the editor may be a terminal program that needs its console.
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
        crate::theme::kit::menu_button(ui, "More ▾", |ui| {
            if ui.add(crate::theme::kit::Button::new("Go to line").shortcut_text("Ctrl+G")).clicked() {
                *go_to_line = true;
                ui.close();
            }
            if crate::suite::reachable("code")
                && crate::theme::btn(ui, "Open in Code").on_hover_text("Edit, run and debug this file in the Code module").clicked()
            {
                if let Some(root) = self.project() {
                    {
                        crate::modules::mailbox::post("code", "goto", format!("{}\n{}\n{}", line, (&root).display(), (&f.path).display()));
                        crate::modules::request_tab("code");
                    }
                }
                ui.close();
            }
            if crate::theme::btn_any(ui, convert_name).on_hover_text("Rewrite this script in the other style").clicked() {
                *convert = true;
                ui.close();
            }
            ui.separator();
            if crate::theme::btn(ui, "Fold all").clicked() {
                self.fold_all(&f.path, &f.text, true);
                ui.close();
            }
            if crate::theme::btn(ui, "Unfold all").clicked() {
                self.fold_all(&f.path, &f.text, false);
                ui.close();
            }
            ui.separator();
            if ui.add(crate::theme::kit::Button::new("Bookmark this line").shortcut_text("Ctrl+Alt+B")).clicked() {
                self.toggle_bookmark(&f.path, line);
                ui.close();
            }
            for (label, keys, forward) in [("Next bookmark", "Ctrl+B", true), ("Previous bookmark", "Ctrl+Shift+B", false)] {
                if ui.add(crate::theme::kit::Button::new(label).shortcut_text(keys)).clicked() {
                    if let Some(target) = self.next_bookmark(&f.path, line, forward) {
                        f.goto = Some((target, 0));
                    }
                    ui.close();
                }
            }
            ui.separator();
            if crate::theme::btn(ui, "Indent with tabs").clicked() {
                f.text = convert_indent(&f.text, true, width);
                ui.close();
            }
            if crate::theme::btn(ui, "Indent with spaces").clicked() {
                f.text = convert_indent(&f.text, false, width);
                ui.close();
            }
            if crate::theme::btn(ui, "Trim spaces at line ends").clicked() {
                f.text = trim_lines(&f.text);
                ui.close();
            }
            ui.separator();
            let selected: String = f.text.chars().skip(selection.0).take(selection.1 - selection.0).collect();
            if crate::theme::btn_if(ui, !selected.trim().is_empty(), "Work out the selection")
                .on_disabled_hover_text("Select some text first")
                .on_hover_text("Replace a sum such as 60 * 60 * 24 with its result")
                .clicked()
            {
                acts.push(Act::Call("evaluate", json!([selected]), Rk::Evaluated(f.path.clone(), selection.0, selection.1)));
                ui.close();
            }
            let gd = Engine::style_of(f) == crate::ember::Style::Gd && f.kind != FKind::Cs;
            if crate::theme::btn_if(ui, gd && !selected.trim().is_empty(), "Make a function from the selection")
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
                        crate::modules::notify(crate::modules::Level::Info, format!("Made extracted_{n}(). Rename it with F2"));
                    }
                    Err(why) => crate::modules::notify(crate::modules::Level::Warn, format!("{why:#}")),
                }
                ui.close();
            }
            crate::theme::kit::menu_button(ui, "Show another script beside it", |ui| {
                let others: Vec<PathBuf> = self.open_files.iter().map(|o| o.path.clone()).filter(|p| *p != f.path).collect();
                if others.is_empty() {
                    ui.label("Open a second script first");
                }
                for other in others {
                    let name = other.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if crate::theme::kit::selectable_label(ui, self.xf.x.code.split.as_ref() == Some(&other), name).clicked() {
                        self.xf.x.code.split = Some(other);
                        ui.close();
                    }
                }
                if self.xf.x.code.split.is_some() && crate::theme::btn(ui, "Close the side view").clicked() {
                    self.xf.x.code.split = None;
                    ui.close();
                }
            });
            if crate::theme::btn_if(ui, !self.xf.x.ep.prefs.external_editor.trim().is_empty(), "Open in the external editor")
                .on_disabled_hover_text("Set an external editor first: Editor settings, Text editor")
                .on_hover_text("Set the command in Editor settings, Text editor")
                .clicked()
            {
                self.open_external(&f.path, line);
                ui.close();
            }
            if let Some(stand_in) = super::addons::editor_script(&f.text) {
                if crate::theme::btn(ui, "Run as an editor script").on_hover_text("Runs _run() on the open scene").clicked() {
                    acts.push(Act::Call("editor_script", json!([stand_in]), Rk::Toast));
                    ui.close();
                }
            }
            if crate::theme::btn(ui, "Online class reference").clicked() {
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
            crate::theme::kit::checkbox(ui, &mut self.xf.x.code.scripts_open, "Script list");
        });
    }

    pub(super) fn script_list(&mut self, ui: &mut egui::Ui, current: &Path, height: f32, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        let entries: Vec<super::scripts::ScriptEntry> =
            super::scripts::user_scripts(&project, super::scripts::script_entries(&self.files), self.xf.x.code.addons);
        egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
            ui.set_width(180.0);
            ui.set_height(height);
            ui.vertical(|ui| {
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.xf.x.code.scripts_filter)
                        .hint_text("Find a script")
                        .desired_width(f32::INFINITY),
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
                            .add(
                                crate::theme::kit::Button::selectable(
                                    entry.path == current,
                                    RichText::new(name).size(crate::theme::text::BODY),
                                )
                                .truncate(),
                            )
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
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/code_extras/tests.rs"]
mod tests;
