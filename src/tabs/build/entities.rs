//! Gameplay entities (TrenchBroom's entity definitions / Hammer's FGD, kept small): point entities (enemy spawn, pickup, checkpoint,
//! sound, teleport target, relay) and brush entities (trigger, kill zone, teleport, ladder volumes; doors, moving platforms and
//! buttons that are real brushes). Each is an object with `props["class"]` plus its fields as props; `target` names other entities
//! (comma separated) so a button opens a door, a trigger starts a sound, and so on. Links are drawn in the view.
//! Godot: one `KilnEntities` node with `kiln_entities.gd` builds Area3Ds, tweens and sounds from the data when the level starts and
//! emits `kiln_event(name, source)` for your own scripts. Unity: the same data in the .kiln.json, run by `KilnEntity`.
use super::*;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)] pub enum FK { Text, Num, Bool, Vec3, Target, File }
pub struct Field { pub key: &'static str, pub label: &'static str, pub kind: FK, pub default: &'static str, pub tip: &'static str }
/// 0 point (a marker), 1 invisible volume (the brush only gives its box), 2 visible brush that moves or is pressed
pub struct Class { pub id: &'static str, pub label: &'static str, pub kind: u8, pub tip: &'static str, pub fields: &'static [Field] }
const fn f(key: &'static str, label: &'static str, kind: FK, default: &'static str, tip: &'static str) -> Field { Field { key, label, kind, default, tip } }
const TARGET: Field = f("target", "Target", FK::Target, "", "What this sets off: names of other entities, comma separated");
pub const CLASSES: &[Class] = &[
    Class { id: "Trigger", label: "Trigger", kind: 1, tip: "When the player walks in: sets off its targets and sends an event your scripts can listen to", fields: &[TARGET, f("event", "Event", FK::Text, "", "Name sent as kiln_event(name) in Godot / KilnEntity.Event in Unity"), f("once", "Only once", FK::Bool, "true", ""), f("delay", "Delay (s)", FK::Num, "0", "")] },
    Class { id: "KillZone", label: "Kill zone", kind: 1, tip: "The player who enters goes back to the last checkpoint (or the start)", fields: &[] },
    Class { id: "Teleport", label: "Teleport", kind: 1, tip: "Moves the player to its target (a Teleport target)", fields: &[f("target", "Destination", FK::Target, "", "A Teleport target")] },
    Class { id: "Ladder", label: "Ladder", kind: 1, tip: "Inside it the player climbs with forward / back instead of falling", fields: &[f("speed", "Climb speed", FK::Num, "3", "m/s")] },
    Class { id: "Door", label: "Door", kind: 2, tip: "This brush slides open by the offset: when the player comes near (Auto) or when something targets it", fields: &[f("move", "Opens by", FK::Vec3, "0 2.5 0", "Offset in metres (x y z)"), f("speed", "Speed", FK::Num, "2", "m/s"), f("wait", "Close after (s)", FK::Num, "3", "-1 stays open"), f("auto", "Opens by itself", FK::Bool, "true", "Opens when the player is near")] },
    Class { id: "Platform", label: "Moving platform", kind: 2, tip: "Moves back and forth by the offset; targeting it pauses / resumes it", fields: &[f("move", "Travel", FK::Vec3, "0 0 4", "Offset in metres (x y z)"), f("speed", "Speed", FK::Num, "2", "m/s"), f("wait", "Wait at ends (s)", FK::Num, "1", ""), f("start", "Starts moving", FK::Bool, "true", "")] },
    Class { id: "Button", label: "Button", kind: 2, tip: "The player presses E near it to set off its targets", fields: &[TARGET, f("event", "Event", FK::Text, "", ""), f("once", "Only once", FK::Bool, "false", ""), f("range", "Reach (m)", FK::Num, "2.5", "")] },
    Class { id: "EnemySpawn", label: "Enemy spawn", kind: 0, tip: "Where an enemy appears: your script gets kiln_event(\"spawn\") with this marker and its enemy name in metadata", fields: &[f("enemy", "Enemy", FK::Text, "enemy", "Name your game uses"), f("count", "Count", FK::Num, "1", "")] },
    Class { id: "Pickup", label: "Pickup", kind: 0, tip: "An item the player collects by touching it (coin, key, health)", fields: &[f("item", "Item", FK::Text, "coin", ""), f("amount", "Amount", FK::Num, "1", ""), f("respawn", "Comes back after (s)", FK::Num, "0", "0 = never")] },
    Class { id: "Checkpoint", label: "Checkpoint", kind: 0, tip: "Touching it saves where the player comes back after a kill zone", fields: &[f("radius", "Radius", FK::Num, "2", "m")] },
    Class { id: "Sound", label: "Sound", kind: 0, tip: "A sound in the world: plays by itself or when targeted", fields: &[f("sound", "Sound file", FK::File, "", ".wav / .ogg / .mp3"), f("volume", "Volume (dB)", FK::Num, "0", ""), f("loop", "Loops", FK::Bool, "true", ""), f("autoplay", "Plays at start", FK::Bool, "true", ""), f("range", "Heard up to (m)", FK::Num, "20", "")] },
    Class { id: "TeleportTarget", label: "Teleport target", kind: 0, tip: "Where a Teleport sends the player (facing its arrow)", fields: &[] },
    Class { id: "Relay", label: "Relay", kind: 0, tip: "Sets off its targets after a delay when it is set off (chains, timers)", fields: &[TARGET, f("delay", "Delay (s)", FK::Num, "1", "")] },
];
pub fn class(id: &str) -> Option<&'static Class> { CLASSES.iter().find(|c| c.id == id) }
pub fn class_of(o: &Object) -> Option<&'static Class> { o.props.get("class").and_then(|c| class(c)) }
/// Invisible volume entity (its mesh is never exported or collided with).
pub fn is_volume(o: &Object) -> bool { class_of(o).is_some_and(|c| c.kind == 1) }
fn targets(o: &Object) -> Vec<String> { o.props.get("target").map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default() }

