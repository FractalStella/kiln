//! The Tasks, Snippets and Sizes tabs under the editor, and running a game's test scripts for the Tests tab.

use super::{Code, docks};
use crate::ember::engine_answers::Snippet;
use crate::modules::{Level, notify};
use crate::ui::theme;
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The sizes are counted again this often while they are shown.
const COUNT_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct CodeTools {
    output: Vec<String>,
    running: Option<std::sync::mpsc::Receiver<String>>,
    new_task: (String, String),
    new_snippet: (String, String, String),
    /// What × took away last and its place in the list, for Undo.
    removed_task: Option<(usize, Task)>,
    removed_snippet: Option<(usize, Snippet)>,
    sizes: Option<(Instant, PathBuf, Vec<(String, Metrics)>)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub name: String,
    pub command: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestResult {
    pub script: String,
    pub test: String,
    pub problems: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metrics {
    pub lines: usize,
    pub code: usize,
    pub comments: usize,
    pub functions: usize,
    pub longest: (String, usize),
    pub branches: usize,
}

pub fn metrics(text: &str) -> Metrics {
    let mut m = Metrics::default();
    let mut current: Option<(String, usize, usize)> = None;
    let lines: Vec<&str> = text.lines().collect();
    let close = |m: &mut Metrics, current: &Option<(String, usize, usize)>, end: usize| {
        if let Some((name, start, _)) = current {
            let length = end.saturating_sub(*start);
            if length > m.longest.1 {
                m.longest = (name.clone(), length);
            }
        }
    };
    let mut last_code = 0;
    for (i, line) in lines.iter().enumerate() {
        m.lines += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            m.comments += 1;
            continue;
        }
        m.code += 1;
        let top_level = !line.starts_with([' ', '\t']);
        if top_level && current.is_some() {
            close(&mut m, &current, last_code + 1);
            current = None;
        }
        let head = trimmed.trim_start_matches("static ");
        if let Some(rest) = head.strip_prefix("func ") {
            m.functions += 1;
            current = Some((rest.split('(').next().unwrap_or("").trim().to_string(), i, 0));
        }
        let word = trimmed.split([' ', '(', ':']).next().unwrap_or("");
        if matches!(word, "if" | "elif" | "for" | "while" | "match") {
            m.branches += 1;
        }
        m.branches += trimmed.matches(" and ").count() + trimmed.matches(" or ").count();
        last_code = i;
    }
    close(&mut m, &current, last_code + 1);
    m
}

fn tasks_file(project: &Path) -> PathBuf {
    project.join("kiln").join("tasks.json")
}

fn snippets_file(project: &Path) -> PathBuf {
    project.join("kiln").join("snippets.json")
}

pub fn read_tasks(project: &Path) -> Vec<Task> {
    std::fs::read(tasks_file(project)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn read_snippets(project: &Path) -> Vec<Snippet> {
    std::fs::read(snippets_file(project)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    crate::util::files::save_file(path, serde_json::to_vec_pretty(value)?).map_err(anyhow::Error::from)
}

pub fn run_task(project: &Path, task: &Task) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (folder, command, name) = (project.to_path_buf(), task.command.clone(), task.name.clone());
    std::thread::spawn(move || {
        let _working = crate::modules::working(format!("Task: {name}"));
        let mut shell = if cfg!(windows) {
            let mut c = crate::quiet_command::quiet_command("cmd");
            c.args(["/C", &command]);
            c
        } else {
            let mut c = crate::quiet_command::quiet_command("sh");
            c.args(["-c", &command]);
            c
        };
        let _ = tx.send(format!("$ {command}"));
        match shell.current_dir(&folder).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn() {
            Ok(child) => match child.wait_with_output() {
                Ok(out) => {
                    for line in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
                        let _ = tx.send(line.to_string());
                    }
                    let _ = tx.send(if out.status.success() { "Finished".to_string() } else { format!("Failed ({})", out.status) });
                }
                Err(e) => drop(tx.send(format!("Failed: {e}"))),
            },
            Err(e) => drop(tx.send(format!("Could not start it: {e}"))),
        }
    });
    rx
}

pub fn test_scripts(project: &Path) -> Vec<String> {
    let mut files = vec![];
    crate::util::files::files_into(
        project,
        &crate::util::files::not_source,
        &|p| p.extension().is_some_and(|x| x == "gd") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("test_")),
        &mut files,
    );
    let mut out: Vec<String> = files
        .iter()
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains("func test_")))
        .map(|p| format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/")))
        .collect();
    out.sort();
    out
}

