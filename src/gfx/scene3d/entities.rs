use super::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum FK {
    Text,
    Num,
    Bool,
    Vec3,
    Target,
    File,
}
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FK,
    pub default: &'static str,
    pub tip: &'static str,
}
pub struct Class {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: u8,
    pub tip: &'static str,
    pub fields: &'static [Field],
}
const fn f(key: &'static str, label: &'static str, kind: FK, default: &'static str, tip: &'static str) -> Field {
    Field { key, label, kind, default, tip }
}
const TARGET: Field = f("target", "Target", FK::Target, "", "What this sets off: names of other entities, comma separated");
pub const CLASSES: &[Class] = &[
    Class {
        id: "Trigger",
        label: "Trigger",
        kind: 1,
        tip: "When the player walks in: sets off its targets and sends an event your scripts can listen to",
        fields: &[
            TARGET,
            f("event", "Event", FK::Text, "", "Name sent as kiln_event(name) in Godot"),
            f("once", "Only once", FK::Bool, "true", ""),
            f("delay", "Delay (s)", FK::Num, "0", ""),
        ],
    },
    Class {
        id: "KillZone",
        label: "Kill zone",
        kind: 1,
        tip: "The player who enters goes back to the last checkpoint (or the start)",
        fields: &[],
    },
    Class {
        id: "Teleport",
        label: "Teleport",
        kind: 1,
        tip: "Moves the player to its target (a Teleport target)",
        fields: &[f("target", "Destination", FK::Target, "", "A Teleport target")],
    },
    Class {
        id: "Ladder",
        label: "Ladder",
        kind: 1,
        tip: "Inside it the player climbs with forward / back instead of falling",
        fields: &[f("speed", "Climb speed", FK::Num, "3", "m/s")],
    },
    Class {
        id: "Door",
        label: "Door",
        kind: 2,
        tip: "This brush slides open by the offset: when the player comes near (Auto) or when something targets it",
        fields: &[
            f("move", "Opens by", FK::Vec3, "0 2.5 0", "Offset in metres (x y z)"),
            f("speed", "Speed", FK::Num, "2", "m/s"),
            f("wait", "Close after (s)", FK::Num, "3", "-1 stays open"),
            f("auto", "Opens by itself", FK::Bool, "true", "Opens when the player is near"),
        ],
    },
    Class {
        id: "Platform",
        label: "Moving platform",
        kind: 2,
        tip: "Moves back and forth by the offset; targeting it pauses / resumes it",
        fields: &[
            f("move", "Travel", FK::Vec3, "0 0 4", "Offset in metres (x y z)"),
            f("speed", "Speed", FK::Num, "2", "m/s"),
            f("wait", "Wait at ends (s)", FK::Num, "1", ""),
            f("start", "Starts moving", FK::Bool, "true", ""),
        ],
    },
    Class {
        id: "Button",
        label: "Button",
        kind: 2,
        tip: "The player presses E near it to set off its targets",
        fields: &[
            TARGET,
            f("event", "Event", FK::Text, "", ""),
            f("once", "Only once", FK::Bool, "false", ""),
            f("range", "Reach (m)", FK::Num, "2.5", ""),
        ],
    },
    Class {
        id: "EnemySpawn",
        label: "Enemy spawn",
        kind: 0,
        tip: "Where an enemy appears: your script gets kiln_event(\"spawn\") with this marker and its enemy name in metadata",
        fields: &[f("enemy", "Enemy", FK::Text, "enemy", "Name your game uses"), f("count", "Count", FK::Num, "1", "")],
    },
    Class {
        id: "Pickup",
        label: "Pickup",
        kind: 0,
        tip: "An item the player collects by touching it (coin, key, health)",
        fields: &[
            f("item", "Item", FK::Text, "coin", ""),
            f("amount", "Amount", FK::Num, "1", ""),
            f("respawn", "Comes back after (s)", FK::Num, "0", "0 = never"),
        ],
    },
    Class {
        id: "Checkpoint",
        label: "Checkpoint",
        kind: 0,
        tip: "Touching it saves where the player comes back after a kill zone",
        fields: &[f("radius", "Radius", FK::Num, "2", "m")],
    },
    Class {
        id: "Sound",
        label: "Sound",
        kind: 0,
        tip: "A sound in the world: plays by itself or when targeted",
        fields: &[
            f("sound", "Sound file", FK::File, "", ".wav / .ogg / .mp3"),
            f("volume", "Volume (dB)", FK::Num, "0", ""),
            f("loop", "Loops", FK::Bool, "true", ""),
            f("autoplay", "Plays at start", FK::Bool, "true", ""),
            f("range", "Heard up to (m)", FK::Num, "20", ""),
        ],
    },
    Class {
        id: "TeleportTarget",
        label: "Teleport target",
        kind: 0,
        tip: "Where a Teleport sends the player (facing its arrow)",
        fields: &[],
    },
    Class {
        id: "Relay",
        label: "Relay",
        kind: 0,
        tip: "Sets off its targets after a delay when it is set off (chains, timers)",
        fields: &[TARGET, f("delay", "Delay (s)", FK::Num, "1", "")],
    },
];
pub fn class(id: &str) -> Option<&'static Class> {
    CLASSES.iter().find(|c| c.id == id)
}
pub fn class_of(o: &Object) -> Option<&'static Class> {
    o.props.get("class").and_then(|c| class(c))
}
pub fn is_volume(o: &Object) -> bool {
    class_of(o).is_some_and(|c| c.kind == 1)
}
fn targets(o: &Object) -> Vec<String> {
    o.props.get("target").map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

pub fn volume_material(scene: &mut BuildScene, shared: &mut Shared) -> MatId {
    if let Some(m) = scene.materials.iter().find(|m| m.name == "kiln_trigger") {
        return m.id;
    }
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let i = (y * 16 + x) * 4;
            let stripe = (x + y) % 8 < 4;
            px[i..i + 4].copy_from_slice(&if stripe { [255, 140, 40, 120] } else { [255, 170, 60, 70] });
        }
    }
    let t = shared.add_texture("kiln_trigger", 16, 16, px);
    let id = scene.new_material("kiln_trigger", Some(t));
    if let Some(m) = scene.mat_mut(id) {
        m.alpha = AlphaMode::Blend;
        m.unlit = true;
        m.double_sided = true;
    }
    id
}
pub fn set_class(scene: &mut BuildScene, shared: &mut Shared, id: ObjId, cls: Option<&str>) {
    let vm = cls.and_then(class).filter(|c| c.kind == 1).map(|_| volume_material(scene, shared));
    let Some(o) = scene.obj_mut(id) else { return };
    let keep: Vec<String> = CLASSES.iter().flat_map(|c| c.fields.iter().map(|f| f.key.to_string())).collect();
    for k in keep {
        o.props.remove(&k);
    }
    match cls.and_then(class) {
        None => {
            o.props.remove("class");
        }
        Some(c) => {
            o.props.insert("class".into(), c.id.into());
            for fd in c.fields {
                if !fd.default.is_empty() {
                    o.props.insert(fd.key.into(), fd.default.into());
                }
            }
            if let Some(m) = vm {
                o.collision = Collision::None;
                if o.is_mesh() {
                    for f in o.mesh_mut().faces.iter_mut() {
                        f.m = Some(m);
                    }
                }
            }
        }
    }
    scene.touch();
}
pub fn add(scene: &mut BuildScene, sel: &mut Sel, shared: &mut Shared, cls: &str, at: &ops::Place) -> Option<ObjId> {
    let c = class(cls)?;
    let g = scene.grid;
    let p = [ops::snap(at.x, g, at.snap), at.y, ops::snap(at.z, g, at.snap)];
    let id = if c.kind == 0 {
        let id = scene.add_object(c.id, ObjKind::Empty);
        if let Some(o) = scene.obj_mut(id) {
            o.pos = [p[0], p[1] + 0.5, p[2]];
        }
        id
    } else {
        let s = if c.kind == 1 { [2.0, 2.0, 2.0] } else { [2.0, 2.5, 0.25] };
        let id = scene.add_mesh_object(c.id, emesh::make_box(s[0], s[1], s[2]));
        if let Some(o) = scene.obj_mut(id) {
            o.pos = [p[0], p[1] + s[1] * 0.5, p[2]];
            if c.kind == 2 {
                o.collision = Collision::Trimesh;
            }
        }
        id
    };
    set_class(scene, shared, id, Some(cls));
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    Some(id)
}

