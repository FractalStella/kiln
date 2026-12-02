use super::aoc::{self, Answer};
use super::{Bottom, Code};
use crate::ui::theme;
use eframe::egui::{self, RichText, vec2};
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct AocState {
    pub day: u32,
    pub expected: [String; 2],
    pub expected_day: u32,
    pub settings: bool,
    pub session: String,
    pub contact: String,
    pub message: Option<String>,
}

impl Code {
    pub(super) fn aoc_root(&self) -> Option<PathBuf> {
        self.root.clone().filter(|r| aoc::is_aoc(r))
    }

    pub(super) fn aoc_year(&self) -> i32 {
        self.root.as_deref().and_then(aoc::year_of).unwrap_or_else(|| aoc::current_year(aoc::now_unix()))
    }

    pub(super) fn aoc_day(&mut self) -> u32 {
        if self.aoc.day == 0 {
            let year = self.aoc_year();
            self.aoc.day = aoc::latest_day(year, aoc::now_unix());
        }
        self.aoc.day
    }

    pub(super) fn aoc_create(&mut self, parent: PathBuf) {
        let year = aoc::current_year(aoc::now_unix());
        let root = parent.join(format!("AdventOfCode{year}"));
        match aoc::scaffold(&root, year) {
            Ok(_) => {
                self.open_folder(root);
                self.aoc.day = 0;
                let day = self.aoc_day();
                self.aoc_open_day(day);
                self.bottom = Bottom::Aoc;
            }
            Err(e) => self.output.push(format!("Could not make the Advent of Code folder: {e}")),
        }
    }

    pub(super) fn aoc_open_day(&mut self, day: u32) {
        let Some(root) = self.aoc_root() else { return };
        let year = self.aoc_year();
        if day <= aoc::days_in(year) && !aoc::day_file(&root, day).exists() {
            let _ = aoc::scaffold(&root, year);
            self.refresh_tree();
        }
        self.open_file(&aoc::sample_file(&root, day), None);
        self.open_file(&aoc::day_file(&root, day), None);
    }

    pub(super) fn aoc_fetch(&mut self) {
        let Some(root) = self.aoc_root() else { return };
        let (year, day) = (self.aoc_year(), self.aoc_day());
        match aoc::fetch_input(&root, year, day, aoc::now_unix()) {
            Ok(path) => {
                self.aoc.message = Some(format!("Input for day {day} is ready"));
                self.refresh_tree();
                let _ = path;
            }
            Err(e) => self.aoc.message = Some(e),
        }
    }

