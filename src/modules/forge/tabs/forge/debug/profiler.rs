use super::*;
use eframe::egui::{Align2, Color32, FontId, Rect, RichText, Stroke, pos2, vec2};
use std::collections::{HashMap, VecDeque};

pub const HISTORY: usize = 360;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sample {
    pub fps: f32,
    pub process_ms: f32,
    pub physics_ms: f32,
    pub render_cpu_ms: f32,
    pub render_gpu_ms: f32,
    pub draws: f32,
    pub objects: f32,
    pub nodes: f32,
    pub memory_mb: f32,
    pub video_mb: f32,
    pub orphans: f32,
    pub pipes: [f32; 5],
    pub pipes_new: f32,
    pub at: f32,
}

pub fn sample_from(value: &Value) -> Sample {
    let number = |key: &str| value[key].as_f64().unwrap_or(0.0) as f32;
    let mut pipes = [0.0_f32; 5];
    if let Some(list) = value["pipes"].as_array() {
        for (slot, v) in pipes.iter_mut().zip(list) {
            *slot = v.as_f64().unwrap_or(0.0) as f32;
        }
    }
    Sample {
        pipes,
        pipes_new: 0.0,
        at: 0.0,
        fps: number("fps"),
        render_cpu_ms: number("render_cpu"),
        render_gpu_ms: number("render_gpu"),
        process_ms: number("time_process"),
        physics_ms: number("time_physics"),
        draws: number("draw"),
        objects: number("objects"),
        nodes: number("nodes"),
        memory_mb: number("mem") / 1048576.0,
        video_mb: number("vram") / 1048576.0,
        orphans: number("orphans"),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneCost {
    pub nodes: usize,
    pub meshes: usize,
    pub lights: usize,
    pub shadow_lights: usize,
    pub particles: u64,
    pub sub_scenes: usize,
    pub textures: usize,
    pub score: u64,
    pub notes: Vec<String>,
}

/// A rough cost of a scene from its .tscn text: what it holds and the usual expensive things.
pub fn scene_cost(text: &str) -> SceneCost {
    let mut c = SceneCost::default();
    let mut kind = String::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("[node ") {
            c.nodes += 1;
            kind = t.split("type=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
            if t.contains("instance=") {
                c.sub_scenes += 1;
            }
            if kind.contains("MeshInstance") || kind == "MultiMeshInstance3D" || kind == "CSGMesh3D" {
                c.meshes += 1;
            }
            if kind.ends_with("Light3D") || kind.ends_with("Light2D") {
                c.lights += 1;
            }
        } else if t.starts_with("[ext_resource") && (t.contains("Texture2D") || t.contains("CompressedTexture")) {
            c.textures += 1;
        } else if t.starts_with("shadow_enabled = true") && (kind.ends_with("Light3D") || kind.ends_with("Light2D")) {
            c.shadow_lights += 1;
        } else if let Some(n) = t.strip_prefix("amount = ").filter(|_| kind.contains("Particles")) {
            c.particles += n.trim().parse::<u64>().unwrap_or(0);
        }
    }
    if text.contains("[node ") && !text.lines().any(|l| l.trim().starts_with("amount = ")) {
        let defaults = text.lines().filter(|l| l.contains("Particles") && l.trim().starts_with("[node ")).count() as u64;
        c.particles += defaults * 8;
    }
    c.score = c.nodes as u64
        + c.meshes as u64 * 4
        + c.lights as u64 * 10
        + c.shadow_lights as u64 * 40
        + c.particles / 10
        + c.textures as u64 * 2;
    if c.shadow_lights > 4 {
        c.notes.push(format!("{} lights cast shadows: each one draws the scene again. Keep it to a few.", c.shadow_lights));
    }
    if c.particles > 5000 {
        c.notes.push(format!("{} particles in total: heavy on phones and the web.", c.particles));
    }
    if c.nodes > 3000 {
        c.notes.push(crate::util::text::pl(format!("{} node(s): consider MultiMesh, TileMap layers or splitting the scene.", c.nodes)));
    }
    if c.meshes > 500 {
        c.notes.push(crate::util::text::pl(format!(
            "{} mesh(es): each is a draw call unless they share materials and use MultiMesh.",
            c.meshes
        )));
    }
    c
}

pub fn nice_top(values: &[f32]) -> f32 {
    let peak: f32 = values.iter().copied().fold(0.0_f32, f32::max).max(1e-3);
    let magnitude: f32 = 10.0_f32.powf(peak.log10().floor());
    for step in [1.0_f32, 2.0, 5.0, 10.0] {
        if magnitude * step >= peak {
            return magnitude * step;
        }
    }
    magnitude * 10.0
}

pub fn stats(values: &[f32]) -> (f32, f32, f32) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let low: f32 = values.iter().copied().fold(f32::MAX, f32::min);
    let high: f32 = values.iter().copied().fold(f32::MIN, f32::max);
    (low, values.iter().sum::<f32>() / values.len() as f32, high)
}

pub fn value_at(values: &[f32], fraction: f32) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    let index: usize = ((fraction.clamp(0.0, 1.0) * (HISTORY - 1) as f32).round() as usize).min(values.len() - 1);
    values.get(index).copied()
}

