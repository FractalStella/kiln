use super::*;
use eframe::egui::{FontId, Rect, RichText, Sense, Stroke};

#[derive(Clone)]
pub(super) struct Problem {
    pub path: PathBuf,
    pub line: u32,
    pub col: u32,
    pub warn: bool,
    pub title: String,
    pub said: String,
    pub code: Option<String>,
}

fn quoted(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(start) = rest.find(['"', '\'']) {
        let quote = rest[start..].chars().next().unwrap_or('"');
        let after = &rest[start + 1..];
        let Some(end) = after.find(quote) else { break };
        out.push(&after[..end]);
        rest = &after[end + 1..];
    }
    out
}

pub(super) fn explain(said: &str) -> Option<(String, String)> {
    let names = quoted(said);
    let empty_base = said.contains("null instance") || said.contains("on a null value") || said.contains("of type 'Nil'");
    if said.starts_with("Node not found") {
        let name = names.first()?;
        return Some((
            format!("There is no node called {name}"),
            format!("Nothing is at {name}. Check the name and its place in the Nodes list."),
        ));
    }
    if empty_base {
        let what = names.first().copied().unwrap_or("something");
        return Some((
            format!("Used {what} on something empty"),
            format!("What comes before {what} is empty. Look for a mistyped node path or a variable with no value."),
        ));
    }
    if said.contains("Nonexistent function") {
        let function = names.first()?;
        let base = names.get(1).copied().unwrap_or("this value");
        return Some((
            format!("{base} has no function called {function}"),
            "Check the spelling, and that the script with this function is on the node you are calling.".to_string(),
        ));
    }
    if said.contains("Division by zero") {
        return Some((
            "Something was divided by zero".to_string(),
            "The number on the right of the division was zero when this line ran.".to_string(),
        ));
    }
    if said.contains("Out of bounds get index") {
        return Some((
            "Asked for an item that is not there".to_string(),
            "The list is shorter than the position the script asked for. The first item is number 0.".to_string(),
        ));
    }
    None
}

impl Engine {
    pub(super) fn problem_list(&self) -> Vec<Problem> {
        let mut rows: Vec<(PathBuf, Diag)> = vec![];
        for file in &self.open_files {
            for d in &file.diags {
                rows.push((file.path.clone(), d.clone()));
            }
        }
        for (path, d) in &self.project_diags {
            if !self.open_files.iter().any(|f| &f.path == path) {
                rows.push((path.clone(), d.clone()));
            }
        }
        let mut out: Vec<Problem> = rows
            .into_iter()
            .map(|(path, d)| {
                let title = d.friendly().unwrap_or_else(|| d.display());
                Problem { path, line: d.line, col: d.col, warn: d.warn, title, said: d.display(), code: d.code_name() }
            })
            .collect();
        let project = self.project().unwrap_or_default();
        for (source, line, said) in console::runtime_errors(&self.visible_log()) {
            let path = project.join(source.trim_start_matches("res://"));
            let line = line.saturating_sub(1);
            if out.iter().any(|p| p.path == path && p.line == line) {
                continue;
            }
            let title = explain(&said).map(|(title, _)| title).unwrap_or_else(|| said.clone());
            out.push(Problem { path, line, col: 0, warn: false, title, said, code: None });
        }
        out.sort_by(|a, b| (a.warn, &a.path, a.line).cmp(&(b.warn, &b.path, b.line)));
        out
    }

    fn excerpt_of(&mut self, path: &Path, line: u32) -> Vec<(u32, String)> {
        if let Some((cached, at, when, lines)) = &self.xf.x.excerpt {
            if cached == path && *at == line && when.elapsed() < Duration::from_secs(1) {
                return lines.clone();
            }
        }
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let lines: Vec<(u32, String)> = text
            .lines()
            .enumerate()
            .skip(line.saturating_sub(2) as usize)
            .take(5)
            .map(|(i, l)| (i as u32, l.replace('\t', "    ")))
            .filter(|(i, _)| *i + 2 >= line && *i <= line + 2)
            .collect();
        self.xf.x.excerpt = Some((path.to_path_buf(), line, Instant::now(), lines.clone()));
        lines
    }

