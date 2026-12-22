use egui::{Painter, Pos2, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// What the heat follows: the node dropped on the Stage's Heat button for the scene being played (user, 2026-12-21),
// else a node in the kiln_player or player group. `{follow}` is a JSON object (scene file -> node path), which GDScript
// reads as a Dictionary literal.
const PROBE: &str = r#"extends RefCounted
func run():
	var tree = Engine.get_main_loop()
	var follow = {follow}
	var player = null
	var current = tree.current_scene
	if current != null and follow.has(current.scene_file_path):
		player = current.get_node_or_null(NodePath(follow[current.scene_file_path]))
	if player == null:
		var found = tree.get_nodes_in_group("kiln_player")
		if found.is_empty():
			found = tree.get_nodes_in_group("player")
		if found.is_empty():
			return ""
		player = found[0]
	var kind = 2 if player is Node2D else (3 if player is Node3D else 0)
	if kind == 0:
		return ""
	var scene = ""
	var node = player
	while node != null:
		if node.scene_file_path != "":
			scene = node.scene_file_path
		node = node.get_parent()
	var at = player.global_position
	var depth = at.z if kind == 3 else 0.0
	var gone = 1 if player.get("dead") == true else 0
	return "%s|%d|%f|%f|%f|%d|%d" % [scene, kind, at.x, at.y, depth, player.get_instance_id(), gone]
"#;

/// The script that reads where the followed node is in the running game.
pub(crate) fn probe(follow: &BTreeMap<String, String>) -> String {
    PROBE.replace("{follow}", &serde_json::to_string(follow).unwrap_or_else(|_| "{}".into()))
}

const EVERY: Duration = Duration::from_millis(250);
const KEPT: usize = 20_000;
const ENDS: usize = 500;
const STALL_SAMPLES: usize = 20;
const STALL_SPREAD_2D: f32 = 32.0;
const STALL_SPREAD_3D: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reading {
    pub scene: String,
    pub dims: u8,
    pub at: [f32; 3],
    pub body: i64,
    pub dead: bool,
}

pub(crate) fn parse(reply: &str) -> Option<Reading> {
    let parts: Vec<&str> = reply.trim().split('|').collect();
    if parts.len() != 7 || parts[0].is_empty() {
        return None;
    }
    let number = |i: usize| parts[i].parse::<f32>().ok().filter(|v| v.is_finite());
    Some(Reading {
        scene: parts[0].to_string(),
        dims: parts[1].parse().ok().filter(|d| *d == 2 || *d == 3)?,
        at: [number(2)?, number(3)?, number(4)?],
        body: parts[5].parse().ok()?,
        dead: parts[6] == "1",
    })
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub(crate) struct SceneHeat {
    pub dims: u8,
    pub path: Vec<[f32; 3]>,
    pub deaths: Vec<[f32; 3]>,
    pub stalls: Vec<[f32; 3]>,
}

fn push_capped(list: &mut Vec<[f32; 3]>, at: [f32; 3], cap: usize) {
    if list.len() >= cap {
        list.drain(..cap / 10);
    }
    list.push(at);
}

#[derive(Default)]
pub(crate) struct PlayHeat {
    pub show: bool,
    pub scenes: BTreeMap<String, SceneHeat>,
    /// Scene file -> path of the node the heat follows in it.
    pub follow: BTreeMap<String, String>,
    last: Option<Reading>,
    still: usize,
    anchor: [f32; 3],
    waiting: Option<mpsc::Receiver<String>>,
    asked: Option<Instant>,
    loaded: Option<PathBuf>,
    changed: bool,
}

/// The heat file on disk: what was recorded and what each scene follows.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    scenes: BTreeMap<String, SceneHeat>,
    #[serde(default)]
    follow: BTreeMap<String, String>,
}

fn file(project: &Path) -> PathBuf {
    project.join(".godot").join("kiln_playheat.json")
}

impl PlayHeat {
    pub(crate) fn record(&mut self, now: Option<Reading>) {
        let before = self.last.take();
        let Some(now) = now else {
            if let Some(was) = before.filter(|w| !w.dead) {
                if let Some(scene) = self.scenes.get_mut(&was.scene) {
                    push_capped(&mut scene.deaths, was.at, ENDS);
                    self.changed = true;
                }
            }
            self.still = 0;
            return;
        };
        if let Some(was) = before.as_ref().filter(|w| w.scene == now.scene && !w.dead) {
            if was.body != now.body || now.dead {
                if let Some(scene) = self.scenes.get_mut(&was.scene) {
                    push_capped(&mut scene.deaths, was.at, ENDS);
                }
                self.still = 0;
            }
        }
        if !now.dead {
            let scene = self.scenes.entry(now.scene.clone()).or_default();
            scene.dims = now.dims;
            push_capped(&mut scene.path, now.at, KEPT);
            let spread = if now.dims == 2 { STALL_SPREAD_2D } else { STALL_SPREAD_3D };
            let moved = (0..3).map(|i| (now.at[i] - self.anchor[i]).powi(2)).sum::<f32>().sqrt();
            if self.still == 0 || moved > spread {
                self.anchor = now.at;
                self.still = 1;
            } else {
                self.still += 1;
                if self.still == STALL_SAMPLES {
                    push_capped(&mut scene.stalls, self.anchor, ENDS);
                }
            }
            self.changed = true;
        }
        self.last = Some(now);
    }

    pub(crate) fn open(&mut self, project: &Path) {
        if self.loaded.as_deref() == Some(project) {
            return;
        }
        let saved: Saved = std::fs::read(file(project)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        (self.scenes, self.follow) = (saved.scenes, saved.follow);
        self.loaded = Some(project.to_path_buf());
        self.last = None;
        self.waiting = None;
        self.changed = false;
    }

    pub(crate) fn save(&mut self) {
        let Some(project) = self.loaded.clone() else { return };
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let target = file(&project);
        if let Some(folder) = target.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(bytes) = serde_json::to_vec(&Saved { scenes: self.scenes.clone(), follow: self.follow.clone() }) {
            let _ = std::fs::write(target, bytes);
        }
    }

    /// Follow this node (a path inside `scene`) from the next reading on.
    pub(crate) fn set_follow(&mut self, scene: &str, node: &str) {
        self.follow.insert(scene.to_string(), node.to_string());
        self.changed = true;
        self.save();
    }

    pub(crate) fn clear(&mut self, scene: &str) {
        self.scenes.remove(scene);
        self.changed = true;
        self.save();
    }

    pub(crate) fn tick(&mut self, ask: impl FnOnce() -> mpsc::Receiver<String>) {
        if let Some(waiting) = &self.waiting {
            match waiting.try_recv() {
                Ok(reply) => {
                    self.waiting = None;
                    if !reply.starts_with("ERR") {
                        self.record(parse(&reply));
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => self.waiting = None,
            }
        }
        if self.asked.is_none_or(|at| at.elapsed() >= EVERY) {
            self.asked = Some(Instant::now());
            self.waiting = Some(ask());
        }
    }

    pub(crate) fn stopped(&mut self) {
        self.last = None;
        self.still = 0;
        self.waiting = None;
        self.save();
    }

    pub(crate) fn draw(&self, painter: &Painter, scene: &str, dims: u8, place: impl Fn([f32; 3]) -> Option<Pos2>) {
        let Some(heat) = self.scenes.get(scene).filter(|h| h.dims == dims) else { return };
        let mut cells: BTreeMap<(i32, i32), u32> = BTreeMap::new();
        const CELL: f32 = 14.0;
        let clip = painter.clip_rect().expand(CELL);
        for at in &heat.path {
            if let Some(p) = place(*at).filter(|p| clip.contains(*p)) {
                *cells.entry(((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)).or_default() += 1;
            }
        }
        let most = cells.values().copied().max().unwrap_or(1) as f32;
        for ((x, y), count) in cells {
            let warmth = ((count as f32).ln_1p() / most.ln_1p()).clamp(0.0, 1.0);
            let colour = crate::theme::a(crate::theme::ACCENT.lerp_to_gamma(crate::theme::WARNING, warmth), (50.0 + 110.0 * warmth) as u8);
            painter.circle_filled(pos2((x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL), CELL * 0.55, colour);
        }
        for at in &heat.stalls {
            if let Some(p) = place(*at) {
                painter.circle_stroke(p, 11.0, Stroke::new(2.0, crate::theme::DECORATION));
            }
        }
        for at in &heat.deaths {
            if let Some(p) = place(*at) {
                for arm in [vec2(6.0, 6.0), vec2(6.0, -6.0)] {
                    painter.line_segment([p - arm, p + arm], Stroke::new(3.0, crate::theme::DANGER));
                }
            }
        }
        let area = painter.clip_rect();
        painter.text(
            area.left_bottom() + vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            format!("Play heat: {} stops, {} deaths. Glow shows where the player went", heat.stalls.len(), heat.deaths.len()),
            egui::FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT_SECONDARY,
        );
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/playheat/playheat.rs"]
mod tests;