pub fn test_runner(scripts: &[String]) -> String {
    let list: Vec<String> = scripts.iter().map(|s| serde_json::to_string(s).unwrap_or_default()).collect();
    format!(
        "extends RefCounted\nfunc run():\n\tvar tree = Engine.get_main_loop()\n\tvar out := []\n\tfor path in [{}]:\n\t\tvar made = load(path)\n\t\tif made == null:\n\t\t\tout.append([path, \"(load)\", [\"the script has errors\"]])\n\t\t\tcontinue\n\t\tfor m in made.get_script_method_list():\n\t\t\tvar name := str(m.name)\n\t\t\tif not name.begins_with(\"test_\"):\n\t\t\t\tcontinue\n\t\t\tvar t = made.new()\n\t\t\tif t is Node:\n\t\t\t\ttree.root.add_child(t)\n\t\t\tif t.has_method(\"before_each\"):\n\t\t\t\tt.before_each()\n\t\t\tt.call(name)\n\t\t\tif t.has_method(\"after_each\"):\n\t\t\t\tt.after_each()\n\t\t\tvar problems = t.get(\"_problems\") if \"_problems\" in t else []\n\t\t\tout.append([path, name, problems])\n\t\t\tif t is Node:\n\t\t\t\tt.free()\n\treturn JSON.stringify(out)\n",
        list.join(", ")
    )
}

pub fn read_test_results(reply: &str) -> Vec<TestResult> {
    serde_json::from_str::<Vec<(String, String, Vec<String>)>>(reply.trim())
        .unwrap_or_default()
        .into_iter()
        .map(|(script, test, problems)| TestResult { script, test, problems })
        .collect()
}

