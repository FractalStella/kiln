use super::{Code, docks, run, tools, tree};
use crate::ui::background::{self, Pending, done};
use crate::ui::code::git::{self, BlameLine};
use crate::ui::code::text::hash_of;
use crate::ui::theme;
use eframe::egui::{self, RichText};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// What to do when no tests were found.
const NO_TESTS: &str = "Name a script test_*.gd, extend KilnTest and give it functions that start with test_";
/// In a folder that is no game, a test script would not be run either.
const NOT_TESTABLE: &str = "Open the folder of a game or of a C# project to run its tests";

#[derive(Clone, Debug, PartialEq)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub skipped: bool,
    pub message: String,
    pub spot: Option<(PathBuf, usize)>,
}

#[derive(Default)]
pub struct Checks {
    /// The committed text of the files looked at; None for a file git does not have.
    heads: HashMap<PathBuf, Option<String>>,
    head_job: Option<Pending<(PathBuf, Option<String>)>>,
    /// The text the gutter marks of a file were made for.
    marked: HashMap<PathBuf, u64>,
    pub blame_on: bool,
    blames: HashMap<PathBuf, BTreeMap<u32, BlameLine>>,
    blaming: Option<Pending<(PathBuf, BTreeMap<u32, BlameLine>)>>,
    pub tests: Vec<TestResult>,
    pub testing: Option<run::Runner>,
    pub test_lines: Vec<String>,
    /// The game's test scripts, while they are looked for.
    scripts_job: Option<Pending<Vec<String>>>,
    /// The results of `dotnet test` and of the test scripts, while each test's line is looked for.
    results_job: Option<Pending<Vec<TestResult>>>,
    pub(super) script_results: Option<Pending<Vec<TestResult>>>,
    /// Why some of the tests could not run: `dotnet test` and the test scripts can each fail.
    pub problems: Vec<String>,
    /// Nothing went wrong, there is only nothing to run.
    no_tests: Option<&'static str>,
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    let end = tag[at..].find('"')?;
    Some(unescape(&tag[at..at + end]))
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub fn parse_trx(xml: &str) -> Vec<TestResult> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<UnitTestResult ") {
        rest = &rest[at..];
        let tag_end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        let closes = tag.ends_with('/');
        let body_end = if closes { tag_end } else { rest.find("</UnitTestResult>").unwrap_or(tag_end) };
        let body = &rest[tag_end.min(body_end)..body_end];
        let name = attr(tag, "testName").unwrap_or_default();
        let outcome = attr(tag, "outcome").unwrap_or_default();
        let message = body
            .find("<Message>")
            .and_then(|m| body[m + 9..].find("</Message>").map(|e| unescape(body[m + 9..m + 9 + e].trim())))
            .unwrap_or_default();
        out.push(TestResult { name, passed: outcome == "Passed", skipped: outcome == "NotExecuted", message, spot: None });
        rest = &rest[body_end.max(1)..];
    }
    out
}

pub fn method_of(test: &str) -> &str {
    let base = test.split('(').next().unwrap_or(test);
    base.rsplit('.').next().unwrap_or(base).trim()
}