/// The see-through orange material trigger volumes are drawn with (made on first use).
pub fn volume_material(scene: &mut BuildScene, shared: &mut Shared) -> MatId {
    if let Some(m) = scene.materials.iter().find(|m| m.name == "kiln_trigger") { return m.id; }
    let mut px = vec![0u8; 16 * 16 * 4]; for y in 0..16 { for x in 0..16 { let i = (y * 16 + x) * 4; let stripe = (x + y) % 8 < 4; px[i..i + 4].copy_from_slice(&if stripe { [255, 140, 40, 120] } else { [255, 170, 60, 70] }); } }
    let t = shared.add_texture("kiln_trigger", 16, 16, px); let id = scene.new_material("kiln_trigger", Some(t)); if let Some(m) = scene.mat_mut(id) { m.alpha = AlphaMode::Blend; m.unlit = true; m.double_sided = true; } id
}
/// Set a class on an object: defaults for its fields; volumes get the trigger look and lose any collider.
pub fn set_class(scene: &mut BuildScene, shared: &mut Shared, id: ObjId, cls: Option<&str>) {
    let vm = cls.and_then(class).filter(|c| c.kind == 1).map(|_| volume_material(scene, shared));
    let Some(o) = scene.obj_mut(id) else { return };
    let keep: Vec<String> = CLASSES.iter().flat_map(|c| c.fields.iter().map(|f| f.key.to_string())).collect(); for k in keep { o.props.remove(&k); }
    match cls.and_then(class) { None => { o.props.remove("class"); }
        Some(c) => { o.props.insert("class".into(), c.id.into()); for fd in c.fields { if !fd.default.is_empty() { o.props.insert(fd.key.into(), fd.default.into()); } }
            if let Some(m) = vm { o.collision = Collision::None; if o.is_mesh() { for f in o.mesh_mut().faces.iter_mut() { f.m = Some(m); } } } } }
    scene.touch();
}
/// A new point entity at `at`, or a 2 m trigger-style brush for volume classes.
pub fn add(scene: &mut BuildScene, sel: &mut Sel, shared: &mut Shared, cls: &str, at: &ops::Place) -> Option<ObjId> {
    let c = class(cls)?; let g = scene.grid; let p = [ops::snap(at.x, g, at.snap), at.y, ops::snap(at.z, g, at.snap)];
    let id = if c.kind == 0 { let id = scene.add_object(c.id, ObjKind::Empty); if let Some(o) = scene.obj_mut(id) { o.pos = [p[0], p[1] + 0.5, p[2]]; } id }
        else { let s = if c.kind == 1 { [2.0, 2.0, 2.0] } else { [2.0, 2.5, 0.25] }; let id = scene.add_mesh_object(c.id, emesh::make_box(s[0], s[1], s[2])); if let Some(o) = scene.obj_mut(id) { o.pos = [p[0], p[1] + s[1] * 0.5, p[2]]; if c.kind == 2 { o.collision = Collision::Trimesh; } } id };
    set_class(scene, shared, id, Some(cls)); sel.mode = Mode::Object; sel.set_objs(vec![id], scene); Some(id)
}