impl Code {
    pub(super) fn pump_task(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.tools.running else { return };
        loop {
            match rx.try_recv() {
                Ok(line) => self.tools.output.push(line),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.tools.running = None;
                    return;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    pub(super) fn tools_ui(&mut self, ui: &mut egui::Ui, panel: &str) {
        let Some(project) = self.root.clone() else { return };
        egui::ScrollArea::vertical().id_salt(("code_tools", panel)).auto_shrink([false, false]).show(ui, |ui| match panel {
            docks::TASKS => self.tasks_tab(ui, &project),
            docks::SNIPPETS => self.snippets_tab(ui, &project),
            _ => self.sizes_tab(ui, &project),
        });
    }

    /// The engine's answer about the game's test scripts, added to the Tests tab.
    pub(super) fn script_tests_done(&mut self, reply: &serde_json::Value) {
        let Some(result) = reply["result"].as_str() else {
            self.checks.problem = Some(reply["err"].as_str().unwrap_or("The engine did not answer").to_string());
            return;
        };
        let Some(root) = self.root.clone() else { return };
        for t in read_test_results(result) {
            let file = root.join(t.script.trim_start_matches("res://"));
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let line = text.lines().position(|l| l.trim_start().starts_with(&format!("func {}(", t.test))).unwrap_or(0);
            self.checks.tests.push(super::checks::TestResult {
                name: format!("{}  {}", t.script.trim_start_matches("res://"), t.test),
                passed: t.problems.is_empty(),
                skipped: false,
                message: t.problems.join("\n"),
                spot: Some((file, line)),
            });
        }
    }

    fn tasks_tab(&mut self, ui: &mut egui::Ui, project: &Path) {
        let mut tasks = read_tasks(project);
        let mut changed = false;
        let mut run: Option<Task> = None;
        let mut remove: Option<usize> = None;
        for (i, task) in tasks.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&task.name).strong());
                ui.label(RichText::new(&task.command).monospace().size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                if theme::sbtn(ui, "Run task").on_hover_text("Run this task's command in the project folder").clicked() {
                    run = Some(task.clone());
                }
                if crate::theme::icon_btn(ui, "delete", "Remove this task").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.tools.removed_task = Some((i, tasks.remove(i)));
            changed = true;
        }
        let name = self.tools.removed_task.as_ref().map(|(_, t)| t.name.clone());
        if name.is_some_and(|name| undo_removed(ui, &name))
            && let Some((i, task)) = self.tools.removed_task.take()
        {
            tasks.insert(i.min(tasks.len()), task);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.tools.new_task.0).hint_text("Name, e.g. Status").desired_width(120.0));
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.tools.new_task.1)
                    .hint_text("Command, e.g. git status")
                    .desired_width(260.0),
            );
            let (name, command) = self.tools.new_task.clone();
            if crate::theme::btn_if(ui, !name.trim().is_empty() && !command.trim().is_empty(), "Add task")
                .on_disabled_hover_text("Fill in both")
                .clicked()
            {
                tasks.push(Task { name: name.trim().into(), command: command.trim().into() });
                self.tools.new_task = Default::default();
                changed = true;
            }
        });
        if changed {
            if let Err(why) = write_json(&tasks_file(project), &tasks) {
                notify(Level::Error, format!("{why:#}"));
            }
        }
        if let Some(task) = run {
            self.tools.output.clear();
            self.tools.running = Some(run_task(project, &task));
        }
        ui.separator();
        for line in &self.tools.output {
            ui.label(RichText::new(line).monospace().size(crate::theme::text::BODY));
        }
    }

    fn snippets_tab(&mut self, ui: &mut egui::Ui, project: &Path) {
        let mut snippets = read_snippets(project);
        let mut changed = false;
        let mut remove = None;
        for (i, s) in snippets.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&s.word).strong());
                ui.label(RichText::new(s.body.replace('\n', " ⏎ ")).monospace().size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                if crate::theme::icon_btn(ui, "delete", "Remove this snippet").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.tools.removed_snippet = Some((i, snippets.remove(i)));
            changed = true;
        }
        let word = self.tools.removed_snippet.as_ref().map(|(_, s)| s.word.clone());
        if word.is_some_and(|word| undo_removed(ui, &word))
            && let Some((i, snippet)) = self.tools.removed_snippet.take()
        {
            snippets.insert(i.min(snippets.len()), snippet);
            changed = true;
        }
        ui.label(
            RichText::new("Type the word at the start of a line, then pick it from the list. Use Tab for indents.")
                .size(crate::theme::text::BODY)
                .color(theme::TEXT_MUTED),
        );
        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.tools.new_snippet.0).hint_text("Word, e.g. hp").desired_width(120.0));
        ui.add(
            crate::theme::kit::TextEdit::multiline(&mut self.tools.new_snippet.1)
                .hint_text("Code, e.g. var health := 100")
                .desired_rows(3)
                .desired_width(380.0)
                .font(egui::TextStyle::Monospace),
        );
        ui.add(
            crate::theme::kit::TextEdit::singleline(&mut self.tools.new_snippet.2)
                .hint_text("What it does (optional)")
                .desired_width(380.0),
        );
        let (word, body, about) = self.tools.new_snippet.clone();
        let ok = word.trim().chars().all(|c| c.is_alphanumeric() || c == '_') && !word.trim().is_empty() && !body.trim().is_empty();
        if crate::theme::btn_if(ui, ok, "Add snippet").on_disabled_hover_text("A one-word name and some code").clicked() {
            snippets.push(Snippet { word: word.trim().into(), body, about: about.trim().into() });
            self.tools.new_snippet = Default::default();
            changed = true;
        }
        if changed {
            if let Err(why) = write_json(&snippets_file(project), &snippets) {
                notify(Level::Error, format!("{why:#}"));
            }
        }
    }

    fn sizes_tab(&mut self, ui: &mut egui::Ui, project: &Path) {
        if self.tools.sizes.as_ref().is_none_or(|(at, root, _)| at.elapsed() > COUNT_EVERY || root != project) {
            self.tools.sizes = Some((Instant::now(), project.to_path_buf(), sizes(project)));
        }
        let Some((_, _, all)) = &self.tools.sizes else { return };
        let total: usize = all.iter().map(|a| a.1.code).sum();
        ui.label(
            RichText::new(crate::util::text::pl(format!("{} script(s), {total} line(s) of code", all.len()))).color(theme::TEXT_SECONDARY),
        );
        egui::Grid::new("code_sizes_grid").striped(true).num_columns(5).show(ui, |ui| {
            for head in ["Script", "Code", "Functions", "Longest function", "Branches"] {
                ui.label(RichText::new(head).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            }
            ui.end_row();
            for (name, m) in all {
                ui.label(name);
                ui.label(m.code.to_string());
                ui.label(m.functions.to_string());
                ui.label(if m.longest.1 > 0 {
                    crate::util::text::pl(format!("{} ({} line(s))", m.longest.0, m.longest.1))
                } else {
                    "-".into()
                });
                ui.label(m.branches.to_string());
                ui.end_row();
            }
        });
    }
}

/// The line that offers the last removed entry back. True when it was asked for.
fn undo_removed(ui: &mut egui::Ui, name: &str) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Removed {name}")).color(theme::TEXT_MUTED));
        theme::sbtn(ui, "Undo").on_hover_text("Put it back").clicked()
    })
    .inner
}

fn sizes(project: &Path) -> Vec<(String, Metrics)> {
    let mut files = crate::util::files::source_files(project, &["gd", "kn", "cs"]);
    files.sort();
    let name = |p: &Path| p.strip_prefix(project).unwrap_or(p).to_string_lossy().into_owned();
    files.iter().filter_map(|p| Some((name(p), metrics(&std::fs::read_to_string(p).ok()?)))).collect()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/tools/tests.rs"]
mod tests;