pub fn find_method(text: &str, method: &str) -> Option<usize> {
    if method.is_empty() {
        return None;
    }
    text.lines().position(|l| {
        let t = l.trim_start();
        let Some(at) = t.find(method) else { return false };
        let after = t[at + method.len()..].trim_start();
        let before_ok = at == 0 || !t[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
        before_ok
            && after.starts_with('(')
            && (t.contains("void ") || t.contains("Task") || t.starts_with("public ") || t.starts_with("fn "))
    })
}

impl Code {
    pub(super) fn refresh_git(&mut self) {
        let Some(d) = self.docs.get(self.cur) else { return };
        let path = d.path.clone();
        let h = hash_of(&d.text);
        if let Some(Some((file, head))) = done(&mut self.checks.head_job) {
            self.checks.marked.remove(&file);
            self.checks.heads.insert(file, head);
        }
        if !self.checks.heads.contains_key(&path) && self.checks.head_job.is_none() {
            let file = path.clone();
            self.checks.head_job = Some(background::start(move || {
                let head = git::head_text(&file);
                (file, head)
            }));
        }
        // Until the committed text is there, the marks stay as they were.
        if let Some(head) = self.checks.heads.get(&path)
            && self.checks.marked.insert(path, h) != Some(h)
        {
            let d = &mut self.docs[self.cur];
            d.git = head.as_ref().map(|head| git::line_marks(head, &d.text)).unwrap_or_default();
        }
        self.refresh_notes();
    }

    pub(super) fn git_saved(&mut self, path: &Path) {
        self.checks.heads.remove(path);
        self.checks.blames.remove(path);
        // They may have read what was there before.
        self.checks.head_job = None;
        self.checks.blaming = None;
    }

    fn refresh_notes(&mut self) {
        let Some(d) = self.docs.get(self.cur) else { return };
        let path = d.path.clone();
        let mut notes: BTreeMap<u32, (String, egui::Color32)> = BTreeMap::new();
        for t in &self.checks.tests {
            if let Some((file, line)) = &t.spot {
                if *file == path {
                    let (text, ink) = if t.skipped {
                        ("skipped".to_string(), theme::TEXT_MUTED)
                    } else if t.passed {
                        ("passed".to_string(), theme::SUCCESS)
                    } else {
                        (format!("failed: {}", t.message.lines().next().unwrap_or("")), theme::DANGER)
                    };
                    notes.insert(*line as u32, (text, ink));
                }
            }
        }
        if self.checks.blame_on {
            // git reads the whole history of the file, so it is asked in the background.
            if let Some(Some((file, lines))) = done(&mut self.checks.blaming) {
                self.checks.blames.insert(file, lines);
            }
            if !self.checks.blames.contains_key(&path) && self.checks.blaming.is_none() {
                let file = path.clone();
                self.checks.blaming = Some(background::start(move || {
                    let lines = git::blame(&file);
                    (file, lines)
                }));
            }
            let (line, _) = crate::ui::code::text::line_col(&d.text, d.cursor);
            let dirty = d.git.contains_key(&(line as u32));
            if let Some(b) = self.checks.blames.get(&path).and_then(|m| m.get(&(line as u32))).filter(|_| !dirty) {
                let when = crate::util::time::ago(b.when, super::now_unix());
                notes.entry(line as u32).or_insert((format!("{}, {when}: {}", b.author, b.summary), theme::TEXT_MUTED));
            }
        }
        if let Some(d) = self.docs.get_mut(self.cur) {
            d.notes = notes;
        }
    }

    /// For another folder: its tests stop, and answers still on their way about the old one are not taken.
    pub(super) fn forget_checks(&mut self) {
        self.checks = Checks { blame_on: self.checks.blame_on, ..Default::default() };
        self.forget_script_tests();
    }

    fn tests_running(&self) -> bool {
        let c = &self.checks;
        c.testing.is_some() || c.scripts_job.is_some() || c.results_job.is_some() || c.script_results.is_some() || self.testing_scripts()
    }

    pub(super) fn run_tests(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone().filter(|_| !self.tests_running()) else { return };
        self.save_all();
        self.checks.tests.clear();
        self.checks.test_lines.clear();
        self.checks.problems.clear();
        self.checks.no_tests = None;
        self.show_panel(docks::TESTS);
        if self.game().is_some() {
            let game = root.clone();
            self.checks.scripts_job = Some(background::start(move || tools::test_scripts(&game)));
        }
        let Some(project) = run::find_project(&root) else {
            if self.checks.scripts_job.is_none() {
                self.checks.no_tests = Some(NOT_TESTABLE);
            }
            return;
        };
        let results = root.join("TestResults");
        let _ = std::fs::remove_file(results.join("kiln.trx"));
        let (program, dotnet) = run::dotnet_program();
        let plan = run::Plan {
            program,
            args: vec![
                "test".into(),
                project.display().to_string(),
                "--logger".into(),
                "trx;LogFileName=kiln.trx".into(),
                "--results-directory".into(),
                results.display().to_string(),
            ],
            dir: root,
            dotnet,
            label: "dotnet test".into(),
        };
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => self.checks.testing = Some(r),
            Err(e) => self.checks.problems.push(format!("Could not run the tests: {e}")),
        }
    }

    /// The game's test scripts were looked for: Forge's engine runs them.
    fn run_scripts(&mut self, scripts: Vec<String>) {
        if !scripts.is_empty() && self.engine_ready() {
            self.ask_tests(tools::test_runner(&scripts));
        } else if !scripts.is_empty() {
            self.checks.problems.push("Open this game in Forge first: its engine runs the test scripts".into());
        } else if self.root.as_deref().is_some_and(|root| run::find_project(root).is_none()) {
            self.checks.no_tests = Some(NO_TESTS);
        }
    }

    pub(super) fn pump_tests(&mut self, ctx: &egui::Context) {
        if let Some(scripts) = done(&mut self.checks.scripts_job) {
            self.run_scripts(scripts.unwrap_or_default());
        }
        if let Some(results) = done(&mut self.checks.script_results) {
            self.checks.tests.extend(results.unwrap_or_default());
        }
        if let Some(results) = done(&mut self.checks.results_job) {
            let results = results.unwrap_or_default();
            if results.is_empty() {
                self.output.extend(self.checks.test_lines.clone());
            }
            self.checks.tests.extend(results);
        }
        let Some(r) = &mut self.checks.testing else { return };
        // Asked first: what it wrote just before it ended is still taken.
        let ended = r.finished().is_some();
        self.checks.test_lines.extend(r.take_lines());
        if !ended {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        self.checks.testing = None;
        self.read_results();
    }

    /// Reads what `dotnet test` wrote, and finds the line of each test.
    fn read_results(&mut self) {
        let Some(root) = self.root.clone() else { return };
        let is_cs = |p: &Path| p.extension().is_some_and(|e| e == "cs");
        let files: Vec<PathBuf> = self.all_files().into_iter().filter(|p| is_cs(p)).collect();
        // An open tab is searched as it stands, saved or not.
        let open: HashMap<PathBuf, String> =
            self.docs.iter().filter(|d| is_cs(&d.path)).map(|d| (d.path.clone(), d.text.clone())).collect();
        self.checks.results_job = Some(background::start(move || {
            let xml = std::fs::read_to_string(root.join("TestResults").join("kiln.trx")).unwrap_or_default();
            let mut results = parse_trx(&xml);
            if results.is_empty() {
                return results;
            }
            let read = |p: &PathBuf| open.get(p).cloned().or_else(|| std::fs::read_to_string(p).ok());
            let texts: Vec<(&PathBuf, String)> = files.iter().filter_map(|p| Some((p, read(p)?))).collect();
            for t in &mut results {
                let method = method_of(&t.name).to_string();
                t.spot = texts.iter().find_map(|(p, text)| find_method(text, &method).map(|line| (p.to_path_buf(), line)));
            }
            results
        }));
    }

    pub(super) fn tests_ui(&mut self, ui: &mut egui::Ui) {
        let mut run = false;
        ui.horizontal(|ui| {
            if self.tests_running() {
                ui.label(RichText::new("Running tests").color(theme::TEXT_MUTED));
                if let Some(r) = &mut self.checks.testing {
                    if theme::icon_text_button(ui, "stop", "Stop tests", false, "End dotnet test and what it started").clicked() {
                        r.stop();
                        self.say("Tests stopped");
                    }
                } else if self.testing_scripts() {
                    ui.label(RichText::new("The engine in Forge runs the test scripts").color(theme::TEXT_MUTED));
                }
            } else if crate::theme::btn(ui, "Run tests").clicked() {
                run = true;
            }
            let failed = self.checks.tests.iter().filter(|t| !t.passed && !t.skipped).count();
            let passed = self.checks.tests.iter().filter(|t| t.passed).count();
            if !self.checks.tests.is_empty() {
                ui.label(RichText::new(format!("{passed} passed")).color(theme::SUCCESS));
                ui.label(RichText::new(format!("{failed} failed")).color(if failed > 0 { theme::DANGER } else { theme::TEXT_MUTED }));
            }
        });
        if run {
            self.run_tests(ui.ctx());
        }
        for problem in &self.checks.problems {
            ui.label(RichText::new(problem).color(theme::DANGER));
        }
        if let Some(why) = self.checks.no_tests {
            theme::empty_note(ui, "check", "No tests found", why);
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        let mut jump: Option<(PathBuf, usize)> = None;
        egui::ScrollArea::vertical().id_salt("code_tests").auto_shrink([false, false]).show(ui, |ui| {
            let mut list = self.checks.tests.clone();
            list.sort_by_key(|t| (t.passed, t.skipped));
            for t in list {
                let (mark, ink) = if t.skipped {
                    ("-", theme::TEXT_MUTED)
                } else if t.passed {
                    ("ok", theme::SUCCESS)
                } else {
                    ("x", theme::DANGER)
                };
                let place = t.spot.as_ref().map(|(p, l)| format!("  {}:{}", tree::relative(&root, p), l + 1)).unwrap_or_default();
                let r = ui.add(
                    egui::Label::new(RichText::new(format!("{mark}  {}{place}", t.name)).size(crate::theme::text::BODY).color(ink))
                        .sense(egui::Sense::click()),
                );
                let r = if t.message.is_empty() { r } else { r.on_hover_text(&t.message) };
                if r.clicked() {
                    jump = t.spot.clone();
                }
            }
        });
        if let Some((p, l)) = jump {
            self.open_file(&p, Some((l, 0)));
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/checks/tests.rs"]
mod tests;
