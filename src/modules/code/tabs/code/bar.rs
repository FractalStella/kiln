//! What stands around the open file: the bar over it, the strip that says one thing at a time (a language that is not
//! installed, a hint, a message), the status bar, and Run with what stops it from working.
use super::{Code, run, search, tree};
use crate::csharp::install;
use crate::gdscript::Style;
use crate::modules::Tab;
use crate::theme::{self, size, text};
use crate::ui::code::text::line_col;
use crate::ui::code::widget::Lang;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Run and Stop are the same width and the last run's time keeps its place, so nothing moves when a program starts or ends.
const RUN_W: f32 = 72.0;
const TOOK_W: f32 = 56.0;
/// How long a message stays.
const NOTICE: Duration = Duration::from_secs(8);
/// Whether Run can work is looked up again this often: it reads the folder.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
const PROGRESS_W: f32 = 160.0;

pub(super) const CSHARP: &str = "C#";

/// Whether Run can start the open file or folder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Runs {
    Yes,
    /// Nothing here is a program.
    Nothing,
    /// The language with this name is not installed.
    Missing(&'static str),
}

impl Runs {
    /// Why Run is off, for its tooltip.
    pub(super) fn why_not(self) -> String {
        match self {
            Runs::Yes => String::new(),
            Runs::Nothing => run::NOTHING_TO_RUN.into(),
            Runs::Missing(CSHARP) if install::supported() => {
                "C# is not installed. The message above the code, or its line in the status bar, installs it".into()
            }
            Runs::Missing(language) => format!("{language} is not installed"),
        }
    }
}

/// The last answer of `Code::runs`, and the file and time it is for.
#[derive(Default)]
pub(super) struct RunCheck {
    file: Option<PathBuf>,
    at: Option<Instant>,
    runs: Option<Runs>,
}

/// What was pressed on a strip.
#[derive(Clone, Copy, PartialEq)]
enum Pressed {
    Button,
    Close,
}

/// One line over the code: what is up, one button at most, and a way to close it.
fn strip(ui: &mut egui::Ui, line: &str, ink: Color32, button: &str, progress: Option<f32>) -> Option<Pressed> {
    let (mut pressed, mut closed) = (false, false);
    theme::edge_bar(ui, "code_strip", true, |ui| {
        theme::bar(
            ui,
            "code_strip",
            size::BAR,
            theme::Slots {
                left: Some(Box::new(|ui| {
                    ui.label(RichText::new(line).size(text::BODY).color(ink));
                    if let Some(done) = progress {
                        ui.add(theme::look::progress(done).desired_width(PROGRESS_W));
                    }
                })),
                right: Some(Box::new(|ui| {
                    closed = theme::icon_btn(ui, "close", "Close this message").clicked();
                    pressed = !button.is_empty() && theme::btn(ui, button).clicked();
                })),
                ..Default::default()
            },
        );
    });
    match (pressed, closed) {
        (true, _) => Some(Pressed::Button),
        (_, true) => Some(Pressed::Close),
        _ => None,
    }
}

/// The closed message about a missing language, as a link. True when it was clicked.
fn missing_link(ui: &mut egui::Ui, line: &str) -> bool {
    let line = RichText::new(line).size(text::SMALL).color(theme::WARNING);
    theme::kit::link(ui, line).on_hover_text("Show what to do about it").clicked()
}

impl Code {
    /// Whether Run can work now, remembered for a moment.
    pub(super) fn runs(&mut self) -> Runs {
        let file = self.current().map(|d| d.path.clone());
        let fresh = self.run_check.file == file && self.run_check.at.is_some_and(|t| t.elapsed() < LOOK_AGAIN);
        if let (true, Some(runs)) = (fresh, self.run_check.runs) {
            return runs;
        }
        let runs = self.look_if_runs();
        self.run_check = RunCheck { file, at: Some(Instant::now()), runs: Some(runs) };
        runs
    }

    fn look_if_runs(&self) -> Runs {
        let Some(root) = &self.root else { return Runs::Nothing };
        if self.is_games() {
            return Runs::Yes;
        }
        match run::plan_for(root, self.current().map(|d| d.path.as_path())) {
            None => Runs::Nothing,
            Some(plan) => run::missing_language(&plan).map_or(Runs::Yes, Runs::Missing),
        }
    }

    /// True when the language to run this is not installed: the strip that says so shows again.
    pub(super) fn blocked(&mut self) -> bool {
        self.run_check = RunCheck::default();
        let runs = self.runs();
        self.stops(runs)
    }

    fn stops(&mut self, runs: Runs) -> bool {
        let blocked = matches!(runs, Runs::Missing(_));
        if blocked {
            self.missing_closed = false;
        }
        blocked
    }