impl BuildTab {
    pub(super) fn entity_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, o: &mut Object) -> (bool, bool) {
        let (mut changed, mut done) = (false, false);
        let id = o.id;
        if matches!(o.kind, ObjKind::Light | ObjKind::Camera | ObjKind::Bone | ObjKind::Spawn) {
            return (false, false);
        }
        crate::theme::section(ui, "Entity");
        let cur = class_of(o).map(|c| c.id);
        let mut pick = cur;
        egui::ComboBox::from_id_salt(("ent_class", id))
            .selected_text(cur.and_then(class).map(|c| c.label).unwrap_or("None"))
            .width(170.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, None, "None");
                for c in CLASSES.iter().filter(|c| (c.kind == 0) != o.is_mesh()) {
                    ui.selectable_value(&mut pick, Some(c.id), c.label).on_hover_text(c.tip);
                }
            })
            .response
            .on_hover_text(if o.is_mesh() {
                "Turn this brush into a trigger, kill zone, teleport, ladder, door, platform or button"
            } else {
                "What this marker is in the game"
            });
        if pick != cur {
            let name = o.name.clone();
            set_class(scene, cx.shared, id, pick);
            if let Some(n) = scene.obj(id) {
                *o = Object { name, ..n.clone_light() };
            }
            return (true, true);
        }
        let Some(c) = cur.and_then(class) else { return (false, false) };
        ui.label(egui::RichText::new(c.tip).small().color(crate::theme::BONE3));
        let names: Vec<String> =
            scene.objects.iter().filter(|x| x.id != id && x.props.contains_key("class")).map(|x| x.name.clone()).collect();
        egui::Grid::new(("ent_fields", id)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            for fd in c.fields {
                ui.label(fd.label).on_hover_text(fd.tip);
                let mut v = o.props.get(fd.key).cloned().unwrap_or_else(|| fd.default.to_string());
                match fd.kind {
                    FK::Bool => {
                        let mut b = v == "true";
                        if crate::forge_ui::toggle(ui, &mut b, "", "") {
                            v = b.to_string();
                            changed = true;
                            done = true;
                        }
                    }
                    FK::Num => {
                        let mut x: f32 = v.parse().unwrap_or(0.0);
                        let r = ui.add(crate::theme::drag_value(&mut x).speed(0.05));
                        if r.changed() {
                            v = format!("{}", (x * 1000.0).round() / 1000.0);
                            changed = true;
                        }
                        if r.drag_stopped() || r.lost_focus() {
                            done = true;
                        }
                    }
                    FK::Vec3 => {
                        let mut a: Vec<f32> = v.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                        a.resize(3, 0.0);
                        let mut ch = false;
                        let mut dn = false;
                        ui.horizontal(|ui| {
                            for k in 0..3 {
                                let r = ui.add(crate::theme::drag_value(&mut a[k]).speed(0.05));
                                ch |= r.changed();
                                dn |= r.drag_stopped() || r.lost_focus();
                            }
                        });
                        if ch {
                            v = format!("{} {} {}", a[0], a[1], a[2]);
                            changed = true;
                        }
                        done |= dn;
                    }
                    FK::Target => {
                        ui.horizontal(|ui| {
                            if let Some(n) = super::panels::buffered_text_pub(ui, egui::Id::unique(("ent_t", id, fd.key)), &v) {
                                v = n;
                                changed = true;
                                done = true;
                            }
                            crate::theme::icon_menu(ui, "plus", "", |ui| {
                                if names.is_empty() {
                                    ui.weak("No other entities yet");
                                }
                                for n in &names {
                                    if crate::theme::btn_any(ui, n).clicked() {
                                        let mut l: Vec<String> =
                                            v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                                        if !l.contains(n) {
                                            l.push(n.clone());
                                        }
                                        v = l.join(", ");
                                        changed = true;
                                        done = true;
                                        ui.close();
                                    }
                                }
                            })
                            .response
                            .on_hover_text("Add an entity by name");
                        });
                    }
                    FK::File => {
                        ui.horizontal(|ui| {
                            let short = std::path::Path::new(&v)
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| "none".into());
                            ui.label(short).on_hover_text(&v);
                            if crate::theme::small(ui, "Pick…").clicked() {
                                crate::ui::files::pick("ent_sound", || {
                                    crate::ui::files::Dialog::new().add_filter("Sound", &["wav", "ogg", "mp3"])
                                });
                                self.lv.ent_file = Some((id, fd.key));
                            }
                        });
                    }
                    FK::Text => {
                        if let Some(n) = super::panels::buffered_text_pub(ui, egui::Id::unique(("ent_x", id, fd.key)), &v) {
                            v = n;
                            changed = true;
                            done = true;
                        }
                    }
                }
                if o.props.get(fd.key) != Some(&v) && changed {
                    o.props.insert(fd.key.into(), v);
                }
                ui.end_row();
            }
        });
        if c.kind == 2 && o.collision == Collision::None {
            ui.label(
                egui::RichText::new("Tip: give it a collider (Collider tool) so the player can stand on it or be blocked")
                    .small()
                    .color(crate::theme::EMBER_HI),
            );
        }
        (changed, done)
    }
    pub(super) fn poll_entity_files(&mut self, scene: &mut BuildScene) {
        if let Some(p) = crate::ui::files::take("ent_sound") {
            if let Some((id, key)) = self.lv.ent_file.take() {
                if let Some(o) = scene.obj_mut(id) {
                    o.props.insert(key.into(), p.display().to_string());
                }
                self.commit(scene, "entity sound");
            }
        }
    }
    pub(super) fn draw_links(&mut self, scene: &BuildScene) {
        let w = scene.world_matrices();
        let by_name: HashMap<&str, usize> = scene.objects.iter().enumerate().map(|(i, o)| (o.name.as_str(), i)).collect();
        let center = |i: usize| {
            let o = &scene.objects[i];
            if o.is_mesh() && !o.mesh.verts.is_empty() {
                let (a, b) = BuildScene::local_bounds(o);
                w[i].transform_point3((a + b) * 0.5)
            } else {
                w[i].transform_point3(Vec3::ZERO)
            }
        };
        for (i, o) in scene.objects.iter().enumerate() {
            if !(self.lv.links_shown || self.sel.objs.contains(&o.id)) {
                continue;
            }
            for t in targets(o) {
                if let Some(&j) = by_name.get(t.as_str()) {
                    let (a, b) = (center(i), center(j));
                    helpers::line(&mut self.transient.lines_top, a, b, [0.4, 0.9, 1.0, 0.9]);
                    let d = (b - a).normalize_or_zero();
                    let s = d.any_orthonormal_vector() * 0.15;
                    helpers::line(&mut self.transient.lines_top, b, b - d * 0.35 + s, [0.4, 0.9, 1.0, 0.9]);
                    helpers::line(&mut self.transient.lines_top, b, b - d * 0.35 - s, [0.4, 0.9, 1.0, 0.9]);
                }
            }
        }
    }
}