impl BuildTab {
    /// Entity section of the inspector (Level): class, its fields, and target pickers.
    pub(super) fn entity_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, o: &mut Object) -> (bool, bool) {
        let (mut changed, mut done) = (false, false); let id = o.id;
        if matches!(o.kind, ObjKind::Light | ObjKind::Camera | ObjKind::Bone | ObjKind::Spawn) { return (false, false); }
        crate::theme::section(ui, "Entity");
        let cur = class_of(o).map(|c| c.id); let mut pick = cur;
        egui::ComboBox::from_id_salt(("ent_class", id)).selected_text(cur.and_then(class).map(|c| c.label).unwrap_or("None")).width(170.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut pick, None, "None");
            for c in CLASSES.iter().filter(|c| (c.kind == 0) != o.is_mesh()) { ui.selectable_value(&mut pick, Some(c.id), c.label).on_hover_text(c.tip); } })
            .response.on_hover_text(if o.is_mesh() { "Turn this brush into a trigger, kill zone, teleport, ladder, door, platform or button" } else { "What this marker is in the game" });
        if pick != cur { let name = o.name.clone(); set_class(scene, cx.shared, id, pick); if let Some(n) = scene.obj(id) { *o = Object { name, ..n.clone_light() }; } return (true, true); }
        let Some(c) = cur.and_then(class) else { return (false, false) };
        ui.label(egui::RichText::new(c.tip).small().color(crate::theme::BONE3));
        let names: Vec<String> = scene.objects.iter().filter(|x| x.id != id && x.props.contains_key("class")).map(|x| x.name.clone()).collect();
        egui::Grid::new(("ent_fields", id)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            for fd in c.fields { ui.label(fd.label).on_hover_text(fd.tip); let mut v = o.props.get(fd.key).cloned().unwrap_or_else(|| fd.default.to_string());
                match fd.kind {
                    FK::Bool => { let mut b = v == "true"; if ui.checkbox(&mut b, "").changed() { v = b.to_string(); changed = true; done = true; } }
                    FK::Num => { let mut x: f32 = v.parse().unwrap_or(0.0); let r = ui.add(crate::theme::drag_value(&mut x).speed(0.05)); if r.changed() { v = format!("{}", (x * 1000.0).round() / 1000.0); changed = true; } if r.drag_stopped() || r.lost_focus() { done = true; } }
                    FK::Vec3 => { let mut a: Vec<f32> = v.split_whitespace().filter_map(|s| s.parse().ok()).collect(); a.resize(3, 0.0); let mut ch = false; let mut dn = false;
                        ui.horizontal(|ui| { for k in 0..3 { let r = ui.add(crate::theme::drag_value(&mut a[k]).speed(0.05)); ch |= r.changed(); dn |= r.drag_stopped() || r.lost_focus(); } });
                        if ch { v = format!("{} {} {}", a[0], a[1], a[2]); changed = true; } done |= dn; }
                    FK::Target => { ui.horizontal(|ui| { if let Some(n) = super::panels::buffered_text_pub(ui, egui::Id::unique(("ent_t", id, fd.key)), &v) { v = n; changed = true; done = true; }
                        crate::theme::icon_menu(ui, "plus", "", |ui| { if names.is_empty() { ui.weak("No other entities yet"); } for n in &names { if ui.button(n).clicked() { let mut l: Vec<String> = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(); if !l.contains(n) { l.push(n.clone()); } v = l.join(", "); changed = true; done = true; ui.close(); } } }).response.on_hover_text("Add an entity by name"); }); }
                    FK::File => { ui.horizontal(|ui| { let short = std::path::Path::new(&v).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "none".into()); ui.label(short).on_hover_text(&v);
                        if ui.small_button("Pick…").clicked() { crate::tabs::fd::pick("ent_sound", || rfd::FileDialog::new().add_filter("Sound", &["wav", "ogg", "mp3"])); self.lv.ent_file = Some((id, fd.key)); } }); }
                    FK::Text => { if let Some(n) = super::panels::buffered_text_pub(ui, egui::Id::unique(("ent_x", id, fd.key)), &v) { v = n; changed = true; done = true; } }
                }
                if o.props.get(fd.key) != Some(&v) && changed { o.props.insert(fd.key.into(), v); }
                ui.end_row(); } });
        if c.kind == 2 && o.collision == Collision::None { ui.label(egui::RichText::new("Tip: give it a collider (Collider tool) so the player can stand on it or be blocked").small().color(crate::theme::EMBER_HI)); }
        (changed, done)
    }
    /// A picked sound file lands in the field that asked for it.
    pub(super) fn poll_entity_files(&mut self, scene: &mut BuildScene) {
        if let Some(p) = crate::tabs::fd::take("ent_sound") { if let Some((id, key)) = self.lv.ent_file.take() { if let Some(o) = scene.obj_mut(id) { o.props.insert(key.into(), p.display().to_string()); } self.commit(scene, "entity sound"); } }
    }
    /// Lines from each entity to what it targets (selected ones always; all of them with Show links on).
    pub(super) fn draw_links(&mut self, scene: &BuildScene) {
        let w = scene.world_matrices(); let by_name: HashMap<&str, usize> = scene.objects.iter().enumerate().map(|(i, o)| (o.name.as_str(), i)).collect();
        let center = |i: usize| { let o = &scene.objects[i]; if o.is_mesh() && !o.mesh.verts.is_empty() { let (a, b) = BuildScene::local_bounds(o); w[i].transform_point3((a + b) * 0.5) } else { w[i].transform_point3(Vec3::ZERO) } };
        for (i, o) in scene.objects.iter().enumerate() { if !(self.lv.links_shown || self.sel.objs.contains(&o.id)) { continue; }
            for t in targets(o) { if let Some(&j) = by_name.get(t.as_str()) { let (a, b) = (center(i), center(j)); helpers::line(&mut self.transient.lines_top, a, b, [0.4, 0.9, 1.0, 0.9]); let d = (b - a).normalize_or_zero(); let s = d.any_orthonormal_vector() * 0.15; helpers::line(&mut self.transient.lines_top, b, b - d * 0.35 + s, [0.4, 0.9, 1.0, 0.9]); helpers::line(&mut self.transient.lines_top, b, b - d * 0.35 - s, [0.4, 0.9, 1.0, 0.9]); } } }
    }
}

