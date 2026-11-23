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

impl Engine {
    pub(super) fn output_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let all: Vec<String> = self.host.as_ref().and_then(|host| host.log.lock().ok().map(|log| log.iter().rev().take(600).rev().cloned().collect())).unwrap_or_default();
        let mut counts: [usize; 3] = [0, 0, 0];
        for line in &all {
            match level_of(line) {
                Level::Info => counts[0] += 1,
                Level::Warn => counts[1] += 1,
                Level::Error => counts[2] += 1,
            }
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.xf.x.out_info, format!("Messages {}", counts[0]));
            ui.checkbox(&mut self.xf.x.out_warn, format!("Warnings {}", counts[1]));
            ui.checkbox(&mut self.xf.x.out_err, format!("Errors {}", counts[2]));
            ui.separator();
            ui.checkbox(&mut self.xf.x.out_collapse, "Fold repeats");
            if theme::quiet_button(ui, "Clear", "Empty this list").clicked() {
                if let Some(host) = &self.host {
                    if let Ok(mut log) = host.log.lock() {
                        log.clear();
                    }
                }
            }
        });
        let shown: Vec<String> = all
            .into_iter()
            .filter(|line| !line.is_empty())
            .map(|line| if line.starts_with("Godot Engine v") { "The engine started".to_string() } else { line })
            .filter(|line| match level_of(line) {
                Level::Info => self.xf.x.out_info,
                Level::Warn => self.xf.x.out_warn,
                Level::Error => self.xf.x.out_err,
            })
            .collect();
        let rows: Vec<(String, usize)> = if self.xf.x.out_collapse { collapse(&shown) } else { shown.into_iter().map(|line| (line, 1)).collect() };
        let project: PathBuf = self.project().unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("eng_out").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            for (line, count) in &rows {
                let color: Color32 = match level_of(line) {
                    Level::Error => Color32::from_rgb(230, 100, 90),
                    Level::Warn => Color32::from_rgb(232, 180, 80),
                    Level::Info => theme::BONE2,
                };
                let text: String = if *count > 1 { format!("{line}   x{count}") } else { line.clone() };
                let source: Option<(String, u32)> = source_of(line);
                let response: egui::Response = ui.add(egui::Label::new(RichText::new(text).monospace().size(11.5).color(color)).sense(if source.is_some() { egui::Sense::click() } else { egui::Sense::hover() }));
                if let Some((path, number)) = source {
                    if response.on_hover_text("Click to open the file at this line").clicked() {
                        let file: PathBuf = project.join(path.trim_start_matches("res://"));
                        acts.push(Act::OpenAt(file, number, 0));
                    }
                }
            }
        });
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
}