pub fn records(scene: &BuildScene, node_path: &dyn Fn(ObjId) -> Option<String>, sounds: &mut Vec<(String, Vec<u8>)>) -> Vec<Value> {
    let w = scene.world_matrices();
    let vis = scene.effective_visible();
    let names = glb::export_names(scene);
    let mut out = vec![];
    let mut used_snd: HashSet<String> = HashSet::new();
    let xf = |m: Mat4| {
        let c = m.to_cols_array();
        json!([c[0], c[1], c[2], c[4], c[5], c[6], c[8], c[9], c[10], c[12], c[13], c[14]])
    };
    for (i, o) in scene.objects.iter().enumerate() {
        let Some(c) = class_of(o) else { continue };
        if !vis[i] {
            continue;
        }
        let mut p = serde_json::Map::new();
        for fd in c.fields {
            if fd.kind == FK::Target {
                continue;
            }
            let v = o.props.get(fd.key).cloned().unwrap_or_else(|| fd.default.to_string());
            let val = match fd.kind {
                FK::Num => json!(v.parse::<f32>().unwrap_or(0.0)),
                FK::Bool => json!(v == "true"),
                FK::Vec3 => {
                    let mut a: Vec<f32> = v.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                    a.resize(3, 0.0);
                    json!(a)
                }
                FK::File => {
                    let src = std::path::Path::new(&v);
                    match (src.file_name(), std::fs::read(src)) {
                        (Some(n), Ok(b)) => {
                            let rel = format!(
                                "sounds/{}",
                                glb::slug(&n.to_string_lossy().rsplit_once('.').map(|x| x.0.to_string()).unwrap_or_default())
                                    + &src.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default()
                            );
                            if used_snd.insert(rel.clone()) {
                                sounds.push((rel.clone(), b));
                            }
                            json!(rel)
                        }
                        _ => json!(""),
                    }
                }
                _ => json!(v),
            };
            p.insert(fd.key.into(), val);
        }
        let mut r = json!({"cls": c.id, "name": o.name, "export": names.get(&o.id).map(|n| glb::godot_name(n).to_string()).unwrap_or_default(), "targets": targets(o), "p": p});
        if o.is_mesh() && !o.mesh.verts.is_empty() {
            let (mn, mx) = BuildScene::local_bounds(o);
            let (s, q, _) = w[i].to_scale_rotation_translation();
            let size = ((mx - mn) * s).abs().max(Vec3::splat(0.05));
            let at = w[i].transform_point3((mn + mx) * 0.5);
            r["xf"] = xf(Mat4::from_rotation_translation(q, at));
            r["size"] = json!(size.to_array());
            if c.kind == 2 {
                r["node"] = json!(node_path(o.id).unwrap_or_default());
            }
        } else {
            let (_, q, t) = w[i].to_scale_rotation_translation();
            r["xf"] = xf(Mat4::from_rotation_translation(q, t));
        }
        out.push(r);
    }
    out
}
/// The Kiln entities package (godot/addons/kiln_entities), as files under `addons/kiln_entities/`.
/// Exported levels use its node types; it is installed with them (docs/status/tasks.md, task 7).
pub const PACKAGE: &[(&str, &str)] = &[
    ("kiln_entities.gd", include_str!("../../../godot/addons/kiln_entities/kiln_entities.gd")),
    ("kiln_zone.gd", include_str!("../../../godot/addons/kiln_entities/kiln_zone.gd")),
    ("kiln_trigger.gd", include_str!("../../../godot/addons/kiln_entities/kiln_trigger.gd")),
    ("kiln_kill_zone.gd", include_str!("../../../godot/addons/kiln_entities/kiln_kill_zone.gd")),
    ("kiln_teleport.gd", include_str!("../../../godot/addons/kiln_entities/kiln_teleport.gd")),
    ("kiln_ladder.gd", include_str!("../../../godot/addons/kiln_entities/kiln_ladder.gd")),
    ("kiln_checkpoint.gd", include_str!("../../../godot/addons/kiln_entities/kiln_checkpoint.gd")),
    ("kiln_pickup.gd", include_str!("../../../godot/addons/kiln_entities/kiln_pickup.gd")),
    ("kiln_mover.gd", include_str!("../../../godot/addons/kiln_entities/kiln_mover.gd")),
    ("kiln_door.gd", include_str!("../../../godot/addons/kiln_entities/kiln_door.gd")),
    ("kiln_platform.gd", include_str!("../../../godot/addons/kiln_entities/kiln_platform.gd")),
    ("kiln_button.gd", include_str!("../../../godot/addons/kiln_entities/kiln_button.gd")),
    ("kiln_sound.gd", include_str!("../../../godot/addons/kiln_entities/kiln_sound.gd")),
    ("kiln_relay.gd", include_str!("../../../godot/addons/kiln_entities/kiln_relay.gd")),
    ("kiln_enemy_spawn.gd", include_str!("../../../godot/addons/kiln_entities/kiln_enemy_spawn.gd")),
    ("kiln_teleport_target.gd", include_str!("../../../godot/addons/kiln_entities/kiln_teleport_target.gd")),
    ("README.md", include_str!("../../../godot/addons/kiln_entities/README.md")),
];
const PACKAGE_RES: &str = "res://addons/kiln_entities";