/// Entity data for the engines: one record per entity, world transform as basis columns + origin (12 numbers).
pub fn records(scene: &BuildScene, node_path: &dyn Fn(ObjId) -> Option<String>, sounds: &mut Vec<(String, Vec<u8>)>) -> Vec<Value> {
    let w = scene.world_matrices(); let vis = scene.effective_visible(); let names = glb::export_names(scene); let mut out = vec![]; let mut used_snd: HashSet<String> = HashSet::new();
    let xf = |m: Mat4| { let c = m.to_cols_array(); json!([c[0], c[1], c[2], c[4], c[5], c[6], c[8], c[9], c[10], c[12], c[13], c[14]]) };
    for (i, o) in scene.objects.iter().enumerate() { let Some(c) = class_of(o) else { continue }; if !vis[i] { continue; }
        let mut p = serde_json::Map::new(); for fd in c.fields { if fd.kind == FK::Target { continue; } let v = o.props.get(fd.key).cloned().unwrap_or_else(|| fd.default.to_string());
            let val = match fd.kind { FK::Num => json!(v.parse::<f32>().unwrap_or(0.0)), FK::Bool => json!(v == "true"), FK::Vec3 => { let mut a: Vec<f32> = v.split_whitespace().filter_map(|s| s.parse().ok()).collect(); a.resize(3, 0.0); json!(a) }
                FK::File => { let src = std::path::Path::new(&v); match (src.file_name(), std::fs::read(src)) { (Some(n), Ok(b)) => { let rel = format!("sounds/{}", glb::slug(&n.to_string_lossy().rsplit_once('.').map(|x| x.0.to_string()).unwrap_or_default()) + &src.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default()); if used_snd.insert(rel.clone()) { sounds.push((rel.clone(), b)); } json!(rel) } _ => json!("") } }
                _ => json!(v) }; p.insert(fd.key.into(), val); }
        let mut r = json!({"cls": c.id, "name": o.name, "export": names.get(&o.id).map(|n| glb::godot_name(n).to_string()).unwrap_or_default(), "targets": targets(o), "p": p});
        if o.is_mesh() && !o.mesh.verts.is_empty() { let (mn, mx) = BuildScene::local_bounds(o); let (s, q, _) = w[i].to_scale_rotation_translation(); let size = ((mx - mn) * s).abs().max(Vec3::splat(0.05)); let at = w[i].transform_point3((mn + mx) * 0.5);
            r["xf"] = xf(Mat4::from_rotation_translation(q, at)); r["size"] = json!(size.to_array()); if c.kind == 2 { r["node"] = json!(node_path(o.id).unwrap_or_default()); } }
        else { let (_, q, t) = w[i].to_scale_rotation_translation(); r["xf"] = xf(Mat4::from_rotation_translation(q, t)); }
        out.push(r); }
    out
}
/// The Godot side: (ext resource lines, node text, files). Empty when the level has no entities.
pub fn godot(scene: &BuildScene, res: &str, ext_id: &str) -> (Option<String>, String, Vec<(String, Vec<u8>)>) {
    if !scene.objects.iter().any(|o| class_of(o).is_some()) { return (None, String::new(), vec![]); }
    let paths = glb::godot_paths(scene); let mut files = vec![];
    let recs = records(scene, &|id| paths.get(&id).map(|p| format!("../Level/{p}")), &mut files);
    let recs: Vec<Value> = recs.into_iter().map(|mut r| { if let Some(s) = r["p"]["sound"].as_str().filter(|s| !s.is_empty()).map(|s| format!("{res}/{s}")) { r["p"]["sound"] = json!(s); } r }).collect();
    let data = serde_json::to_string(&recs).unwrap_or_else(|_| "[]".into()).replace('\\', "\\\\").replace('"', "\\\"");
    files.push(("kiln_entities.gd".into(), ENTITIES_GD.as_bytes().to_vec()));
    (Some(format!("[ext_resource type=\"Script\" path=\"{res}/kiln_entities.gd\" id=\"{ext_id}\"]")), format!("\n[node name=\"KilnEntities\" type=\"Node3D\" parent=\".\"]\nscript = ExtResource(\"{ext_id}\")\ndata = \"{data}\"\n"), files)
}