    pub(super) fn problems_view(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let rows = self.problem_list();
        ui.horizontal(|ui| {
            self.sub_tabs(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::quiet_button(ui, "Check the whole game", "Check every script in the project").clicked() {
                    acts.push(Act::CheckProject);
                }
                let (status, tip) = self.lint_status();
                if ui.available_width() > 70.0 {
                    ui.add(egui::Label::new(RichText::new(status).color(theme::TEXT_MUTED).size(crate::theme::text::BODY)).truncate())
                        .on_hover_text(format!("{tip}\nOpen scripts update as they are edited."));
                }
            });
        });
        ui.add_space(4.0);
        if rows.is_empty() {
            crate::forge_ui::empty(ui, "check", "No problems", "");
            return;
        }
        self.xf.x.problem_pick = self.xf.x.problem_pick.min(rows.len() - 1);
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        let side = if area.width() < 520.0 { area.width() * 0.46 } else { (area.width() * 0.32).clamp(250.0, 420.0) };
        let list = Rect::from_min_max(area.min, egui::pos2(area.left() + side, area.bottom()));
        let detail = Rect::from_min_max(egui::pos2(list.right() + 10.0, area.top()), area.max);
        ui.painter().rect_filled(list, 6.0, theme::BACKGROUND);
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt("problem_list"));
        left.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("eng_problems").auto_shrink([false, false]).show(&mut left, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, problem) in rows.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::click());
                let on = index == self.xf.x.problem_pick;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &problem.title));
                let painter = ui.painter();
                if on {
                    painter.rect_filled(rect, 0.0, theme::SURFACE_SELECTED);
                    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())), 0.0, theme::ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(rect, 0.0, theme::SURFACE);
                }
                painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, theme::a(theme::BORDER, 140)));
                let c = egui::pos2(rect.left() + 17.0, rect.top() + 14.0);
                if problem.warn {
                    painter.add(egui::Shape::closed_line(
                        vec![c + egui::vec2(0.0, -6.0), c + egui::vec2(6.5, 5.0), c + egui::vec2(-6.5, 5.0)],
                        Stroke::new(1.4, theme::DECORATION),
                    ));
                } else {
                    painter.circle_stroke(c, 5.8, Stroke::new(1.4, theme::DANGER));
                    for flip in [1.0_f32, -1.0] {
                        painter.line_segment(
                            [c + egui::vec2(-2.4, -2.4 * flip), c + egui::vec2(2.4, 2.4 * flip)],
                            Stroke::new(1.4, theme::DANGER),
                        );
                    }
                }
                let room = (rect.width() - 40.0).max(20.0);
                let font = FontId::new(crate::theme::text::BODY, theme::semibold());
                let title = theme::elide(painter, &problem.title, &font, room, false);
                painter.text(egui::pos2(rect.left() + 32.0, rect.top() + 14.0), egui::Align2::LEFT_CENTER, title, font, theme::TEXT);
                let name = problem.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let small = FontId::proportional(crate::theme::text::SMALL);
                let place = theme::elide(painter, &format!("{name}, line {}", problem.line + 1), &small, room, false);
                painter.text(egui::pos2(rect.left() + 32.0, rect.top() + 30.0), egui::Align2::LEFT_CENTER, place, small, theme::TEXT_MUTED);
                if response.on_hover_text(&problem.said).clicked() {
                    self.xf.x.problem_pick = index;
                }
            }
        });
        let problem = rows[self.xf.x.problem_pick].clone();
        let lines = self.excerpt_of(&problem.path, problem.line);
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(detail).id_salt("problem_detail"));
        right.set_clip_rect(detail.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("eng_problem_detail").auto_shrink([false, false]).show(&mut right, |ui| {
            ui.label(RichText::new("What happened").font(FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT));
            let explained = explain(&problem.said).map(|(_, body)| body);
            let body = explained.clone().unwrap_or_else(|| problem.title.clone());
            ui.add(egui::Label::new(RichText::new(body).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).wrap());
            if explained.is_some() || problem.title != problem.said {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("The engine says: {}", problem.said))
                            .size(crate::theme::text::SMALL)
                            .color(theme::TEXT_MUTED),
                    )
                    .wrap(),
                );
            }
            if !lines.is_empty() {
                ui.add_space(4.0);
                egui::Frame::NONE.fill(theme::SURFACE).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (number, code) in &lines {
                        let bad = *number == problem.line;
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [30.0, 16.0],
                                egui::Label::new(
                                    RichText::new(format!("{}", number + 1)).monospace().size(crate::theme::text::BODY).color(if bad {
                                        theme::DANGER
                                    } else {
                                        theme::TEXT_MUTED
                                    }),
                                ),
                            );
                            let mut text = RichText::new(code).monospace().size(crate::theme::text::BODY).color(if bad {
                                theme::TEXT
                            } else {
                                theme::TEXT_SECONDARY
                            });
                            if bad {
                                text = text.background_color(theme::a(theme::DANGER, 45));
                            }
                            ui.add(egui::Label::new(text).truncate());
                        });
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if theme::primary_button(ui, "", "Go to the line", "Open the script right there").clicked() {
                    acts.push(Act::OpenAt(problem.path.clone(), problem.line, problem.col));
                }
                if problem.said.to_lowercase().contains("node")
                    && theme::quiet_button(ui, "Show the node list", "Open the Nodes panel to check names").clicked()
                {
                    self.xf.x.zen = false;
                    if self.xf.x.layout.mode(docking::Dock::Parts) == docking::Mode::Hidden {
                        self.xf.x.layout.set(docking::Dock::Parts, docking::Mode::Docked);
                    }
                    self.xf.station = forge::Station::Stage;
                }
                if problem.warn && problem.path.extension().is_some_and(|e| e == "gd") {
                    if let Some(code) = problem.code.clone() {
                        if theme::quiet_button(ui, "Ignore", "Add @warning_ignore above this line so this warning stops").clicked() {
                            acts.push(Act::IgnoreWarning(problem.path.clone(), problem.line, code));
                        }
                    }
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/problems/tests.rs"]
mod tests;