    pub(super) fn aoc_ui(&mut self, ui: &mut egui::Ui) {
        let Some(root) = self.aoc_root() else {
            ui.label(RichText::new("This folder is not an Advent of Code folder").color(theme::BONE3));
            return;
        };
        let year = self.aoc_year();
        let mut day = self.aoc_day();
        if self.aoc.expected_day != day {
            self.aoc.expected = aoc::read_expected(&root, day);
            self.aoc.expected_day = day;
        }
        let mut open_day = false;
        let mut fetch = false;
        let mut run = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{year}")).strong().color(theme::BONE));
            egui::ComboBox::from_id_salt("aoc_day").width(90.0).selected_text(format!("Day {day}")).show_ui(ui, |ui| {
                for d in 1..=aoc::days_in(year) {
                    let open = aoc::unlocked(year, d, aoc::now_unix());
                    ui.add_enabled_ui(open, |ui| {
                        ui.selectable_value(&mut day, d, format!("Day {d}"));
                    });
                }
            });
            if theme::quiet_button(ui, "Open day", "Open this day's code and sample").clicked() {
                open_day = true;
            }
            let have_input = aoc::input_file(&root, day).is_file();
            if !have_input && theme::quiet_button(ui, "Get input", "Download your puzzle input once and keep it").clicked() {
                fetch = true;
            }
            if theme::quiet_button(ui, "Puzzle", "Open the puzzle page to read it or send an answer").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://adventofcode.com/{year}/day/{day}")));
            }
            if theme::quiet_button(ui, "Run day", "F5").clicked() {
                run = true;
            }
            if theme::quiet_button(ui, "Settings", "Session cookie and contact for downloads").clicked() {
                self.aoc.settings = !self.aoc.settings;
                if self.aoc.settings {
                    self.aoc.session = aoc::session();
                    self.aoc.contact = aoc::contact();
                }
            }
        });
        if day != self.aoc.day {
            self.aoc.day = day;
        }
        if let Some(m) = &self.aoc.message {
            ui.label(RichText::new(m).size(12.0).color(theme::BONE2));
        }
        if self.aoc.settings {
            self.aoc_settings_ui(ui);
        }
        let found: Vec<Answer> = aoc::answers(&self.output).into_iter().filter(|a| a.day == day).collect();
        let mut save_expected = false;
        egui::Grid::new("aoc_answers").num_columns(4).spacing(vec2(16.0, 6.0)).show(ui, |ui| {
            for head in ["", "Sample", "Expected", "Your input"] {
                ui.label(RichText::new(head).size(12.0).color(theme::BONE3));
            }
            ui.end_row();
            for part in 1..=2u8 {
                ui.label(RichText::new(format!("Part {part}")).color(theme::BONE2));
                let sample = found.iter().rev().find(|a| a.part == part && a.sample);
                let expected = self.aoc.expected[(part - 1) as usize].clone();
                let tick = sample.is_some_and(|a| !expected.is_empty() && a.answer.trim() == expected.trim());
                let miss = sample.is_some_and(|a| !expected.is_empty() && !a.answer.is_empty() && a.answer.trim() != expected.trim());
                answer_cell(
                    ui,
                    sample,
                    if tick {
                        Some(theme::SUCCESS)
                    } else if miss {
                        Some(theme::DANGER)
                    } else {
                        None
                    },
                );
                let r = ui.add(egui::TextEdit::singleline(&mut self.aoc.expected[(part - 1) as usize]).desired_width(120.0));
                if r.lost_focus() || (r.changed() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                    save_expected = true;
                }
                answer_cell(ui, found.iter().rev().find(|a| a.part == part && !a.sample), None);
                ui.end_row();
            }
        });
        if save_expected {
            if let Err(e) = aoc::write_expected(&root, day, &self.aoc.expected) {
                self.aoc.message = Some(e);
            }
        }
        if open_day {
            self.aoc_open_day(day);
        }
        if fetch {
            self.aoc_fetch();
        }
        if run {
            self.run(ui.ctx());
        }
    }

    fn aoc_settings_ui(&mut self, ui: &mut egui::Ui) {
        let mut save = false;
        egui::Grid::new("aoc_settings").num_columns(2).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
            ui.label(RichText::new("Session cookie").color(theme::BONE2));
            ui.add(egui::TextEdit::singleline(&mut self.aoc.session).password(true).desired_width(320.0));
            ui.end_row();
            ui.label(RichText::new("Your contact").color(theme::BONE2))
                .on_hover_text("Sent with each download so Advent of Code can reach you");
            ui.add(egui::TextEdit::singleline(&mut self.aoc.contact).desired_width(320.0));
            ui.end_row();
            ui.label("");
            if ui.button("Save").clicked() {
                save = true;
            }
            ui.end_row();
        });
        if save {
            let saved = aoc::set_session(&self.aoc.session).and_then(|_| aoc::set_contact(&self.aoc.contact));
            self.aoc.message = Some(match saved {
                Ok(()) => "Saved".into(),
                Err(e) => format!("Could not save: {e}"),
            });
            self.aoc.settings = false;
            self.aoc.session.clear();
        }
    }
}

fn answer_cell(ui: &mut egui::Ui, a: Option<&Answer>, ink: Option<egui::Color32>) {
    match a {
        Some(a) if !a.answer.is_empty() => {
            let text = format!("{}   {:.2} ms", a.answer, a.ms);
            let r = ui
                .add(egui::Label::new(RichText::new(text).monospace().color(ink.unwrap_or(theme::BONE))).sense(egui::Sense::click()))
                .on_hover_text("Click to copy");
            if r.clicked() {
                ui.ctx().copy_text(a.answer.clone());
            }
        }
        Some(_) => {
            ui.label(RichText::new("not written yet").color(theme::BONE3));
        }
        None => {
            ui.label(RichText::new("-").color(theme::BONE3));
        }
    }
}