/// Runtime for Godot 4: builds every entity from `data` when the level starts.
pub const ENTITIES_GD: &str = r#"extends Node3D
## Kiln level entities: triggers, kill zones, teleports, ladders, doors, moving platforms, buttons, pickups, checkpoints,
## sounds, enemy spawns and relays, built from `data` (written by Kiln on export) when the level starts.
## Listen to kiln_event for your own logic: kiln_event.connect(func(name, source): print(name)).
## The player is any node in the "player" group, or any CharacterBody3D.

signal kiln_event(name: String, source: Node)
signal picked_up(item: String, amount: float)

@export_multiline var data := "[]"
var _by_name := {}
var _checkpoint: Variant = null
var _start: Variant = null
var _buttons: Array = []


func _ready() -> void:
	var list: Variant = JSON.parse_string(data)
	if typeof(list) != TYPE_ARRAY:
		push_warning("Kiln: entity data could not be read")
		return
	for e in list:
		_by_name[e["name"]] = e
	for e in list:
		_build(e)
	await get_tree().process_frame
	var p := _player()
	if p != null:
		_start = p.global_position


func _player() -> Node3D:
	var g := get_tree().get_nodes_in_group("player")
	if g.size() > 0 and g[0] is Node3D:
		return g[0]
	return _find_body(get_tree().current_scene)


func _find_body(n: Node) -> Node3D:
	if n == null:
		return null
	if n is CharacterBody3D:
		return n
	for c in n.get_children():
		var r := _find_body(c)
		if r != null:
			return r
	return null


func _xf(e: Dictionary) -> Transform3D:
	var m: Array = e["xf"]
	return Transform3D(Vector3(m[0], m[1], m[2]), Vector3(m[3], m[4], m[5]), Vector3(m[6], m[7], m[8]), Vector3(m[9], m[10], m[11]))


func _p(e: Dictionary, k: String, d: Variant = null) -> Variant:
	var p: Dictionary = e.get("p", {})
	return p.get(k, d)


func _v3(a: Variant) -> Vector3:
	if a is Array and a.size() >= 3:
		return Vector3(a[0], a[1], a[2])
	return Vector3.ZERO


func _is_player(b: Node) -> bool:
	return b.is_in_group("player") or b is CharacterBody3D


func _area(e: Dictionary, grow: Vector3 = Vector3.ZERO) -> Area3D:
	var a := Area3D.new()
	a.name = String(e["name"]).validate_node_name()
	var s := CollisionShape3D.new()
	if e.has("size"):
		var b := BoxShape3D.new()
		b.size = _v3(e["size"]) + grow
		s.shape = b
	else:
		var sp := SphereShape3D.new()
		sp.radius = float(_p(e, "radius", 1.0))
		s.shape = sp
	a.add_child(s)
	add_child(a)
	a.global_transform = _xf(e)
	return a