/// The package files, each at `prefix` + `addons/kiln_entities/<file>` (prefix "" is the game root).
pub fn package_files(prefix: &str) -> Vec<(String, Vec<u8>)> {
    PACKAGE.iter().map(|(n, t)| (format!("{prefix}addons/kiln_entities/{n}"), t.as_bytes().to_vec())).collect()
}

pub fn has_entities(scene: &BuildScene) -> bool {
    scene.objects.iter().any(|o| class_of(o).is_some())
}

/// Godot node type and script file for an entity class.
fn node_of(cls: &str) -> (&'static str, &'static str) {
    match cls {
        "Trigger" => ("Area3D", "kiln_trigger.gd"),
        "KillZone" => ("Area3D", "kiln_kill_zone.gd"),
        "Teleport" => ("Area3D", "kiln_teleport.gd"),
        "Ladder" => ("Area3D", "kiln_ladder.gd"),
        "Checkpoint" => ("Area3D", "kiln_checkpoint.gd"),
        "Pickup" => ("Area3D", "kiln_pickup.gd"),
        "Door" => ("Node3D", "kiln_door.gd"),
        "Platform" => ("Node3D", "kiln_platform.gd"),
        "Button" => ("Node3D", "kiln_button.gd"),
        "Sound" => ("AudioStreamPlayer3D", "kiln_sound.gd"),
        "Relay" => ("Node3D", "kiln_relay.gd"),
        "EnemySpawn" => ("Marker3D", "kiln_enemy_spawn.gd"),
        _ => ("Marker3D", "kiln_teleport_target.gd"),
    }
}