pub const PIPE_KINDS: [&str; 5] = ["canvas", "mesh", "surface", "draw", "specialization"];

/// A moment when the graphics card had to compile new shader pipelines while the game was already running.
#[derive(Clone, Debug, PartialEq)]
pub struct Stall {
    pub at: f32,
    pub new: [f32; 5],
    pub frame_ms: f32,
}

impl Stall {
    pub fn describe(&self) -> String {
        let total: f32 = self.new.iter().sum();
        let parts: Vec<String> =
            PIPE_KINDS.iter().zip(self.new.iter()).filter(|(_, n)| **n > 0.0).map(|(k, n)| format!("{k} {n:.0}")).collect();
        format!(
            "{:.1} s: {total:.0} new pipeline{} ({}), frame {:.0} ms",
            self.at,
            if total == 1.0 { "" } else { "s" },
            parts.join(", "),
            self.frame_ms
        )
    }
}

/// Compiles in the first seconds are the normal loading work; later ones are what players feel as a hitch.
pub const LOADING_SECONDS: f32 = 3.0;

pub struct Prof {
    pub stalls: Vec<Stall>,
    pub started: Option<Instant>,
    pub samples: VecDeque<Sample>,
    pub paused: bool,
    pub watches: Vec<String>,
    pub results: HashMap<String, (bool, String)>,
    pub stop_on_change: std::collections::HashSet<String>,
    pub input: String,
    pub watch_at: Instant,
    waiting: Option<(Vec<String>, std::sync::mpsc::Receiver<String>)>,
    pub functions: super::fn_profile::Functions,
}

impl Default for Prof {
    fn default() -> Self {
        Prof {
            stalls: Vec::new(),
            started: None,
            samples: VecDeque::new(),
            paused: false,
            watches: Vec::new(),
            results: HashMap::new(),
            input: String::new(),
            watch_at: Instant::now(),
            waiting: None,
            stop_on_change: Default::default(),
            functions: Default::default(),
        }
    }
}