func _build(e: Dictionary) -> void:
	var cls: String = e["cls"]
	match cls:
		"Trigger", "KillZone", "Teleport", "Ladder", "Checkpoint", "Pickup":
			if cls == "Pickup":
				e["radius"] = 0.6
			var a := _area(e)
			e["node"] = a
			a.body_entered.connect(func(b: Node3D) -> void: _enter(e, b))
			a.body_exited.connect(func(b: Node3D) -> void: _exit(e, b))
			if cls == "Pickup":
				var mi := MeshInstance3D.new()
				var sm := SphereMesh.new()
				sm.radius = 0.25
				sm.height = 0.5
				mi.mesh = sm
				a.add_child(mi)
		"Door", "Platform", "Button":
			var n := get_node_or_null(NodePath(String(e.get("node", "")))) as Node3D
			if n == null:
				push_warning("Kiln: no node for " + String(e["name"]))
				return
			e["node"] = n
			e["home"] = n.position
			var off := _v3(_p(e, "move", [0, 0, 0]))
			var pb := n.get_parent() as Node3D
			e["away"] = n.position + (pb.global_transform.basis.inverse() * off if pb != null else off)
			e["open"] = false
			if cls == "Door" and _p(e, "auto", true):
				var near := _area(e, Vector3(3, 0.5, 3))
				near.body_entered.connect(func(b: Node3D) -> void:
					if _is_player(b):
						_door(e, true))
			elif cls == "Platform":
				e["paused"] = not _p(e, "start", true)
				_platform(e)
			elif cls == "Button":
				_buttons.append(e)
		"Sound":
			var s := AudioStreamPlayer3D.new()
			s.name = String(e["name"]).validate_node_name()
			var path: String = _p(e, "sound", "")
			if path != "" and ResourceLoader.exists(path):
				var st: AudioStream = load(path)
				if _p(e, "loop", true):
					if st is AudioStreamWAV:
						st.loop_mode = AudioStreamWAV.LOOP_FORWARD
						st.loop_end = int(st.get_length() * st.mix_rate)
					elif "loop" in st:
						st.set("loop", true)
				s.stream = st
			s.volume_db = float(_p(e, "volume", 0.0))
			s.max_distance = float(_p(e, "range", 20.0))
			add_child(s)
			s.global_transform = _xf(e)
			e["node"] = s
			if _p(e, "autoplay", true) and s.stream != null:
				s.play()
		_:
			var m := Marker3D.new()
			m.name = String(e["name"]).validate_node_name()
			var p: Dictionary = e.get("p", {})
			for k in p:
				m.set_meta(k, p[k])
			m.set_meta("kiln_class", cls)
			add_child(m)
			m.global_transform = _xf(e)
			e["node"] = m


func _enter(e: Dictionary, b: Node3D) -> void:
	if not _is_player(b):
		return
	match String(e["cls"]):
		"Trigger":
			if e.get("fired", false) and _p(e, "once", true):
				return
			e["fired"] = true
			var d := float(_p(e, "delay", 0.0))
			if d > 0.0:
				await get_tree().create_timer(d).timeout
			var ev: String = _p(e, "event", "")
			if ev != "":
				kiln_event.emit(ev, e["node"])
			_fire(e["targets"])
		"KillZone":
			_respawn(b)
		"Teleport":
			var t: Variant = _first_target(e)
			if t != null:
				b.global_transform = Transform3D(_xf(t).basis, _xf(t).origin)
				if "velocity" in b:
					b.set("velocity", Vector3.ZERO)
		"Ladder":
			b.set_meta("kiln_ladder", float(_p(e, "speed", 3.0)))
		"Checkpoint":
			_checkpoint = _xf(e).origin
			kiln_event.emit("checkpoint", e["node"])
		"Pickup":
			var a: Area3D = e["node"]
			if not a.visible:
				return
			picked_up.emit(String(_p(e, "item", "coin")), float(_p(e, "amount", 1.0)))
			kiln_event.emit("pickup:" + String(_p(e, "item", "coin")), a)
			a.visible = false
			a.set_deferred("monitoring", false)
			var r := float(_p(e, "respawn", 0.0))
			if r > 0.0:
				await get_tree().create_timer(r).timeout
				a.visible = true
				a.set_deferred("monitoring", true)


func _exit(e: Dictionary, b: Node3D) -> void:
	if String(e["cls"]) == "Ladder" and b.has_meta("kiln_ladder"):
		b.remove_meta("kiln_ladder")


func _first_target(e: Dictionary) -> Variant:
	for n in e["targets"]:
		if _by_name.has(n):
			return _by_name[n]
	return null


func _respawn(b: Node3D) -> void:
	var at: Variant = _checkpoint if _checkpoint != null else _start
	if at != null:
		b.global_position = at
	if "velocity" in b:
		b.set("velocity", Vector3.ZERO)
	kiln_event.emit("died", b)


func _fire(names: Array) -> void:
	for n in names:
		if _by_name.has(n):
			_activate(_by_name[n])


