use super::*;
use eframe::egui::RichText;
use serde::{Deserialize, Serialize};

#[derive(Default)]
pub struct CodeTools {
    pub open: bool,
    pub tab: u8,
    pub output: Vec<String>,
    pub running: Option<std::sync::mpsc::Receiver<String>>,
    pub tests: Vec<TestResult>,
    pub waiting_tests: Option<std::sync::mpsc::Receiver<String>>,
    pub new_task: (String, String),
    pub new_snippet: (String, String, String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub name: String,
    pub command: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snippet {
    pub word: String,
    pub body: String,
    #[serde(default)]
    pub about: String,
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

impl Engine {
    pub(super) fn code_tools_window(&mut self, ctx: &egui::Context) {
        let Some(project) = self.project() else { return };
        if let Some(rx) = &self.xf.x.tools.running {
            let mut done = false;
            loop {
                match rx.try_recv() {
                    Ok(line) => self.xf.x.tools.output.push(line),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        done = true;
                        break;
                    }
                }
            }
            if done {
                self.xf.x.tools.running = None;
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if let Some(rx) = &self.xf.x.tools.waiting_tests {
            if let Ok(reply) = rx.try_recv() {
                self.xf.x.tools.tests = read_test_results(&reply);
                self.xf.x.tools.waiting_tests = None;
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if !self.xf.x.tools.open {
            return;
        }
        let mut open = !theme::pressed_outside_windows(ctx);
        egui::Window::new("Code tools").open(&mut open).default_size([560.0, 420.0]).show(ctx, |ui| {
            theme::dialog_look(ui);
            theme::segmented(
                ui,
                &mut self.xf.x.tools.tab,
                &[
                    (0, "Tasks", "Commands you run often"),
                    (1, "Tests", "Run the game's test scripts"),
                    (2, "Stats", "Size of each script"),
                    (3, "Snippets", "Your own code snippets"),
                ],
            );
            ui.add_space(6.0);
            match self.xf.x.tools.tab {
                0 => self.tasks_tab(ui, &project),
                1 => self.tests_tab(ui, &project),
                2 => stats_tab(ui, &project),
                _ => self.snippets_tab(ui, &project),
            }
        });
        if !open {
            self.xf.x.tools.open = false;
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
                if theme::sbtn(ui, "×").on_hover_text("Remove this task").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            tasks.remove(i);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.x.tools.new_task.0).hint_text("name").desired_width(120.0));
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.xf.x.tools.new_task.1)
                    .hint_text("command, e.g. git status")
                    .desired_width(260.0),
            );
            let (name, command) = self.xf.x.tools.new_task.clone();
            if crate::theme::btn_if(ui, !name.trim().is_empty() && !command.trim().is_empty(), "Add")
                .on_disabled_hover_text("Fill in both")
                .clicked()
            {
                tasks.push(Task { name: name.trim().into(), command: command.trim().into() });
                self.xf.x.tools.new_task = Default::default();
                changed = true;
            }
        });
        if changed {
            if let Err(why) = write_json(&tasks_file(project), &tasks) {
                notify(Level::Error, format!("{why:#}"));
            }
        }
        if let Some(task) = run {
            self.xf.x.tools.output.clear();
            self.xf.x.tools.running = Some(run_task(project, &task));
        }
        ui.separator();
        egui::ScrollArea::vertical().id_salt("task_output").max_height(220.0).stick_to_bottom(true).show(ui, |ui| {
            for line in &self.xf.x.tools.output {
                ui.label(RichText::new(line).monospace().size(crate::theme::text::BODY));
            }
        });
    }

    fn tests_tab(&mut self, ui: &mut egui::Ui, project: &Path) {
        let scripts = test_scripts(project);
        ui.label(
            RichText::new(format!(
                "{} test scripts (files named test_*.gd with test_ functions; extend KilnTest for check())",
                scripts.len()
            ))
            .size(crate::theme::text::BODY)
            .color(theme::TEXT_MUTED),
        );
        let ready = self.host.as_ref().is_some_and(|h| h.is_ready()) && !scripts.is_empty() && self.xf.x.tools.waiting_tests.is_none();
        if crate::theme::btn_if(ui, ready, "Run the tests").on_disabled_hover_text("Needs test scripts and a started engine").clicked() {
            if let Some(host) = &mut self.host {
                self.xf.x.tools.waiting_tests = Some(host.eval(&test_runner(&scripts)));
            }
        }
        let tests = &self.xf.x.tools.tests;
        if !tests.is_empty() {
            let failed = tests.iter().filter(|t| !t.problems.is_empty()).count();
            ui.label(RichText::new(format!("{} passed, {failed} failed", tests.len() - failed)).color(if failed == 0 {
                theme::SUCCESS
            } else {
                theme::DANGER
            }));
        }
        egui::ScrollArea::vertical().id_salt("test_results").max_height(260.0).show(ui, |ui| {
            for t in tests {
                ui.horizontal(|ui| {
                    ui.label(if t.problems.is_empty() {
                        RichText::new("✓").color(theme::SUCCESS)
                    } else {
                        RichText::new("✗").color(theme::DANGER)
                    });
                    ui.label(format!("{}  {}", t.script.trim_start_matches("res://"), t.test));
                });
                for p in &t.problems {
                    ui.label(RichText::new(format!("    {p}")).size(crate::theme::text::BODY).color(theme::DANGER));
                }
            }
        });
    }

    fn snippets_tab(&mut self, ui: &mut egui::Ui, project: &Path) {
        let mut snippets = read_snippets(project);
        let mut changed = false;
        let mut remove = None;
        for (i, s) in snippets.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&s.word).strong());
                ui.label(RichText::new(s.body.replace('\n', " ⏎ ")).monospace().size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                if theme::sbtn(ui, "×").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            snippets.remove(i);
            changed = true;
        }
        ui.label(
            RichText::new("Type the word at the start of a line, then pick it from the list. Use Tab for indents.")
                .size(crate::theme::text::BODY)
                .color(theme::TEXT_MUTED),
        );
        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.x.tools.new_snippet.0).hint_text("word").desired_width(120.0));
        ui.add(
            crate::theme::kit::TextEdit::multiline(&mut self.xf.x.tools.new_snippet.1)
                .hint_text("code")
                .desired_rows(3)
                .desired_width(380.0)
                .font(egui::TextStyle::Monospace),
        );
        ui.add(
            crate::theme::kit::TextEdit::singleline(&mut self.xf.x.tools.new_snippet.2)
                .hint_text("what it is (optional)")
                .desired_width(380.0),
        );
        let (word, body, about) = self.xf.x.tools.new_snippet.clone();
        let ok = word.trim().chars().all(|c| c.is_alphanumeric() || c == '_') && !word.trim().is_empty() && !body.trim().is_empty();
        if crate::theme::btn_if(ui, ok, "Add snippet").on_disabled_hover_text("A one-word name and some code").clicked() {
            snippets.push(Snippet { word: word.trim().into(), body, about: about.trim().into() });
            self.xf.x.tools.new_snippet = Default::default();
            changed = true;
        }
        if changed {
            if let Err(why) = write_json(&snippets_file(project), &snippets) {
                notify(Level::Error, format!("{why:#}"));
            }
        }
    }
}