impl Prof {
    pub fn push(&mut self, mut sample: Sample) {
        if self.paused {
            return;
        }
        let started: Instant = *self.started.get_or_insert_with(Instant::now);
        sample.at = started.elapsed().as_secs_f32();
        if let Some(prev) = self.samples.back() {
            let mut new = [0.0_f32; 5];
            for i in 0..5 {
                new[i] = (sample.pipes[i] - prev.pipes[i]).max(0.0);
            }
            sample.pipes_new = new.iter().sum();
            if sample.pipes_new > 0.0 && sample.at > LOADING_SECONDS {
                self.stalls.push(Stall { at: sample.at, new, frame_ms: sample.process_ms + sample.physics_ms });
                if self.stalls.len() > 60 {
                    self.stalls.remove(0);
                }
            }
        }
        if self.samples.len() >= HISTORY {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn series(&self, pick: impl Fn(&Sample) -> f32) -> Vec<f32> {
        self.samples.iter().map(pick).collect()
    }
}

fn chart(ui: &mut egui::Ui, title: &str, about: &str, unit: &str, values: &[f32], color: Color32, size: egui::Vec2) {
    let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter: egui::Painter = ui.painter().clone();
    painter.rect_filled(rect, 8.0, theme::BAR);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 16)), egui::StrokeKind::Inside);
    painter.line_segment(
        [rect.left_top() + vec2(8.0, 0.5), rect.right_top() + vec2(-8.0, 0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 20)),
    );
    painter.line_segment(
        [rect.left_bottom() + vec2(8.0, -0.5), rect.right_bottom() + vec2(-8.0, -0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 140)),
    );
    let top: f32 = nice_top(values);
    let plot: Rect = Rect::from_min_max(rect.min + vec2(8.0, 26.0), rect.max - vec2(8.0, 22.0));
    painter.rect_filled(plot, 4.0, theme::BACKGROUND);
    painter.rect_stroke(plot, 4.0, Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 150)), egui::StrokeKind::Inside);
    for fraction in [0.25_f32, 0.5, 0.75] {
        let y: f32 = plot.bottom() - plot.height() * fraction;
        painter.line_segment(
            [pos2(plot.left() + 1.0, y), pos2(plot.right() - 1.0, y)],
            Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, if fraction == 0.5 { 14 } else { 7 })),
        );
    }
    if values.len() > 1 {
        let points: Vec<egui::Pos2> = values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                pos2(
                    plot.left() + plot.width() * index as f32 / (HISTORY - 1) as f32,
                    (plot.bottom() - 2.0) - (plot.height() - 4.0) * (value / top).clamp(0.0, 1.0),
                )
            })
            .collect();
        painter.add(egui::Shape::line(points.clone(), Stroke::new(4.0, theme::a(color, 28))));
        painter.add(egui::Shape::line(points, Stroke::new(1.6, color)));
    }
    let latest: f32 = values.last().copied().unwrap_or(0.0);
    painter.text(
        rect.left_top() + vec2(10.0, 7.0),
        Align2::LEFT_TOP,
        title,
        FontId::new(crate::theme::text::BODY, theme::medium()),
        theme::TEXT,
    );
    painter.text(
        rect.right_top() + vec2(-10.0, 7.0),
        Align2::RIGHT_TOP,
        format!("{latest:.1} {unit}").trim_end().to_string(),
        FontId::monospace(crate::theme::text::SMALL),
        color,
    );
    painter.text(
        plot.right_top() + vec2(-3.0, 2.0),
        Align2::RIGHT_TOP,
        format!("{top}"),
        FontId::monospace(crate::theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    let (low, mean, high): (f32, f32, f32) = stats(values);
    painter.text(
        pos2(rect.left() + 10.0, rect.bottom() - 6.0),
        Align2::LEFT_BOTTOM,
        format!("min {low:.1}   avg {mean:.1}   max {high:.1}"),
        FontId::monospace(crate::theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    if let Some(pointer) = response.hover_pos().filter(|pos| plot.contains(*pos)) {
        let fraction: f32 = (pointer.x - plot.left()) / plot.width();
        if let Some(value) = value_at(values, fraction) {
            painter.line_segment(
                [pos2(pointer.x, plot.top()), pos2(pointer.x, plot.bottom())],
                Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 60)),
            );
            painter.text(
                pos2(pointer.x, plot.bottom() - 2.0),
                Align2::CENTER_BOTTOM,
                format!("{value:.1} {unit}"),
                FontId::monospace(crate::theme::text::SMALL),
                crate::theme::TEXT,
            );
        }
    } else {
        crate::ui::tip::titled(response, title, about);
    }
}

pub(super) fn watch_script(node: &str, expressions: &[String]) -> String {
    let quoted = |text: &str| serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
    let list: Vec<String> = expressions.iter().map(|e| quoted(e)).collect();
    format!(
        "extends RefCounted\nfunc run():\n\tvar tree = Engine.get_main_loop()\n\tvar path := {}\n\tvar node: Node = null\n\tif path.begins_with(\"/\"):\n\t\tnode = tree.root.get_node_or_null(path)\n\telif tree.current_scene != null:\n\t\tnode = tree.current_scene if path == \".\" else tree.current_scene.get_node_or_null(path)\n\tif node == null:\n\t\tnode = tree.root.get_node_or_null(path)\n\tvar out := []\n\tfor text in [{}]:\n\t\tvar asked := Expression.new()\n\t\tif node == null:\n\t\t\tout.append([false, \"That node is gone\"])\n\t\telif asked.parse(text) != OK:\n\t\t\tout.append([false, asked.get_error_text()])\n\t\telse:\n\t\t\tvar value = asked.execute([], node, false)\n\t\t\tif asked.has_execute_failed():\n\t\t\t\tout.append([false, asked.get_error_text()])\n\t\t\telse:\n\t\t\t\tout.append([true, str(value)])\n\treturn JSON.stringify(out)\n",
        quoted(node),
        list.join(", ")
    )
}

pub(super) fn watch_answers(reply: &str) -> Vec<(bool, String)> {
    serde_json::from_str::<Vec<(bool, String)>>(reply.trim()).unwrap_or_default()
}

impl Engine {
    pub(super) fn profiler_active(&self) -> bool {
        self.tool_open(Bottom::Profiler) && self.playing && !self.xf.x.prof.paused
    }

    pub(super) fn watch_sync(&mut self) {
        if !self.playing
            || self.remote_sel.is_empty()
            || self.xf.x.prof.watches.is_empty()
            || self.xf.x.prof.watch_at.elapsed() < Duration::from_millis(600)
        {
            return;
        }
        self.xf.x.prof.watch_at = Instant::now();
        if self.game_host.is_some() {
            self.watch_in_game();
            return;
        }
        let selected: String = self.remote_sel.clone();
        for expression in self.xf.x.prof.watches.clone() {
            self.call("play_eval", json!([selected.clone(), expression.clone()]), Rk::Watch(expression));
        }
    }

    fn watch_in_game(&mut self) {
        if let Some(waiting) = &self.xf.x.prof.waiting {
            match waiting.1.try_recv() {
                Ok(reply) => {
                    let asked = waiting.0.clone();
                    self.xf.x.prof.waiting = None;
                    let mut changed: Option<(String, String, String)> = None;
                    for (expression, result) in asked.into_iter().zip(watch_answers(&reply)) {
                        let before = self.xf.x.prof.results.get(&expression).cloned();
                        if self.xf.x.prof.stop_on_change.contains(&expression) && result.0 {
                            if let Some((true, old)) = before.filter(|b| b.1 != result.1) {
                                changed.get_or_insert((expression.clone(), old, result.1.clone()));
                            }
                        }
                        self.xf.x.prof.results.insert(expression, result);
                    }
                    if let Some((expression, old, new)) = changed.filter(|_| !self.xf.paused_game) {
                        self.toggle_pause();
                        crate::modules::notify(crate::modules::Level::Warn, format!("Paused: {expression} changed from {old} to {new}"));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.xf.x.prof.waiting = None,
            }
        }
        let expressions = self.xf.x.prof.watches.clone();
        let script = watch_script(&self.remote_sel, &expressions);
        if let Some(game) = &mut self.game_host {
            self.xf.x.prof.waiting = Some((expressions, game.eval(&script)));
        }
    }

    pub(super) fn profiler_panel(&mut self, ui: &mut egui::Ui) {
        if self.debug_pages(ui) {
            return;
        }
        crate::theme::kit::Fold::new("Script functions").id_salt("script_functions").show(ui, |ui| self.functions_panel(ui));
        if let (Some(scene), Some(project)) = (self.scene.as_ref().map(|s| s.path.clone()), self.project()) {
            let file = project.join(scene.trim_start_matches("res://"));
            if let Ok(text) = std::fs::read_to_string(&file) {
                let cost = scene_cost(&text);
                crate::theme::kit::Fold::new(format!("Scene cost: {} ({})", cost.score, scene.rsplit('/').next().unwrap_or("")))
                    .id_salt("scene_cost")
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(crate::util::text::pl(format!(
                                "{} node(s), {} mesh(es), {} lights ({} with shadows), {} particles, {} picture(s), {} sub-scenes",
                                cost.nodes, cost.meshes, cost.lights, cost.shadow_lights, cost.particles, cost.textures, cost.sub_scenes
                            )))
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_SECONDARY),
                        );
                        for n in &cost.notes {
                            crate::theme::note(ui, crate::theme::Tone::Gold, n);
                        }
                        ui.label(
                            RichText::new("An estimate from the scene file; Play and watch the charts for the real cost.")
                                .size(crate::theme::text::SMALL)
                                .color(theme::TEXT_MUTED),
                        );
                    });
            }
        }
        ui.horizontal_wrapped(|ui| {
            use crate::theme::Tone;
            use crate::theme::kit::chip;
            use crate::ui::tip::titled as tip;
            let paused: bool = self.xf.x.prof.paused;
            let (word, tone, why): (&str, Tone, &str) = if !self.playing {
                ("Idle", Tone::Plain, "Play the game to record. The charts fill while it runs.")
            } else if paused {
                ("Paused", Tone::Gold, "Recording is paused, so the charts hold still.")
            } else {
                ("Recording", Tone::Moss, "Sampling the running game five times a second.")
            };
            tip(chip(ui, word, tone), word, why);
            if self.playing {
                ui.label(
                    RichText::new(format!("{} samples", self.xf.x.prof.samples.len()))
                        .color(theme::TEXT_MUTED)
                        .size(crate::theme::text::BODY),
                );
            } else {
                ui.label(
                    RichText::new("Play the game to record. Charts fill while it runs.")
                        .color(theme::TEXT_MUTED)
                        .size(crate::theme::text::BODY),
                );
            }
            if tip(
                theme::quiet_button(ui, if paused { "Resume" } else { "Pause recording" }, ""),
                if paused { "Resume recording" } else { "Pause recording" },
                "Stops adding samples so you can look at a spike.",
            )
            .clicked()
            {
                self.xf.x.prof.paused = !self.xf.x.prof.paused;
            }
            if theme::quiet_button(ui, "Clear", "Start the charts again").clicked() {
                self.xf.x.prof.samples.clear();
                self.xf.x.prof.stalls.clear();
                self.xf.x.prof.started = None;
            }
        });
        let avail: f32 = ui.available_width();
        let cols: usize = ((avail + 8.0) / (230.0 + 8.0)).floor().clamp(1.0, 4.0) as usize;
        let width: f32 = ((avail - 8.0 * (cols as f32 - 1.0)) / cols as f32 - 1.0).max(160.0);
        let size: egui::Vec2 = vec2(width, 108.0);
        let prof: &Prof = &self.xf.x.prof;
        let series: [(&str, &str, &str, Vec<f32>, Color32); 10] = [
            (
                "Render CPU",
                "Milliseconds the CPU spends preparing and sending the picture each frame (the Visual Profiler's CPU line). High values mean too many objects, lights or draw calls.",
                "ms",
                prof.series(|s| s.render_cpu_ms),
                crate::theme::INFO,
            ),
            (
                "Render GPU",
                "Milliseconds the graphics card spends drawing each frame. High values mean heavy shaders, shadows, effects or resolution.",
                "ms",
                prof.series(|s| s.render_gpu_ms),
                crate::theme::GROUP_1,
            ),
            (
                "Frame time",
                "Milliseconds the scripts and physics take each frame. Keep it under 16 ms for 60 frames a second.",
                "ms",
                prof.series(|s| s.process_ms + s.physics_ms),
                crate::theme::GROUP_2,
            ),
            (
                "Draw calls",
                "How many times the game asks the graphics card to draw something. Fewer is faster; merge meshes and share materials to lower it.",
                "",
                prof.series(|s| s.draws),
                crate::theme::GROUP_5,
            ),
            ("Nodes running", "How many nodes (nodes) exist in the running game.", "", prof.series(|s| s.nodes), crate::theme::GROUP_3),
            (
                "Memory",
                "Memory the game uses, in megabytes. A line that keeps climbing is a leak.",
                "MB",
                prof.series(|s| s.memory_mb),
                crate::theme::GROUP_8,
            ),
            ("FPS", "Frames drawn each second.", "", prof.series(|s| s.fps), crate::theme::GROUP_4),
            ("Objects drawn", "How many objects were drawn this frame.", "", prof.series(|s| s.objects), crate::theme::GROUP_7),
            (
                "Video memory",
                "Memory used on the graphics card by pictures, models and shaders.",
                "MB",
                prof.series(|s| s.video_mb),
                crate::theme::GROUP_6,
            ),
            (
                "Orphan nodes",
                "Nodes that exist but are not in the scene tree. Anything above zero that keeps growing is a leak: free them with queue_free().",
                "",
                prof.series(|s| s.orphans),
                crate::theme::DECORATION,
            ),
        ];
        for row in series.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (title, about, unit, values, color) in row {
                    chart(ui, title, about, unit, values, *color, size);
                }
            });
        }
        let pipes: Vec<f32> = prof.series(|s| s.pipes_new);
        let total: f32 = prof.samples.back().map_or(0.0, |s| s.pipes.iter().sum());
        let late: usize = prof.stalls.len();
        let side_by_side: bool = avail > width * 2.0 + 16.0;
        let notes = |ui: &mut egui::Ui| {
            ui.label(
                RichText::new(format!("{total:.0} pipelines compiled in this run, {late} after the first {LOADING_SECONDS:.0} s"))
                    .size(crate::theme::text::BODY)
                    .color(if late > 0 { crate::theme::WARNING } else { theme::TEXT_SECONDARY }),
            );
            if late == 0 {
                crate::theme::note(
                    ui,
                    crate::theme::Tone::Moss,
                    "Nothing compiled while playing: no shader hitches so far. Compiles during loading are normal.",
                );
            } else {
                crate::theme::note(
                    ui,
                    crate::theme::Tone::Gold,
                    "A compile while playing is a hitch players feel, usually the first time an effect shows. Godot precompiles what a scene uses while it loads (Forward+ and Mobile); load effects with the scene instead of later. On Compatibility, show new materials once during loading.",
                );
                for stall in prof.stalls.iter().rev().take(5) {
                    ui.add(
                        egui::Label::new(
                            RichText::new(stall.describe()).monospace().size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY),
                        )
                        .wrap(),
                    );
                }
            }
        };
        if side_by_side {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                chart(
                    ui,
                    "New shader pipelines",
                    "Shader programs the graphics card had to build this moment. Spikes after the first seconds are hitches players feel.",
                    "",
                    &pipes,
                    crate::theme::GROUP_1,
                    size,
                );
                ui.vertical(|ui| {
                    ui.set_width((avail - width - 12.0).max(120.0));
                    notes(ui);
                });
            });
        } else {
            chart(
                ui,
                "New shader pipelines",
                "Shader programs the graphics card had to build this moment. Spikes after the first seconds are hitches players feel.",
                "",
                &pipes,
                crate::theme::GROUP_1,
                size,
            );
            notes(ui);
        }
        if let Some(last) = prof.samples.back() {
            ui.add(egui::Label::new(RichText::new(crate::util::text::pl(format!("{:.0} fps   scripts {:.2} ms   physics {:.2} ms   {:.0} object(s) drawn   video memory {:.0} MB   {:.0} orphan node(s)", last.fps, last.process_ms, last.physics_ms, last.objects, last.video_mb, last.orphans))).monospace().size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY)).wrap());
        }
    }

    pub(super) fn send_function_profiling(&mut self, on: bool) {
        if let Some(d) = &self.dbg {
            let options = if on { vec![super::dbg::Var::Int(64)] } else { vec![] };
            d.send("profiler:servers", vec![super::dbg::Var::Bool(on), super::dbg::Var::Arr(options)]);
        }
    }

    pub(super) fn functions_panel(&mut self, ui: &mut egui::Ui) {
        let connected = self.playing && self.dbg.as_ref().is_some_and(|d| d.is_connected());
        if !connected {
            self.xf.x.prof.functions.asked = false;
        } else if self.xf.x.prof.functions.on && !self.xf.x.prof.functions.asked {
            self.send_function_profiling(true);
            self.xf.x.prof.functions.asked = true;
        }
        let mut wanted = self.xf.x.prof.functions.on;
        ui.horizontal(|ui| {
            if crate::forge_ui::toggle(ui, &mut wanted, "Time each script function", "Slows the game a little while it is on") {
                self.xf.x.prof.functions.on = wanted;
                if wanted {
                    self.xf.x.prof.functions.restart();
                } else if connected {
                    self.send_function_profiling(false);
                    self.xf.x.prof.functions.asked = false;
                }
            }
            if self.xf.x.prof.functions.frames > 0 && crate::theme::btn(ui, "Clear").clicked() {
                self.xf.x.prof.functions.spent.clear();
                self.xf.x.prof.functions.frames = 0;
            }
        });
        let rows = self.xf.x.prof.functions.rows();
        if rows.is_empty() {
            return;
        }
        egui::Grid::new("function_times").num_columns(4).striped(true).spacing(egui::vec2(14.0, 3.0)).show(ui, |ui| {
            for title in ["Function", "Calls", "Own ms", "With children ms"] {
                ui.label(RichText::new(title).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            }
            ui.end_row();
            for (name, spent) in rows.into_iter().take(40) {
                ui.add(egui::Label::new(RichText::new(name).monospace().size(crate::theme::text::SMALL)).truncate());
                ui.label(spent.calls.to_string());
                ui.label(format!("{:.2}", spent.own * 1000.0));
                ui.label(format!("{:.2}", spent.whole * 1000.0));
                ui.end_row();
            }
        });
    }

    pub(super) fn watches_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let _ = acts;
        ui.add_space(4.0);
        ui.label(RichText::new("Watches").size(crate::theme::text::SMALL).color(theme::ACCENT));
        ui.add(
            egui::Label::new(
                RichText::new(if self.remote_sel.is_empty() {
                    "Pick a running node in the Debugger or the Game view, then watch expressions on it, like position or velocity.length()"
                        .to_string()
                } else {
                    format!("Watching on {}", self.remote_sel)
                })
                .color(theme::TEXT_MUTED)
                .size(crate::theme::text::BODY),
            )
            .wrap(),
        );
        ui.horizontal(|ui| {
            let response: egui::Response = ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.xf.x.prof.input)
                    .hint_text("Expression, for example position.x * 2")
                    .desired_width(280.0),
            );
            let add: bool =
                theme::primary_button(ui, "", "Add", "Shows its value on the selected running node, refreshed about twice a second.")
                    .clicked()
                    || (response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
            if add && !self.xf.x.prof.input.trim().is_empty() {
                let expression: String = std::mem::take(&mut self.xf.x.prof.input).trim().to_string();
                if !self.xf.x.prof.watches.contains(&expression) {
                    self.xf.x.prof.watches.push(expression);
                }
            }
        });
        let mut remove: Option<usize> = None;
        let mut toggled: Option<(String, bool)> = None;
        for (index, expression) in self.xf.x.prof.watches.iter().enumerate() {
            ui.horizontal(|ui| {
                crate::theme::kit::row_label(ui, expression, 240.0);
                match self.xf.x.prof.results.get(expression) {
                    Some((true, value)) => {
                        crate::theme::kit::shown_value(ui, value, false);
                    }
                    Some((false, error)) => {
                        ui.add(egui::Label::new(RichText::new(error).size(crate::theme::text::SMALL).color(crate::theme::DANGER)).wrap());
                    }
                    None => {
                        ui.label(RichText::new("...").color(theme::TEXT_MUTED));
                    }
                };
                let mut stop = self.xf.x.prof.stop_on_change.contains(expression);
                if crate::theme::kit::checkbox(ui, &mut stop, "Pause when it changes").changed() {
                    toggled = Some((expression.clone(), stop));
                }
                if crate::ui::tip::titled(theme::sbtn(ui, "x"), "Stop watching", "Removes this expression.").clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some((expression, on)) = toggled {
            if on {
                self.xf.x.prof.stop_on_change.insert(expression);
            } else {
                self.xf.x.prof.stop_on_change.remove(&expression);
            }
        }
        if let Some(index) = remove {
            let gone: String = self.xf.x.prof.watches.remove(index);
            self.xf.x.prof.results.remove(&gone);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/debug/profiler/tests.rs"]
mod tests;