    /// Run, Debug and Stop, in the middle of the shell's bar (`Tab::bar_middle`), where Forge has Play.
    pub(super) fn run_buttons(&mut self, ui: &mut egui::Ui) {
        if self.root.is_none() {
            return;
        }
        let busy = self.running() || self.game_playing() || self.debugging();
        let runs = self.runs();
        let on = runs == Runs::Yes;
        let why = if busy { "Stop the program first".to_string() } else { runs.why_not() };
        if busy {
            if theme::primary_button_wide(ui, "Stop", "Shift+F5", RUN_W).clicked() {
                self.stop();
                self.debug_stop();
            }
        } else if theme::enabled_group(ui, on, &why, |ui| theme::primary_button_wide(ui, "Run", "Ctrl+F5", RUN_W)).inner.clicked() {
            self.pending = Some("run");
        }
        // A game's script has one way to run: Forge plays it, and it stops at breakpoints anyway.
        let plays = self.script_here() && self.game().is_some();
        if !plays && theme::enabled_group(ui, on && !busy, &why, |ui| theme::quiet_button(ui, "Debug", "F5")).inner.clicked() {
            self.pending = Some("debug");
        }
        let place = egui::vec2(TOOK_W, size::CONTROL);
        ui.allocate_ui_with_layout(place, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(TOOK_W);
            if let Some((code, took)) = self.last_run {
                let ink = if code == Some(0) { theme::SUCCESS } else { theme::DANGER };
                ui.label(RichText::new(format!("{:.2} s", took.as_secs_f32())).color(ink)).on_hover_text("How long the last run took");
            }
        });
    }

    /// The one bar over the code: where the open file is, then Find, Split and Show.
    pub(super) fn bar_ui(&mut self, ui: &mut egui::Ui) {
        let root = self.root.clone().unwrap_or_default();
        let (parts, here) = match self.current() {
            Some(d) => {
                let line = line_col(&d.text, d.cursor).0;
                let here = self.file_symbols().into_iter().rfind(|(_, l)| *l <= line).map(|(n, _)| n);
                (tree::relative(&root, &d.path).split('/').map(String::from).collect::<Vec<_>>(), here)
            }
            None => (Vec::new(), None),
        };
        let (mut symbols, mut find, mut split) = (false, false, false);
        let open = !parts.is_empty();
        theme::edge_bar(ui, "code_bar", true, |ui| {
            let left = |ui: &mut egui::Ui| {
                let small = |t: &str, ink| RichText::new(t).size(text::BODY).color(ink);
                for (k, part) in parts.iter().enumerate() {
                    if k > 0 {
                        ui.label(small("›", theme::TEXT_MUTED));
                    }
                    ui.label(small(part, theme::TEXT_SECONDARY));
                }
                if let Some(name) = &here {
                    ui.label(small("›", theme::TEXT_MUTED));
                    symbols = theme::kit::link(ui, small(name, theme::TEXT)).on_hover_text("Go to another part of this file").clicked();
                }
            };
            let right = |ui: &mut egui::Ui| {
                self.show_menu(ui);
                if open {
                    let two = self.docs.len() > 1 || self.views.split.is_some();
                    let tip = "Show another open file beside this one";
                    split = theme::enabled_group(ui, two, "Open a second file first", |ui| {
                        theme::icon_text_button(ui, "split", "Split", self.views.split.is_some(), tip)
                    })
                    .inner
                    .clicked();
                    find = theme::icon_text_button(ui, "search", "Find", self.find.is_some(), "Find in this file (Ctrl+F)").clicked();
                }
            };
            theme::bar(
                ui,
                "code_bar",
                size::BAR,
                theme::Slots { left: Some(Box::new(left)), right: Some(Box::new(right)), ..Default::default() },
            );
        });
        if symbols {
            self.ide.open_symbols(false);
        }
        if split {
            self.run_command("code_split");
        }
        if find {
            self.find = if self.find.is_some() { None } else { Some(search::FindBar::opened(false)) };
        }
    }

    /// The language that is missing: to run this, or else only for help with the open file.
    fn missing(&mut self) -> Option<&'static str> {
        match self.runs() {
            Runs::Missing(language) => Some(language),
            _ => self.csharp_missing().then_some(CSHARP),
        }
    }

    /// The strip over the code. One at a time: a language that is missing, then a hint, then the last message.
    pub(super) fn strip_ui(&mut self, ui: &mut egui::Ui) {
        let missing = self.missing();
        if missing.is_some() {
            // It may be installed meanwhile, here or outside Kiln.
            ui.ctx().request_repaint_after(LOOK_AGAIN);
        }
        if let Some(language) = missing.filter(|_| !self.missing_closed) {
            self.missing_strip(ui, language);
        } else if self.hints_off
            && !self.hints_dismissed
            && self.docs.get(self.cur).is_some_and(|d| d.lang() == Lang::Cs)
            && self.root.as_deref().and_then(run::find_project).is_some()
        {
            let line = "Show hints when code can use newer C# (shorter new(), file-scoped namespaces, list [ ] and more)?";
            match strip(ui, line, theme::TEXT_SECONDARY, "Turn on", None) {
                Some(Pressed::Button) => {
                    self.add_editorconfig();
                    self.hints_off = false;
                }
                Some(Pressed::Close) => self.hints_dismissed = true,
                None => {}
            }
        } else if let Some((line, at)) = self.notice.clone() {
            if at.elapsed() > NOTICE || strip(ui, &line, theme::DECORATION, "", None).is_some() {
                self.notice = None;
            }
            ui.ctx().request_repaint_after(LOOK_AGAIN);
        }
    }

    /// The one message for a language that is not installed. Kiln can fetch C# itself.
    fn missing_strip(&mut self, ui: &mut egui::Ui, language: &str) {
        let ours = language == CSHARP && install::supported();
        let pressed = match install::job() {
            install::Job::Working(step) if ours => {
                ui.ctx().request_repaint_after(Duration::from_millis(300));
                strip(ui, &format!("Installing C#: {step}"), theme::TEXT_SECONDARY, "", Some(install::fraction()))
            }
            install::Job::Failed(e) if ours => {
                let line = format!("C# could not be installed. {}", crate::util::text::network_advice(&e));
                let pressed = strip(ui, &line, theme::DANGER, "Try again", None);
                egui::Frame::new().inner_margin(size::GAP_S).show(ui, |ui| theme::details(ui, "csharp", &e));
                pressed
            }
            _ if ours => {
                // Another .NET on this computer can run it, without the help Kiln gives while typing.
                let line = if self.runs() == Runs::Yes {
                    "C# completion and errors need a one-time download."
                } else {
                    "C# is not installed. Running, completion and errors need a one-time download."
                };
                strip(ui, line, theme::TEXT_SECONDARY, "Install C#", None)
            }
            _ => strip(ui, &format!("{language} is not installed, so this cannot run here."), theme::TEXT_SECONDARY, "", None),
        };
        match pressed {
            Some(Pressed::Button) => {
                if let Some(setup) = crate::csharp::setup() {
                    let wake = ui.ctx().clone();
                    install::start(setup, None, move || wake.request_repaint());
                }
            }
            Some(Pressed::Close) => self.missing_closed = true,
            None => {}
        }
    }

    /// The line along the bottom: the open file's problems and language at the left, the caret at the right.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        // Closed, the message about a missing language stays here as one line that brings it back.
        // Another .NET may still run C# here (`missing_strip`).
        let runs = self.runs() == Runs::Yes;
        let missing = self.missing().filter(|_| self.missing_closed);
        let missing = missing.map(|language| if runs { format!("No help for {language}") } else { format!("{language} is not installed") });
        let Some(d) = self.current() else {
            if let Some(line) = missing {
                let slot = |ui: &mut egui::Ui| self.missing_closed = !missing_link(ui, &line);
                theme::edge_bar(ui, "code_status", false, |ui| {
                    let slots = theme::Slots { left: Some(Box::new(slot)), ..Default::default() };
                    theme::bar(ui, "code_status_empty", size::BAR, slots);
                });
            }
            return;
        };
        let lang = d.lang();
        let kind = match lang {
            Lang::Gd => "GDScript",
            Lang::Kn if lang.style(&d.text) == Style::Cs => "Ember, C#-style",
            Lang::Kn => "Ember, GDScript-like",
            Lang::Ember => "Ember",
            Lang::Cs => CSHARP,
            _ => "",
        };
        let locked = self.locked_because(&d.path);
        let written_from = self.is_generated(&d.path).then(|| d.path.with_extension("kn"));
        let errors = d.diags.iter().filter(|g| !g.warn).count();
        let warnings = d.diags.len() - errors;
        let (line, column) = line_col(&d.text, d.cursor);
        // The strip already says that C# is missing.
        let server = if self.csharp_missing() { None } else { self.cs_status() };
        let small = |t: String| RichText::new(t).size(text::SMALL).color(theme::TEXT_MUTED);
        let (mut from, mut reopen) = (false, false);
        let left = |ui: &mut egui::Ui| {
            if !kind.is_empty() {
                let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
                let ink = |n: usize, colour| if n > 0 { colour } else { theme::TEXT_MUTED };
                theme::status_item(ui, "close", ink(errors, theme::DANGER), &count(errors, "error"));
                theme::status_item(ui, "warning", ink(warnings, theme::WARNING), &count(warnings, "warning"));
            }
            if let Some(why) = &locked {
                if written_from.is_some() {
                    from = theme::kit::link(ui, small(format!("Read only: {why}"))).clicked();
                } else {
                    ui.label(small("Read only: not UTF-8".into())).on_hover_text(why);
                }
            }
            if let Some(server) = &server {
                ui.label(small(server.clone()));
            }
            if let Some(line) = &missing {
                reopen = missing_link(ui, line);
            }
        };
        let right = |ui: &mut egui::Ui| {
            // The language server's own line names the language already.
            if server.is_none() && written_from.is_none() && !kind.is_empty() {
                ui.label(small(kind.to_string()));
                ui.add_space(theme::size::GAP_M);
            }
            ui.label(small(format!("Line {}, column {}", line + 1, column + 1)));
        };
        theme::edge_bar(ui, "code_status", false, |ui| {
            theme::bar(
                ui,
                "code_status",
                size::BAR,
                theme::Slots { left: Some(Box::new(left)), right: Some(Box::new(right)), ..Default::default() },
            );
        });
        if reopen {
            self.missing_closed = false;
        }
        if let Some(path) = written_from.filter(|_| from) {
            self.open_file(&path, None);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/bar/tests.rs"]
mod tests;
