use super::*;
use eframe::egui::{Color32, RichText};

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Info,
    Warn,
    Error,
}

fn level_of(line: &str) -> Level {
    if line.contains("ERROR") {
        Level::Error
    } else if line.contains("WARNING") {
        Level::Warn
    } else {
        Level::Info
    }
}

pub(super) fn source_of(line: &str) -> Option<(String, u32)> {
    let start: usize = line.find("res://")?;
    let rest: &str = &line[start..];
    let end: usize = rest.find(|letter: char| letter.is_whitespace() || letter == ')' || letter == '"').unwrap_or(rest.len());
    let token: &str = &rest[..end];
    let (path, number): (&str, &str) = token.rsplit_once(':')?;
    let line_number: u32 = number.trim_end_matches(|letter: char| !letter.is_ascii_digit()).parse().ok()?;
    Some((path.to_string(), line_number))
}

pub(super) fn is_continuation(line: &str) -> bool {
    let trimmed: &str = line.trim_start();
    (line.starts_with(char::is_whitespace) && (trimmed.starts_with("at:") || trimmed.starts_with("GDScript backtrace") || trimmed.starts_with('['))) || trimmed.starts_with("<GDScript") || trimmed.starts_with("<C++")
}

pub(super) fn group(lines: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if is_continuation(line) {
            if let Some(last) = out.last_mut() {
                if level_of(&last[0]) != Level::Info {
                    last.push(line.clone());
                    continue;
                }
            }
        }
        out.push(vec![line.clone()]);
    }
    out
}

pub(super) fn group_source(lines: &[String]) -> Option<(String, u32)> {
    lines.iter().skip(1).find_map(|line| source_of(line)).or_else(|| lines.first().and_then(|line| source_of(line)))
}

pub(super) fn collapse(lines: &[String]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for line in lines {
        match out.last_mut() {
            Some((last, count)) if last == line => *count += 1,
            _ => out.push((line.clone(), 1)),
        }
    }
    out
}

fn collapse_groups(groups: Vec<Vec<String>>) -> Vec<(Vec<String>, usize)> {
    let mut out: Vec<(Vec<String>, usize)> = Vec::new();
    for g in groups {
        match out.last_mut() {
            Some((last, count)) if *last == g => *count += 1,
            _ => out.push((g, 1)),
        }
    }
    out
}

