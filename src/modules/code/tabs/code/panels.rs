//! What Code's Problems, Output and Outline panels draw, and the rows that lead to a place in a file.
use super::{Code, Row, docks, run, tree};
use crate::gdscript::ide::SymKind;
use crate::lang::ide::popups;
use crate::theme::{self, size, text};
use crate::ui::code::text::line_col;
use crate::ui::tree_list::{self, Part};
use eframe::egui::{self, RichText, vec2};
use std::path::{Path, PathBuf};

/// The height of a line of output. Every line is as tall, so only the ones in view are laid out.
const LINE_H: f32 = 16.0;
/// The most of a row of the Outline that a type or a line number takes.
const OUTLINE_SIDE: f32 = 0.5;

/// A place to open: the file, the line and the column.
pub(super) type Spot = (PathBuf, usize, usize);

/// Rows that lead to a line of a file. Returns the one clicked.
pub(super) fn place_rows(ui: &mut egui::Ui, root: &Path, rows: &[Row], ink: impl Fn(&Row) -> egui::Color32) -> Option<Spot> {
    let mut jump = None;
    for r in rows {
        let label = format!("{}:{}  {}", tree::relative(root, &r.file), r.line + 1, r.text);
        let row = egui::Label::new(RichText::new(label).size(text::BODY).color(ink(r))).sense(egui::Sense::click()).truncate();
        if ui.add(row).clicked() {
            jump = Some((r.file.clone(), r.line, r.col));
        }
    }
    jump
}

/// The problems, each with its mark and what is wrong at the left and its place at the right. Returns the one clicked.
fn problem_rows(ui: &mut egui::Ui, root: &Path, rows: &[Row]) -> Option<Spot> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut jump = None;
    for (i, r) in rows.iter().enumerate() {
        let (mark, ink) = if r.warn { ("warning", theme::WARNING) } else { ("close", theme::DANGER) };
        let place = format!("{}, line {}", tree::relative(root, &r.file), r.line + 1);
        let shown = tree_list::Row::new(egui::Id::unique(("code_problem", i)), &r.text).show(ui, |ui, part| match part {
            Part::Picture => {
                let (at, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                theme::glyph(ui.painter(), mark, at.center(), ink);
            }
            Part::Marks => {
                ui.label(RichText::new(&place).size(text::SMALL).color(theme::TEXT_MUTED));
            }
            Part::Eye | Part::Name => {}
        });
        // Whole on hover: a long one is cut to the panel.
        if shown.row.on_hover_text(&r.text).clicked() {
            jump = Some((r.file.clone(), r.line, r.col));
        }
    }
    jump
}

/// One muted line in a panel with nothing to show: what will show there.
pub(super) fn hint(ui: &mut egui::Ui, line: &str) {
    ui.label(RichText::new(line).size(text::BODY).color(theme::TEXT_MUTED));
}

impl Code {
    pub(super) fn go_to(&mut self, jump: Option<Spot>) {
        if let Some((file, line, col)) = jump {
            self.open_file(&file, Some((line, col)));
        }
    }