fn stats_tab(ui: &mut egui::Ui, project: &Path) {
    let mut files = crate::util::files::source_files(project, &["gd", "kn", "cs"]);
    files.sort();
    let all: Vec<(String, Metrics)> = files
        .iter()
        .filter_map(|p| {
            std::fs::read_to_string(p).ok().map(|t| (p.strip_prefix(project).unwrap_or(p).to_string_lossy().into_owned(), metrics(&t)))
        })
        .collect();
    let total: usize = all.iter().map(|a| a.1.code).sum();
    ui.label(RichText::new(format!("{} scripts, {total} lines of code", all.len())).color(theme::TEXT_SECONDARY));
    egui::ScrollArea::vertical().id_salt("code_stats").max_height(300.0).show(ui, |ui| {
        egui::Grid::new("code_stats_grid").striped(true).num_columns(5).show(ui, |ui| {
            for head in ["Script", "Code", "Functions", "Longest function", "Branches"] {
                ui.label(RichText::new(head).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            }
            ui.end_row();
            for (name, m) in &all {
                ui.label(name);
                ui.label(m.code.to_string());
                ui.label(m.functions.to_string());
                ui.label(if m.longest.1 > 0 { format!("{} ({} lines)", m.longest.0, m.longest.1) } else { "-".into() });
                ui.label(m.branches.to_string());
                ui.end_row();
            }
        });
    });
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/code_tools/tests.rs"]
mod tests;