/// Which property each Kiln field becomes on the node (None: not written).
fn prop_of(cls: &str, key: &str) -> Option<&'static str> {
    Some(match (cls, key) {
        ("Teleport", "target") => "target",
        (_, "target") => "targets",
        ("Button", "range") => "reach",
        ("Sound", "range") => "max_distance",
        ("Sound", "volume") => "volume_db",
        ("Sound", "loop") => "loops",
        ("Sound", "autoplay") => "plays_at_start",
        ("Sound", "sound") => "stream",
        ("Platform", "start") => "starts_moving",
        (_, "event") => "event",
        (_, "once") => "once",
        (_, "delay") => "delay",
        (_, "speed") => "speed",
        (_, "move") => "move",
        (_, "wait") => "wait",
        (_, "auto") => "auto",
        (_, "item") => "item",
        (_, "amount") => "amount",
        (_, "respawn") => "respawn",
        (_, "radius") => "radius",
        (_, "enemy") => "enemy",
        (_, "count") => "count",
        _ => return None,
    })
}

fn godot_value(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 { format!("{f:.1}") } else { f.to_string() }
        }
        Value::Array(a) if a.len() == 3 => {
            format!("Vector3({}, {}, {})", a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0))
        }
        Value::String(t) => format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")),
        _ => "null".into(),
    }
}