impl Engine {
    pub(super) fn output_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let all: Vec<String> = self.host.as_ref().and_then(|host| host.log.lock().ok().map(|log| log.iter().rev().take(600).rev().cloned().collect())).unwrap_or_default();
        let groups: Vec<Vec<String>> = group(&all);
        let mut counts: [usize; 3] = [0, 0, 0];
        for g in &groups {
            match level_of(&g[0]) {
                Level::Info => counts[0] += 1,
                Level::Warn => counts[1] += 1,
                Level::Error => counts[2] += 1,
            }
        }
        ui.horizontal_wrapped(|ui| {
            use crate::forge_ui::{filter_chip, Tone};
            filter_chip(ui, &mut self.xf.x.out_info, &format!("Messages {}", counts[0]), Tone::Plain, "Show or hide ordinary messages and print() output.");
            filter_chip(ui, &mut self.xf.x.out_warn, &format!("Warnings {}", counts[1]), Tone::Gold, "Show or hide warnings.");
            filter_chip(ui, &mut self.xf.x.out_err, &format!("Errors {}", counts[2]), Tone::Rust, "Show or hide errors.");
            filter_chip(ui, &mut self.xf.x.out_collapse, "Fold repeats", Tone::Teal, "Lines that repeat are shown once with a count.");
            if theme::quiet_button(ui, "Clear", "Empty this list").clicked() {
                if let Some(host) = &self.host {
                    if let Ok(mut log) = host.log.lock() {
                        log.clear();
                    }
                }
            }
        });
        let shown: Vec<Vec<String>> = groups
            .into_iter()
            .map(|g| g.into_iter().map(|line| if line.starts_with("Godot Engine v") { "The engine started".to_string() } else { line }).collect::<Vec<String>>())
            .filter(|g| match level_of(&g[0]) {
                Level::Info => self.xf.x.out_info,
                Level::Warn => self.xf.x.out_warn,
                Level::Error => self.xf.x.out_err,
            })
            .collect();
        let rows: Vec<(Vec<String>, usize)> = if self.xf.x.out_collapse { collapse_groups(shown) } else { shown.into_iter().map(|g| (g, 1)).collect() };
        let project: PathBuf = self.project().unwrap_or_default();
        if rows.is_empty() { crate::forge_ui::empty(ui, "text", "No messages", "Print lines, warnings and errors from the engine and your game show up here."); return; }
        egui::Frame::NONE.fill(theme::INK0).corner_radius(8).stroke(egui::Stroke::new(1.0, Color32::from_black_alpha(140))).inner_margin(egui::Margin::same(6)).show(ui, |ui| { ui.set_min_height((ui.available_height() - 12.0).max(40.0)); egui::ScrollArea::vertical().id_salt("eng_out").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (lines, count) in &rows {
                let level: Level = level_of(&lines[0]);
                let color: Color32 = match level {
                    Level::Error => Color32::from_rgb(230, 100, 90),
                    Level::Warn => Color32::from_rgb(232, 180, 80),
                    Level::Info => theme::BONE2,
                };
                let source: Option<(String, u32)> = group_source(lines);
                let mut open: bool = false;
                for (index, line) in lines.iter().enumerate() {
                    let text: String = if index == 0 && *count > 1 { format!("{line}   x{count}") } else if index == 0 { line.clone() } else { format!("    {}", line.trim_start()) };
                    let shade: Color32 = if index == 0 { color } else { color.gamma_multiply(0.78) };
                    let mut label: egui::Label = egui::Label::new(RichText::new(text).monospace().size(11.5).color(shade));
                    if source.is_some() {
                        label = label.sense(egui::Sense::click());
                    }
                    let response: egui::Response = ui.add(label);
                    if let Some((path, number)) = &source {
                        let response: egui::Response = response.on_hover_text(format!("Click to open {path} at line {number}")).on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            open = true;
                        }
                    }
                }
                if open {
                    if let Some((path, number)) = source {
                        let file: PathBuf = project.join(path.trim_start_matches("res://"));
                        acts.push(Act::OpenAt(file, number.saturating_sub(1), 0));
                    }
                }
            }
        }); });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_are_found_in_error_lines() {
        assert_eq!(source_of("SCRIPT ERROR: Parse Error at res://player/mover.gd:42 - oops"), Some(("res://player/mover.gd".to_string(), 42)));
        assert_eq!(source_of("   at: _ready (res://main.gd:7)"), Some(("res://main.gd".to_string(), 7)));
        assert_eq!(source_of("plain line"), None);
        assert_eq!(source_of("see res://a.png for details"), None);
    }

    #[test]
    fn repeats_fold_into_counts() {
        let lines: Vec<String> = ["a", "a", "a", "b", "a"].iter().map(|text| text.to_string()).collect();
        assert_eq!(collapse(&lines), vec![("a".to_string(), 3), ("b".to_string(), 1), ("a".to_string(), 1)]);
    }

    #[test]
    fn levels_come_from_the_prefix() {
        assert!(level_of("ERROR: x") == Level::Error && level_of("WARNING: x") == Level::Warn && level_of("hi") == Level::Info);
    }

    #[test]
    fn error_locations_on_the_next_line_belong_to_the_error() {
        let lines: Vec<String> = ["hello", "SCRIPT ERROR: Invalid call. Nonexistent function 'is_active' in base 'Control'.", "          at: _process (res://scripts/boom.gd:3)", "after"].iter().map(|l| l.to_string()).collect();
        let g = group(&lines);
        assert_eq!(g.len(), 3, "{g:?}");
        assert_eq!(g[1].len(), 2);
        assert_eq!(group_source(&g[1]), Some(("res://scripts/boom.gd".to_string(), 3)));
        assert_eq!(group_source(&g[0]), None);
        assert!(is_continuation("   at: x (res://a.gd:1)") && !is_continuation("at: nothing"));
    }

    #[test]
    fn a_location_line_after_plain_output_is_not_glued_to_it() {
        let lines: Vec<String> = ["info line", "   at: f (res://a.gd:9)"].iter().map(|l| l.to_string()).collect();
        assert_eq!(group(&lines).len(), 2);
    }
}
