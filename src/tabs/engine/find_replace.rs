use super::*;
use eframe::egui::{vec2, Color32, RichText};

#[derive(Default)]
pub struct FindReplace {
    pub open: bool,
    pub find: String,
    pub replace: String,
    pub whole_word: bool,
    pub case: bool,
    pub hits: Vec<(PathBuf, usize, String)>,
    pub msg: String,
}

fn text_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        let name: String = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "builds" || (path.is_dir() && matches!(name.as_str(), "bin" | "obj")) {
            continue;
        }
        if path.is_dir() {
            text_files(&path, out);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("gd" | "cs" | "csproj" | "tscn" | "tres" | "kn" | "gdshader" | "cfg" | "json" | "txt" | "md" | "csv")) {
            out.push(path);
        }
    }
}

fn matches_at(line: &str, find: &str, case: bool, whole: bool) -> Vec<usize> {
    let (haystack, needle): (String, String) = if case { (line.to_string(), find.to_string()) } else { (line.to_lowercase(), find.to_lowercase()) };
    let mut found: Vec<usize> = Vec::new();
    let mut from: usize = 0;
    while let Some(at) = haystack[from..].find(&needle) {
        let start: usize = from + at;
        let end: usize = start + needle.len();
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let before_ok: bool = !whole || !haystack[..start].chars().last().is_some_and(word);
        let after_ok: bool = !whole || !haystack[end..].chars().next().is_some_and(word);
        if before_ok && after_ok {
            found.push(start);
        }
        from = end.max(start + 1);
        if from >= haystack.len() {
            break;
        }
    }
    found
}

pub fn replace_in(text: &str, find: &str, replace: &str, case: bool, whole: bool) -> (String, usize) {
    let mut out: String = String::new();
    let mut count: usize = 0;
    for piece in text.split_inclusive('\n') {
        let at: Vec<usize> = matches_at(piece, find, case, whole);
        if at.is_empty() {
            out.push_str(piece);
            continue;
        }
        let mut last: usize = 0;
        for start in at {
            out.push_str(&piece[last..start]);
            out.push_str(replace);
            last = start + find.len();
            count += 1;
        }
        out.push_str(&piece[last..]);
    }
    (out, count)
}

impl Engine {
    pub(super) fn find_replace_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.find_replace.open {
            return;
        }
        let Some(project) = self.project() else { return };
        let mut state: FindReplace = std::mem::take(&mut self.xf.x.find_replace);
        let mut open: bool = true;
        let (mut search, mut do_replace): (bool, bool) = (false, false);
        let mut goto: Option<(PathBuf, usize)> = None;
        egui::Window::new("Find and replace in the project").open(&mut open).default_size(vec2(620.0, 460.0)).show(ctx, |ui| { theme::dialog_look(ui);
            ui.horizontal(|ui| {
                crate::forge_ui::left_label(ui, "Find", 70.0, theme::ROW_H, theme::BONE2);
                let r = ui.add(egui::TextEdit::singleline(&mut state.find).desired_width(300.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    search = true;
                }
                if theme::sbtn(ui, "Find all").clicked() {
                    search = true;
                }
            });
            ui.horizontal(|ui| {
                crate::forge_ui::left_label(ui, "Replace with", 70.0, theme::ROW_H, theme::BONE2);
                ui.add(egui::TextEdit::singleline(&mut state.replace).desired_width(300.0));
                ui.add_enabled_ui(!state.hits.is_empty(), |ui| {
                    if theme::sbtn(ui, "Replace all").on_hover_text("Changes every match in every file listed. Files are written straight away, so commit first.").clicked() {
                        do_replace = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.case, "Match case");
                ui.checkbox(&mut state.whole_word, "Whole words");
                ui.label(RichText::new(&state.msg).size(11.5).color(theme::BONE2));
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (path, line, text) in state.hits.iter().take(500) {
                    let name: String = path.strip_prefix(&project).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    ui.horizontal(|ui| {
                        if ui.link(format!("{name}:{}", line + 1)).clicked() {
                            goto = Some((path.clone(), *line));
                        }
                        ui.label(RichText::new(text.trim()).monospace().size(11.0).color(Color32::from_gray(170)));
                    });
                }
                if state.hits.len() > 500 {
                    ui.label(format!("and {} more", state.hits.len() - 500));
                }
            });
        });
        if search && !state.find.is_empty() {
            let mut files: Vec<PathBuf> = Vec::new();
            text_files(&project, &mut files);
            files.sort();
            state.hits.clear();
            for path in files {
                let Ok(content) = std::fs::read_to_string(&path) else { continue };
                for (index, line) in content.lines().enumerate() {
                    if !matches_at(line, &state.find, state.case, state.whole_word).is_empty() {
                        state.hits.push((path.clone(), index, line.to_string()));
                    }
                }
            }
            state.msg = format!("{} match{}", state.hits.len(), if state.hits.len() == 1 { "" } else { "es" });
        }
        if do_replace && !state.find.is_empty() {
            let mut files: Vec<PathBuf> = state.hits.iter().map(|h| h.0.clone()).collect();
            files.dedup();
            let (mut total, mut changed): (usize, usize) = (0, 0);
            for path in files {
                let Ok(content) = std::fs::read_to_string(&path) else { continue };
                let (edited, count) = replace_in(&content, &state.find, &state.replace, state.case, state.whole_word);
                if count > 0 && std::fs::write(&path, edited).is_ok() {
                    total += count;
                    changed += 1;
                }
            }
            state.hits.clear();
            state.msg = format!("Replaced {total} in {changed} file{}", if changed == 1 { "" } else { "s" });
        }
        state.open = open;
        self.xf.x.find_replace = state;
        if let Some((path, line)) = goto {
            self.run(Act::OpenAt(path, line as u32, 0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csharp_scripts_are_searched_but_build_folders_are_not() {
        let dir = std::env::temp_dir().join(format!("kiln-find-cs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("obj")).unwrap();
        std::fs::write(dir.join("A.cs"), "class A {}").unwrap();
        std::fs::write(dir.join("obj/B.cs"), "class B {}").unwrap();
        let mut found = vec![];
        text_files(&dir, &mut found);
        assert_eq!(found, vec![dir.join("A.cs")]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn replaces_whole_words_and_keeps_case_rules() {
        let (out, n) = replace_in("speed = speed_max + Speed\nspeed\n", "speed", "pace", false, true);
        assert_eq!(out, "pace = speed_max + pace\npace\n");
        assert_eq!(n, 3);
        let (out2, n2) = replace_in("a Speed speed", "speed", "x", true, false);
        assert_eq!((out2.as_str(), n2), ("a Speed x", 1));
    }
}
