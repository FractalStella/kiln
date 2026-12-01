use super::dbg::Var;
use super::*;
use eframe::egui::{Color32, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::collections::{BTreeMap, VecDeque};

const HISTORY: usize = 300;
pub const PAGES: [&str; 5] = ["Frames", "Network", "Video memory", "Audio meters", "Clicked control"];

#[derive(Default)]
pub struct MoreDebug {
    pub page: usize,
    pub network_on: bool,
    pub bandwidth: VecDeque<(i64, i64)>,
    pub rpc: BTreeMap<String, [i64; 4]>,
    pub memory: Vec<(String, String, String, i64)>,
    pub memory_asked: Option<Instant>,
    pub clicked: Vec<(String, String)>,
    pub audio_at: Option<Instant>,
}

impl MoreDebug {
    pub(super) fn take_bandwidth(&mut self, data: &[Var]) {
        let value = |i: usize| data.get(i).map_or(0, |v| v.int());
        self.bandwidth.push_back((value(0), value(1)));
        while self.bandwidth.len() > HISTORY {
            self.bandwidth.pop_front();
        }
    }

    pub(super) fn take_rpc(&mut self, data: &[Var]) {
        for chunk in data.get(1..).unwrap_or(&[]).chunks_exact(6) {
            let entry: &mut [i64; 4] = self.rpc.entry(chunk[1].text()).or_default();
            for (slot, value) in entry.iter_mut().zip(&chunk[2..6]) {
                *slot += value.int();
            }
        }
    }

    pub(super) fn take_memory(&mut self, data: &[Var]) {
        self.memory = data.get(1..).unwrap_or(&[]).chunks_exact(4).map(|c| (c[0].text(), c[1].text(), c[2].text(), c[3].int())).collect();
        self.memory.sort_by_key(|row| std::cmp::Reverse(row.3));
    }

    pub(super) fn take_click(&mut self, data: &[Var]) {
        let text = |i: usize| data.get(i).map(|v| v.text()).unwrap_or_default();
        self.clicked.insert(0, (text(0), text(1)));
        self.clicked.truncate(30);
    }
}

pub(super) fn bytes_text(bytes: i64) -> String {
    let value: f64 = bytes.max(0) as f64;
    if value >= 1_048_576.0 {
        format!("{:.2} MB", value / 1_048_576.0)
    } else if value >= 1024.0 {
        format!("{:.1} KB", value / 1024.0)
    } else {
        format!("{value:.0} B")
    }
}

fn graph(ui: &mut egui::Ui, values: &VecDeque<(i64, i64)>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 70.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, theme::INK0);
    let top: f32 = values.iter().map(|v| v.0.max(v.1)).max().unwrap_or(1).max(1) as f32;
    for (pick, color) in [(0usize, Color32::from_rgb(90, 170, 230)), (1, theme::EMBER_HI)] {
        let points: Vec<egui::Pos2> = values
            .iter()
            .enumerate()
            .map(|(at, v)| {
                let value: f32 = if pick == 0 { v.0 } else { v.1 } as f32;
                pos2(rect.left() + at as f32 / HISTORY as f32 * rect.width(), rect.bottom() - 4.0 - value / top * (rect.height() - 8.0))
            })
            .collect();
        if points.len() > 1 {
            ui.painter().add(egui::Shape::line(points, Stroke::new(1.5, color)));
        }
    }
}

impl Engine {
    pub(super) fn debug_pages(&mut self, ui: &mut egui::Ui) -> bool {
        ui.horizontal_wrapped(|ui| {
            for (index, name) in PAGES.iter().enumerate() {
                if ui.selectable_label(self.xf.x.netdbg.page == index, *name).clicked() {
                    self.xf.x.netdbg.page = index;
                }
            }
        });
        match self.xf.x.netdbg.page {
            1 => self.network_page(ui),
            2 => self.memory_page(ui),
            3 => self.audio_page(ui),
            4 => self.click_page(ui),
            _ => return false,
        }
        true
    }

    fn debugger_ready(&self) -> bool {
        self.playing && self.dbg.as_ref().is_some_and(|d| d.is_connected())
    }