func _activate(t: Dictionary) -> void:
	match String(t["cls"]):
		"Door":
			_door(t, not t.get("open", false))
		"Platform":
			t["paused"] = not t.get("paused", false)
		"Sound":
			var s: AudioStreamPlayer3D = t.get("node")
			if s != null:
				s.play()
		"Relay":
			await get_tree().create_timer(float(_p(t, "delay", 1.0))).timeout
			_fire(t["targets"])
		"Trigger", "Button":
			_fire(t["targets"])
		"EnemySpawn":
			kiln_event.emit("spawn", t.get("node"))
		"Pickup":
			var a: Area3D = t.get("node")
			if a != null:
				a.visible = true
				a.set_deferred("monitoring", true)
		_:
			kiln_event.emit("activate:" + String(t["name"]), t.get("node"))


func _door(e: Dictionary, open: bool) -> void:
	var n: Node3D = e.get("node")
	if n == null or e.get("open", false) == open:
		return
	e["open"] = open
	var to: Vector3 = e["away"] if open else e["home"]
	var dist := n.position.distance_to(to)
	var tw := create_tween()
	tw.tween_property(n, "position", to, dist / max(float(_p(e, "speed", 2.0)), 0.01))
	var wait := float(_p(e, "wait", 3.0))
	if open and wait >= 0.0:
		await tw.finished
		await get_tree().create_timer(wait).timeout
		_door(e, false)


func _platform(e: Dictionary) -> void:
	var n: Node3D = e["node"]
	var speed: float = max(float(_p(e, "speed", 2.0)), 0.01)
	var wait := float(_p(e, "wait", 1.0))
	var t: float = Vector3(e["home"]).distance_to(e["away"]) / speed
	while is_inside_tree():
		for to in [e["away"], e["home"]]:
			while e.get("paused", false):
				await get_tree().physics_frame
			var tw := create_tween().set_process_mode(Tween.TWEEN_PROCESS_PHYSICS)
			tw.tween_property(n, "position", to, t)
			await tw.finished
			if wait > 0.0:
				await get_tree().create_timer(wait).timeout


func _unhandled_input(ev: InputEvent) -> void:
	if not (ev is InputEventKey and ev.pressed and not ev.echo and ev.keycode == KEY_E):
		return
	var p := _player()
	if p == null:
		return
	for b in _buttons:
		var n: Node3D = b["node"]
		if n.global_position.distance_to(p.global_position) <= float(_p(b, "range", 2.5)) + _v3(b.get("size", [0, 0, 0])).length() * 0.5:
			if b.get("fired", false) and _p(b, "once", false):
				continue
			b["fired"] = true
			var ev_name: String = _p(b, "event", "")
			if ev_name != "":
				kiln_event.emit(ev_name, n)
			_fire(b["targets"])
			var tw := create_tween()
			tw.tween_property(n, "position", b["home"] - n.basis.z * 0.04, 0.08)
			tw.tween_property(n, "position", b["home"], 0.12)
"#;

impl BuildTab {
    /// Level-only shelf items (entities, library shapes, decals): placed at `pl`. Returns false for keys it does not know.
    pub(super) fn level_drop(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, key: &str, pl: &ops::Place) -> bool {
        if let Some(c) = key.strip_prefix("ent:").filter(|c| class(c).is_some()) { if add(scene, &mut self.sel, cx.shared, c, pl).is_some() { self.commit(scene, "add entity"); } return true; }
        if let Some(k) = key.strip_prefix("shape:") { if let Some(id) = super::shapes::add_shape(scene, &mut self.sel, k, pl, self.active_mat) { let _ = id; self.commit(scene, "add shape"); } return true; }
        if key == "decal" { if self.add_decal(scene, cx, pl) { self.commit(scene, "add decal"); } return true; }
        false
    }
    /// Shelf tiles for the Level's entities, library shapes and decal.
    pub(super) fn level_shelf(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.separator(); for (k, l) in super::shapes::LIBRARY { self.tile(ui, scene, cx, &format!("shape:{k}"), l, None, Some("shape")); }
        ui.separator(); self.tile(ui, scene, cx, "decal", "Decal", None, Some("decal"));
        ui.separator(); for c in CLASSES { self.tile(ui, scene, cx, &format!("ent:{}", c.id), c.label, None, Some(c.id)); }
    }
}