    pub(super) fn problems_ui(&mut self, ui: &mut egui::Ui, rows: &[Row]) {
        ui.horizontal(|ui| {
            if theme::quiet_button(ui, "Check everything", "Build or check the whole folder").clicked() {
                self.pending = Some("check");
            }
        });
        if rows.is_empty() {
            hint(ui, "No problems in the open files");
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        let jump = egui::ScrollArea::vertical()
            .id_salt("code_problems")
            .auto_shrink([false, false])
            .show(ui, |ui| problem_rows(ui, &root, rows))
            .inner;
        self.go_to(jump);
    }

    pub(super) fn output_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if theme::quiet_button(ui, "Clear", "Clear the output").clicked() {
                self.output.clear();
            }
            let input = self.stdin_file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
            let label = input.map_or_else(|| "Input file".to_string(), |n| format!("Input: {n}"));
            if theme::quiet_button(ui, &label, "Use the open file's text as the program's input").clicked() {
                self.stdin_file = match &self.stdin_file {
                    Some(_) => None,
                    None => self.current().map(|d| d.path.clone()),
                };
            }
        });
        if self.runner.as_ref().is_some_and(|r| r.accepts_input()) {
            self.input_line(ui);
        }
        let waiting = self.runner.as_ref().map(|r| r.partial()).unwrap_or_default();
        let jump = egui::ScrollArea::vertical()
            .id_salt("code_output")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                let jump = self.output_lines(ui);
                if !waiting.is_empty() {
                    ui.label(RichText::new(waiting).monospace().size(text::BODY).color(theme::SUCCESS));
                }
                jump
            })
            .inner;
        self.go_to(jump);
    }

    /// The field that answers a running program.
    fn input_line(&mut self, ui: &mut egui::Ui) {
        let field = ui.add(
            theme::kit::TextEdit::singleline(&mut self.run_input)
                .hint_text("The program is running. Type what it asks for (Console.ReadLine, input()) and press Enter")
                .desired_width(f32::INFINITY),
        );
        if theme::submitted(ui, &field) {
            let line = std::mem::take(&mut self.run_input);
            self.output.push(format!("> {line}"));
            if let Some(r) = self.runner.as_mut() {
                r.send_line(&line);
            }
            field.request_focus();
        }
    }

    /// Unlimited output: only the lines in view are laid out, so a long run stays smooth.
    fn output_lines(&self, ui: &mut egui::Ui) -> Option<Spot> {
        let mut jump = None;
        let root = self.root.clone().unwrap_or_default();
        let total = self.output.len();
        let (top, clip) = (ui.cursor().top(), ui.clip_rect());
        let first = (((clip.top() - top) / LINE_H).floor().max(0.0) as usize).min(total);
        let last = (first + (clip.height() / LINE_H).ceil() as usize + 3).min(total);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(first as f32 * LINE_H);
        for line in &self.output[first..last] {
            let spot = run::spot_in(line, &root);
            let ink = if line.contains("error") {
                theme::DANGER
            } else if line.contains("warning") {
                theme::WARNING
            } else {
                theme::TEXT_SECONDARY
            };
            let sense = if spot.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_H), sense);
            let painter = ui.painter_at(rect);
            let at = painter.text(rect.left_center(), egui::Align2::LEFT_CENTER, line, egui::FontId::monospace(text::BODY), ink);
            if spot.is_some() {
                painter.hline(at.x_range(), at.bottom(), egui::Stroke::new(theme::BORDER_WIDTH, ink));
                let resp = crate::ui::usage::as_one("Output line", || theme::kit::name(ui, resp, line));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    jump = spot;
                }
            }
        }
        ui.add_space(total.saturating_sub(last) as f32 * LINE_H);
        jump
    }

    /// The functions and variables of the open file, the one the caret is in marked.
    pub(super) fn outline_ui(&mut self, ui: &mut egui::Ui) {
        let Some(d) = self.current() else {
            hint(ui, "Open a script to see its functions and variables");
            return;
        };
        let Some(found) = self.symbols() else {
            hint(ui, "The outline reads Ember, GDScript and C# files");
            return;
        };
        if found.members.is_empty() {
            hint(ui, "This file has no functions or variables to list");
            return;
        }
        let members = &found.members;
        let caret = line_col(&d.text, d.cursor).0;
        let here = members.iter().rposition(|m| m.line as usize <= caret);
        let mut jump = None;
        egui::ScrollArea::vertical().id_salt("code_outline").auto_shrink([false, false]).show(ui, |ui| {
            for (i, m) in members.iter().enumerate() {
                let mark = match m.kind {
                    SymKind::Func => 'f',
                    SymKind::Signal => 's',
                    SymKind::Class | SymKind::Enum => 't',
                    SymKind::Const | SymKind::EnumVal => 'c',
                    _ => 'v',
                };
                let (rect, resp) = theme::kit::hand_drawn(ui, vec2(ui.available_width(), size::ROW), egui::Sense::click(), &m.name);
                let p = ui.painter();
                theme::look::row(p, rect, theme::look::State::row(Some(i) == here, resp.hovered()));
                let icon = rect.left_center() + vec2(size::INSET + text::BODY / 2.0, 0.0);
                theme::glyph(p, popups::kind_mark(mark).0, icon, popups::kind_colour(mark));
                let font = egui::FontId::proportional(text::BODY);
                let at = icon + vec2(text::BODY / 2.0 + size::GAP_M, 0.0);
                // A function says its line, a variable its type, as far as it is known.
                let side = if mark == 'f' { (m.line + 1).to_string() } else { m.ty.clone().unwrap_or_default() };
                let small = egui::FontId::proportional(text::SMALL);
                let end = rect.right_center() - vec2(size::INSET, 0.0);
                let side = theme::elide(p, &side, &small, (end.x - at.x) * OUTLINE_SIDE, false);
                let side = p.text(end, egui::Align2::RIGHT_CENTER, side, small, theme::TEXT_MUTED);
                let name = theme::elide(p, &m.name, &font, (side.left() - size::GAP_M - at.x).max(0.0), false);
                p.text(at, egui::Align2::LEFT_CENTER, name, font, theme::TEXT);
                if resp.clicked() {
                    jump = Some(m.line as usize);
                }
            }
        });
        if let (Some(line), Some(d)) = (jump, self.docs.get_mut(self.cur)) {
            d.goto = Some((line, 0));
        }
    }

    /// The places a language search found (references, callers): in the Search panel, under what was looked for.
    pub(super) fn list_places(&mut self, title: String, rows: Vec<Row>) {
        self.found_title = title;
        self.found = rows;
        self.show_panel(docks::SEARCH);
    }
}