/// The level's entities as Kiln entities nodes under one `KilnEntities` hub: (ext_resource lines,
/// node text, extra files such as sounds). Their scripts come from the package at
/// res://addons/kiln_entities, which the caller installs (`package_files`).
pub fn godot(scene: &BuildScene, res: &str, ext_id: &str) -> (Vec<String>, String, Vec<(String, Vec<u8>)>) {
    if !has_entities(scene) {
        return (vec![], String::new(), vec![]);
    }
    let paths = glb::godot_paths(scene);
    let mut files = vec![];
    let recs = records(scene, &|id| paths.get(&id).map(|p| format!("../../Level/{p}")), &mut files);
    let mut ext: Vec<String> = vec![];
    let script = |file: &str, ext: &mut Vec<String>| -> String {
        let id = format!("{ext_id}_{}", file.trim_end_matches(".gd"));
        let line = format!("[ext_resource type=\"Script\" path=\"{PACKAGE_RES}/{file}\" id=\"{id}\"]");
        if !ext.contains(&line) {
            ext.push(line);
        }
        id
    };
    let hub = script("kiln_entities.gd", &mut ext);
    let mut nodes = format!("\n[node name=\"KilnEntities\" type=\"Node3D\" parent=\".\"]\nscript = ExtResource(\"{hub}\")\n");
    // Godot needs unique names among siblings; targets refer to these names.
    let mut taken: HashSet<String> = HashSet::new();
    let mut names: HashMap<String, String> = HashMap::new();
    for r in &recs {
        let want = glb::godot_name(r["name"].as_str().unwrap_or("Entity")).to_string();
        let mut n = if want.is_empty() { "Entity".to_string() } else { want };
        let base = n.clone();
        let mut k = 2;
        while !taken.insert(n.clone()) {
            n = format!("{base}{k}");
            k += 1;
        }
        names.insert(r["name"].as_str().unwrap_or_default().to_string(), n);
    }
    for (k, r) in recs.iter().enumerate() {
        let cls = r["cls"].as_str().unwrap_or_default();
        let (ty, file) = node_of(cls);
        let sid = script(file, &mut ext);
        let name = &names[r["name"].as_str().unwrap_or_default()];
        nodes += &format!("\n[node name=\"{name}\" type=\"{ty}\" parent=\"KilnEntities\"]\n");
        if let Some(m) = r["xf"].as_array().filter(|m| m.len() == 12) {
            let v: Vec<String> = m.iter().map(|x| x.as_f64().unwrap_or(0.0).to_string()).collect();
            nodes += &format!("transform = Transform3D({})\n", v.join(", "));
        }
        nodes += &format!("script = ExtResource(\"{sid}\")\n");
        if let Some(size) = r.get("size").filter(|s| s.is_array()) {
            nodes += &format!("size = {}\n", godot_value(size));
        }
        if let Some(model) = r["node"].as_str().filter(|m| !m.is_empty()) {
            nodes += &format!("model = NodePath(\"{model}\")\n");
        }
        let targets: Vec<String> = r["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_str())
            .filter_map(|t| names.get(t))
            .map(|t| format!("../{t}"))
            .collect();
        if !targets.is_empty() {
            if cls == "Teleport" {
                nodes += &format!("target = NodePath(\"{}\")\n", targets[0]);
            } else {
                let list: Vec<String> = targets.iter().map(|t| format!("NodePath(\"{t}\")")).collect();
                nodes += &format!("targets = Array[NodePath]([{}])\n", list.join(", "));
            }
        }
        for (key, v) in r["p"].as_object().into_iter().flatten() {
            let Some(prop) = prop_of(cls, key) else { continue };
            if prop == "stream" {
                if let Some(path) = v.as_str().filter(|p| !p.is_empty()) {
                    let id = format!("{ext_id}_snd{k}");
                    ext.push(format!("[ext_resource type=\"AudioStream\" path=\"{res}/{path}\" id=\"{id}\"]"));
                    nodes += &format!("stream = ExtResource(\"{id}\")\n");
                }
            } else if prop == "count" {
                nodes += &format!("count = {}\n", v.as_f64().unwrap_or(1.0).round() as i64);
            } else {
                nodes += &format!("{prop} = {}\n", godot_value(v));
            }
        }
    }
    (ext, nodes, files)
}

/// The single-script version written next to levels exported before the package existed;
/// kept so the old export test still compares against it. Not written by new exports.
impl BuildTab {
    pub(super) fn level_drop(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, key: &str, pl: &ops::Place) -> bool {
        if let Some(c) = key.strip_prefix("ent:").filter(|c| class(c).is_some()) {
            if add(scene, &mut self.sel, cx.shared, c, pl).is_some() {
                self.commit(scene, "add entity");
            }
            return true;
        }
        if let Some(k) = key.strip_prefix("shape:") {
            if let Some(id) = super::shapes::add_shape(scene, &mut self.sel, k, pl, self.active_mat) {
                let _ = id;
                self.commit(scene, "add shape");
            }
            return true;
        }
        if key == "decal" {
            if self.add_decal(scene, cx, pl) {
                self.commit(scene, "add decal");
            }
            return true;
        }
        false
    }
    pub(super) fn level_shelf(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.separator();
        for (k, l) in super::shapes::LIBRARY {
            self.tile(ui, scene, cx, &format!("shape:{k}"), l, None, Some("shape"));
        }
        ui.separator();
        self.tile(ui, scene, cx, "decal", "Decal", None, Some("decal"));
        ui.separator();
        for c in CLASSES {
            self.tile(ui, scene, cx, &format!("ent:{}", c.id), c.label, None, Some(c.id));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/entities/tests.rs"]
mod tests;