/// Unity's form of the records (left-handed positions and rotations, settings as key / value lists for JsonUtility).
pub fn unity_records(scene: &BuildScene, names: &HashMap<ObjId, String>, files: &mut Vec<(String, Vec<u8>)>) -> Vec<Value> {
    use crate::unity::{to_unity_pos, to_unity_rot};
    let by_name: HashMap<&str, ObjId> = scene.objects.iter().map(|o| (o.name.as_str(), o.id)).collect();
    records(scene, &|id| names.get(&id).cloned(), files).into_iter().map(|r| {
        let x: Vec<f32> = r["xf"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_else(|| vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        let m = Mat4::from_cols(Vec3::new(x[0], x[1], x[2]).extend(0.0), Vec3::new(x[3], x[4], x[5]).extend(0.0), Vec3::new(x[6], x[7], x[8]).extend(0.0), Vec3::new(x[9], x[10], x[11]).extend(1.0));
        let (_, q, t) = m.to_scale_rotation_translation(); let cls = r["cls"].as_str().unwrap_or("").to_string(); let kind = class(&cls).map(|c| c.kind).unwrap_or(0);
        let (mut keys, mut values) = (vec![], vec![]); let mut mv = json!([0.0, 0.0, 0.0]); let mut sound = String::new();
        if let Some(p) = r["p"].as_object() { for (k, v) in p { match k.as_str() { "move" => { let a: Vec<f32> = v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default(); if a.len() == 3 { mv = json!(to_unity_pos(Vec3::new(a[0], a[1], a[2]))); } }
            "sound" => sound = v.as_str().unwrap_or("").to_string(), _ => { keys.push(k.clone()); values.push(match v { Value::String(s) => s.clone(), other => other.to_string() }); } } } }
        let node = r["name"].as_str().and_then(|n| by_name.get(n)).and_then(|id| names.get(id)).cloned().unwrap_or_default();
        json!({"cls": cls, "name": r["name"], "kind": kind, "node": if kind == 2 { node } else { String::new() }, "targets": r["targets"], "pos": to_unity_pos(t), "rot": to_unity_rot(q), "size": r.get("size").cloned().unwrap_or(json!([0.0, 0.0, 0.0])), "move": mv, "keys": keys, "values": values, "sound": sound})
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A level with every kind of new export (entities, decal, navigation, baked lighting) written to KILN_LEVEL_OUT for a Godot check.
    #[test] #[ignore] fn level_extras_bundle() {
        let Ok(out) = std::env::var("KILN_LEVEL_OUT") else { return };
        let mut s = BuildScene::default(); s.name = "extras".into(); let mut sh = Shared::default(); let mut sel = Sel::default();
        let t = sh.add_texture("bricks", 4, 4, vec![200; 64]); let m = s.new_material("bricks", Some(t));
        let floor = s.add_mesh_object("Floor", emesh::make_box(20.0, 0.5, 20.0)); { let o = s.obj_mut(floor).unwrap(); o.collision = Collision::Trimesh; for f in o.mesh_mut().faces.iter_mut() { f.m = Some(m); f.tx.world = true; } }
        let at = |x: f32, z: f32| ops::Place { x, y: 0.25, z, rot_y: 0.0, snap: false };
        for (c, x) in [("Trigger", -4.0), ("Door", 0.0), ("Button", 2.0), ("Pickup", 4.0), ("Checkpoint", 6.0), ("KillZone", -6.0), ("Teleport", -8.0), ("TeleportTarget", 8.0), ("Relay", 9.0), ("Platform", -2.0), ("Ladder", 3.0), ("EnemySpawn", 5.0), ("Sound", 7.0)] { add(&mut s, &mut sel, &mut sh, c, &at(x, 0.0)).unwrap(); }
        let byname = |s: &BuildScene, n: &str| s.objects.iter().find(|o| o.name == n).unwrap().id;
        let tr = byname(&s, "Trigger"); s.obj_mut(tr).unwrap().props.insert("target".into(), "Door, Relay".into());
        let tp = byname(&s, "Teleport"); s.obj_mut(tp).unwrap().props.insert("target".into(), "TeleportTarget".into());
        let sp = s.add_object("PlayerSpawn", ObjKind::Spawn); s.obj_mut(sp).unwrap().pos = [0.0, 0.3, 5.0];
        let d = s.add_mesh_object("Decal", { let mut q = emesh::make_plane(1.0, 1.0, 1, 1); for f in q.faces.iter_mut() { f.m = Some(m); } q }); s.obj_mut(d).unwrap().props.insert("decal".into(), "1".into());
        s.nav = Some(super::super::terrain::NavOpts::default()); s.bake_gi = true;
        let files = glb::godot_bundle(&s, &sh, "res://lvl").unwrap(); let dir = std::path::Path::new(&out).join("lvl"); std::fs::create_dir_all(&dir).unwrap(); glb::write_files(&dir, &files).unwrap();
        let tscn = String::from_utf8(files.iter().find(|f| f.0 == "extras.tscn").unwrap().1.clone()).unwrap(); println!("{tscn}");
        assert!(tscn.contains("KilnEntities") && tscn.contains("type=\"Decal\"") && tscn.contains("NavigationRegion3D") && tscn.contains("LightmapGI"));
    }
}
