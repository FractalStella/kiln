use super::{Code, docks, run, tools, tree};
use crate::ui::code::git::{self, BlameLine};
use crate::ui::code::text::hash_of;
use crate::ui::theme;
use eframe::egui::{self, RichText};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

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
    pub heads: HashMap<PathBuf, Option<String>>,
    pub marked: HashMap<PathBuf, u64>,
    pub blame_on: bool,
    pub blames: HashMap<PathBuf, BTreeMap<u32, BlameLine>>,
    blaming: Option<(PathBuf, std::sync::mpsc::Receiver<BTreeMap<u32, BlameLine>>)>,
    pub tests: Vec<TestResult>,
    pub testing: Option<run::Runner>,
    pub test_lines: Vec<String>,
    /// Why the tests could not run.
    pub problem: Option<String>,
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
        if !self.checks.heads.contains_key(&path) {
            let head = git::head_text(&path);
            self.checks.heads.insert(path.clone(), head);
            self.checks.marked.remove(&path);
        }
        if self.checks.marked.get(&path) != Some(&h) {
            self.checks.marked.insert(path.clone(), h);
            let marks = match self.checks.heads.get(&path).cloned().flatten() {
                Some(head) => git::line_marks(&head, &self.docs[self.cur].text),
                None => BTreeMap::new(),
            };
            self.docs[self.cur].git = marks;
        }
        self.refresh_notes();
    }

    pub(super) fn git_saved(&mut self, path: &Path) {
        self.checks.heads.remove(path);
        self.checks.blames.remove(path);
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
            if let Some((file, job)) = &self.checks.blaming
                && let Ok(b) = job.try_recv()
            {
                self.checks.blames.insert(file.clone(), b);
                self.checks.blaming = None;
            }
            if !self.checks.blames.contains_key(&path) && self.checks.blaming.is_none() {
                let (tx, rx) = std::sync::mpsc::channel();
                let file = path.clone();
                self.checks.blaming = Some((path.clone(), rx));
                std::thread::spawn(move || {
                    let _ = tx.send(git::blame(&file));
                });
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

    pub(super) fn run_tests(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
        self.save_all();
        self.checks.tests.clear();
        self.checks.problem = None;
        self.show_panel(docks::TESTS);
        if self.game().is_some() {
            let scripts = tools::test_scripts(&root);
            if !scripts.is_empty() && self.engine_ready() {
                self.ask_tests(tools::test_runner(&scripts));
            } else if !scripts.is_empty() {
                self.checks.problem = Some("Open this game in Forge first: its engine runs the test scripts".into());
            }
            if run::find_project(&root).is_none() {
                if scripts.is_empty() {
                    self.checks.problem =
                        Some("No tests found. Name a script test_*.gd, extend KilnTest and give it functions that start with test_".into());
                }
                return;
            }
        }
        let results = root.join("TestResults");
        let _ = std::fs::remove_file(results.join("kiln.trx"));
        let (program, dotnet) = run::dotnet_program();
        let plan = run::Plan {
            program,
            args: {
                let mut a: Vec<String> = vec!["test".into()];
                if let Some(p) = run::find_project(&root) {
                    a.push(p.display().to_string());
                }
                a.extend([
                    "--logger".into(),
                    "trx;LogFileName=kiln.trx".into(),
                    "--results-directory".into(),
                    results.display().to_string(),
                ]);
                a
            },
            dir: root,
            dotnet,
            label: "dotnet test".into(),
        };
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => {
                self.checks.testing = Some(r);
                self.checks.test_lines.clear();
            }
            Err(e) => self.output.push(format!("Could not run the tests: {e}")),
        }
    }

    pub(super) fn pump_tests(&mut self, ctx: &egui::Context) {
        let Some(r) = &mut self.checks.testing else { return };
        let more = r.take_lines();
        self.checks.test_lines.extend(more);
        let Some(_) = r.finished() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        let more = r.take_lines();
        self.checks.test_lines.extend(more);
        self.checks.testing = None;
        let Some(root) = self.root.clone() else { return };
        let xml = std::fs::read_to_string(root.join("TestResults").join("kiln.trx")).unwrap_or_default();
        let mut results = parse_trx(&xml);
        let files: Vec<PathBuf> = self.all_files().into_iter().filter(|p| p.extension().is_some_and(|e| e == "cs")).collect();
        let texts: Vec<(PathBuf, String)> = files
            .iter()
            .map(|p| {
                (
                    p.clone(),
                    self.docs
                        .iter()
                        .find(|d| &d.path == p)
                        .map(|d| d.text.clone())
                        .or_else(|| std::fs::read_to_string(p).ok())
                        .unwrap_or_default(),
                )
            })
            .collect();
        for t in &mut results {
            let m = method_of(&t.name).to_string();
            t.spot = texts.iter().find_map(|(p, text)| find_method(text, &m).map(|l| (p.clone(), l)));
        }
        if results.is_empty() {
            self.output.extend(self.checks.test_lines.clone());
        }
        self.checks.tests.extend(results);
    }

    pub(super) fn tests_ui(&mut self, ui: &mut egui::Ui) {
        let mut run = false;
        ui.horizontal(|ui| {
            if self.checks.testing.is_some() || self.testing_scripts() {
                ui.label(RichText::new("Running tests").color(theme::TEXT_MUTED));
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
        if let Some(problem) = &self.checks.problem {
            ui.label(RichText::new(problem).color(theme::DANGER));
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