    fn network_page(&mut self, ui: &mut egui::Ui) {
        if !self.debugger_ready() {
            self.xf.x.netdbg.network_on = false;
            ui.label(RichText::new("Press Play to measure the multiplayer traffic of the running game.").color(theme::BONE3));
        } else if !self.xf.x.netdbg.network_on {
            self.xf.x.netdbg.network_on = true;
            self.xf.x.netdbg.bandwidth.clear();
            self.xf.x.netdbg.rpc.clear();
            if let Some(d) = &self.dbg {
                for name in ["profiler:multiplayer:bandwidth", "profiler:multiplayer:rpc"] {
                    d.send(name, vec![Var::Bool(true), Var::Arr(vec![])]);
                }
            }
        }
        let (down, up): (i64, i64) = self.xf.x.netdbg.bandwidth.back().copied().unwrap_or((0, 0));
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("In {}/s", bytes_text(down))).color(Color32::from_rgb(90, 170, 230)));
            ui.label(RichText::new(format!("Out {}/s", bytes_text(up))).color(theme::EMBER_HI));
            if crate::theme::small(ui, "Clear").clicked() {
                self.xf.x.netdbg.bandwidth.clear();
                self.xf.x.netdbg.rpc.clear();
            }
        });
        graph(ui, &self.xf.x.netdbg.bandwidth);
        egui::ScrollArea::vertical().id_salt("eng_net_rpc").auto_shrink([false, false]).show(ui, |ui| {
            if self.xf.x.netdbg.rpc.is_empty() {
                ui.label(RichText::new("No remote calls yet.").size(12.0).color(theme::BONE3));
            }
            egui::Grid::new("rpc_table").num_columns(5).striped(true).show(ui, |ui| {
                for head in ["Node", "Calls in", "Size in", "Calls out", "Size out"] {
                    ui.label(RichText::new(head).size(11.0).color(theme::BONE3));
                }
                ui.end_row();
                for (path, v) in &self.xf.x.netdbg.rpc {
                    ui.label(path);
                    ui.label(v[0].to_string());
                    ui.label(bytes_text(v[1]));
                    ui.label(v[2].to_string());
                    ui.label(bytes_text(v[3]));
                    ui.end_row();
                }
            });
        });
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }

    fn memory_page(&mut self, ui: &mut egui::Ui) {
        let ready: bool = self.debugger_ready();
        ui.horizontal(|ui| {
            let total: i64 = self.xf.x.netdbg.memory.iter().map(|row| row.3).sum();
            ui.label(format!("{} items, {}", self.xf.x.netdbg.memory.len(), bytes_text(total)));
            let first: bool = self.xf.x.netdbg.memory.is_empty() && self.xf.x.netdbg.memory_asked.is_none();
            if ui.add_enabled(ready, egui::Button::new("Refresh")).on_disabled_hover_text("Play the game first").clicked()
                || (ready && first)
            {
                self.xf.x.netdbg.memory_asked = Some(Instant::now());
                if let Some(d) = &self.dbg {
                    d.send("servers:memory", vec![]);
                }
            }
            if !ready {
                ui.label(RichText::new("Press Play to read the running game's video memory.").color(theme::BONE3));
            }
        });
        egui::ScrollArea::vertical().id_salt("eng_vmem").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("vmem_table").num_columns(4).striped(true).show(ui, |ui| {
                for (path, format, kind, size) in self.xf.x.netdbg.memory.iter().take(300) {
                    ui.label(bytes_text(*size));
                    ui.label(kind);
                    ui.label(RichText::new(format).size(11.0).color(theme::BONE3));
                    ui.label(if path.is_empty() { "(made while running)" } else { path.as_str() });
                    ui.end_row();
                }
            });
        });
    }

    fn audio_page(&mut self, ui: &mut egui::Ui) {
        if !self.playing || self.game_host.is_none() {
            ui.label(RichText::new("Press Play to see the level of each audio bus.").color(theme::BONE3));
            return;
        }
        if self.xf.x.netdbg.audio_at.is_none_or(|at| at.elapsed() > Duration::from_millis(80)) {
            self.xf.x.netdbg.audio_at = Some(Instant::now());
            if let Some(host) = &mut self.game_host {
                host.gaudio();
            }
        }
        let peaks: Vec<(String, f32, f32)> = super::host::AUDIO_PEAKS.lock().map(|p| p.clone()).unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("eng_meters").auto_shrink([false, false]).show(ui, |ui| {
            for (name, left, right) in peaks {
                ui.horizontal(|ui| {
                    ui.add_sized([110.0, 18.0], egui::Label::new(name).truncate());
                    for level in [left, right] {
                        let (rect, _) = ui.allocate_exact_size(vec2(180.0, 10.0), Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, theme::INK0);
                        let filled: f32 = ((level + 60.0) / 66.0).clamp(0.0, 1.0);
                        let color: Color32 = if level > 0.0 {
                            Color32::from_rgb(230, 90, 80)
                        } else if level > -6.0 {
                            theme::EMBER_HI
                        } else {
                            Color32::from_rgb(130, 196, 100)
                        };
                        ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * filled, rect.height())), 2.0, color);
                    }
                    ui.label(
                        RichText::new(if left.max(right) <= -100.0 { "silent".to_string() } else { format!("{:.1} dB", left.max(right)) })
                            .size(11.0)
                            .color(theme::BONE3),
                    );
                });
            }
        });
        ui.ctx().request_repaint_after(Duration::from_millis(80));
    }

    fn click_page(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("The interface node under each click in the running game, newest first.").size(12.0).color(theme::BONE3));
        egui::ScrollArea::vertical().id_salt("eng_clicks").auto_shrink([false, false]).show(ui, |ui| {
            for (path, class) in &self.xf.x.netdbg.clicked {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(class).color(theme::EMBER_HI));
                    ui.label(path);
                });
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/debug_more/tests.rs"]
mod tests;

pub(super) fn member_setter(name: &str, value: &str) -> String {
    let field = name.rsplit('/').next().unwrap_or(name);
    format!("set({}, {})", serde_json::to_string(field).unwrap_or_default(), value.trim())
}
