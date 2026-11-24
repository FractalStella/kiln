use super::*;
use eframe::egui::{Color32, RichText};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Action { pub name: String, pub deadzone: f32, pub keys: Vec<i64>, pub other: usize, pub raw: String, pub orig_keys: Vec<i64> }

pub(super) fn key_name(k: i64) -> String {
    match k { 32 => "Space".into(), 48..=57 | 65..=90 => ((k as u8) as char).to_string(), 4194305 => "Escape".into(), 4194306 => "Tab".into(), 4194308 => "Backspace".into(), 4194309 | 4194310 => "Enter".into(), 4194312 => "Insert".into(), 4194312..=4194313 => "Delete".into(),
        4194319 => "Left".into(), 4194320 => "Up".into(), 4194321 => "Right".into(), 4194322 => "Down".into(), 4194325 => "Shift".into(), 4194326 => "Ctrl".into(), 4194328 => "Alt".into(), 4194332..=4194343 => format!("F{}", k - 4194331), _ => format!("key {k}") }
}

fn after<'a>(s: &'a str, key: &str) -> Option<&'a str> { s.find(key).map(|i| &s[i + key.len()..]) }
fn int_after(s: &str, key: &str) -> Option<i64> { let t = after(s, key)?; let e = t.find(|c: char| !c.is_ascii_digit() && c != '-').unwrap_or(t.len()); t[..e].parse().ok() }

pub(super) fn read_actions(text: &str) -> Vec<Action> {
    let mut out = vec![]; let mut inside = false; let mut cur: Option<(String, String)> = None;
    for l in text.lines() {
        let t = l.trim_end();
        if t.starts_with('[') { inside = t == "[input]"; continue; } if !inside { continue; }
        if let Some(c) = cur.as_mut() { c.1.push_str(t); c.1.push('\n'); if t == "}" { let (name, raw) = cur.take().unwrap(); out.push(parse_action(&name, &raw)); } continue; }
        if let Some((name, rest)) = t.split_once('=') { if rest.trim() == "{" { cur = Some((name.trim().to_string(), format!("{t}\n"))); } }
    }
    out
}
fn parse_action(name: &str, raw: &str) -> Action {
    let dz = after(raw, "\"deadzone\":").and_then(|t| t.trim_start().split(',').next().and_then(|v| v.trim().parse::<f32>().ok())).unwrap_or(0.5);
    let mut keys = vec![]; let mut other = 0;
    for ev in raw.split("Object(").skip(1) { if ev.starts_with("InputEventKey") { let pk = int_after(ev, "\"physical_keycode\":").unwrap_or(0); let k = int_after(ev, "\"keycode\":").unwrap_or(0); keys.push(if pk != 0 { pk } else { k }); } else { other += 1; } }
    Action { name: name.to_string(), deadzone: dz, orig_keys: keys.clone(), keys, other, raw: raw.to_string() }
}
fn event_text(k: i64) -> String { format!("Object(InputEventKey,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"window_id\":0,\"alt_pressed\":false,\"shift_pressed\":false,\"ctrl_pressed\":false,\"meta_pressed\":false,\"pressed\":false,\"keycode\":0,\"physical_keycode\":{k},\"key_label\":0,\"unicode\":0,\"location\":0,\"echo\":false,\"script\":null)") }
fn action_text(a: &Action) -> String {
    if a.keys == a.orig_keys && !a.raw.is_empty() { return a.raw.clone(); }
    let mut evs: Vec<String> = a.keys.iter().map(|k| event_text(*k)).collect();
    for ev in a.raw.split("Object(").skip(1).filter(|e| !e.starts_with("InputEventKey")) { let end = ev.find("script\":null)").map(|i| i + "script\":null)".len()).unwrap_or(ev.len()); evs.push(format!("Object({}", &ev[..end])); }
    format!("{}={{\n\"deadzone\": {},\n\"events\": [{}]\n}}\n", a.name, a.deadzone, evs.join(", "))
}
pub(super) fn write_actions(text: &str, acts: &[Action]) -> String {
    let mut out = String::new(); let mut skip = false; let mut had = false;
    for l in text.lines() { let t = l.trim_end(); if t.starts_with('[') { if skip { skip = false; } if t == "[input]" { skip = true; had = true; out.push_str("[input]\n\n"); for a in acts { out.push_str(&action_text(a)); out.push('\n'); } continue; } } if !skip { out.push_str(l); out.push('\n'); } }
    if !had && !acts.is_empty() { if !out.ends_with("\n\n") { out.push('\n'); } out.push_str("[input]\n\n"); for a in acts { out.push_str(&action_text(a)); out.push('\n'); } }
    out
}

pub(super) fn read_autoloads(text: &str) -> Vec<(String, String)> {
    let mut v = vec![]; let mut inside = false; for l in text.lines() { let t = l.trim(); if t.starts_with('[') { inside = t == "[autoload]"; continue; } if inside { if let Some((k, p)) = t.split_once('=') { v.push((k.trim().to_string(), p.trim().trim_matches('"').trim_start_matches('*').to_string())); } } } v
}

pub(super) const LAYER_KINDS: &[(&str, &str)] = &[("2d_physics", "2D physics"), ("2d_render", "2D render"), ("2d_navigation", "2D navigation"), ("3d_physics", "3D physics"), ("3d_render", "3D render"), ("3d_navigation", "3D navigation")];
pub(super) fn read_layers(text: &str, kind: &str) -> Vec<String> {
    let mut v = vec![String::new(); 32]; let mut inside = false; for l in text.lines() { let t = l.trim(); if t.starts_with('[') { inside = t == "[layer_names]"; continue; } if inside { if let Some((k, val)) = t.split_once('=') { if let Some(n) = k.trim().strip_prefix(&format!("{kind}/layer_")).and_then(|n| n.parse::<usize>().ok()) { if (1..=32).contains(&n) { v[n - 1] = val.trim().trim_matches('"').to_string(); } } } } } v
}
pub(super) fn write_layers(text: &str, kind: &str, names: &[String]) -> String {
    let mut lines: Vec<String> = vec![]; let mut inside = false; let mut had = false; let mut insert_at: Option<usize> = None;
    for l in text.lines() { let t = l.trim(); if t.starts_with('[') { if inside && insert_at.is_none() { insert_at = Some(lines.len()); } inside = t == "[layer_names]"; had |= inside; lines.push(l.to_string()); continue; } if inside && t.starts_with(&format!("{kind}/layer_")) { continue; } lines.push(l.to_string()); }
    if inside && insert_at.is_none() { insert_at = Some(lines.len()); }
    let new: Vec<String> = names.iter().enumerate().filter(|(_, n)| !n.trim().is_empty()).map(|(i, n)| format!("{kind}/layer_{}=\"{}\"", i + 1, n.trim())).collect();
    if had { let at = insert_at.unwrap_or(lines.len()); let mut at2 = at; while at2 > 0 && lines[at2 - 1].trim().is_empty() { at2 -= 1; } for (i, n) in new.into_iter().enumerate() { lines.insert(at2 + i, n); } }
    else if !new.is_empty() { if lines.last().is_some_and(|l| !l.trim().is_empty()) { lines.push(String::new()); } lines.push("[layer_names]".into()); lines.push(String::new()); lines.extend(new); }
    lines.join("\n") + "\n"
}

#[derive(Default)]
pub(super) struct ProjSet { pub loaded: bool, pub actions: Vec<Action>, pub autoloads: Vec<(String, String)>, pub new_action: String, pub listen: Option<usize>, pub new_auto: (String, String), pub kind: usize, pub layers: Vec<String>, pub msg: String, pub text_seen: String }

impl ProjSet {
    fn load(&mut self, proj: &Path) { let t = std::fs::read_to_string(proj.join("project.godot")).unwrap_or_default(); self.actions = read_actions(&t); self.autoloads = read_autoloads(&t); self.layers = read_layers(&t, LAYER_KINDS[self.kind].0); self.loaded = true; }
    fn edit(&mut self, proj: &Path, f: impl FnOnce(&str) -> String) { let p = proj.join("project.godot"); let t = std::fs::read_to_string(&p).unwrap_or_default(); let n = f(&t); if n != t { match std::fs::write(&p, n) { Ok(_) => self.msg = "Saved. Restart the engine to apply".into(), Err(e) => self.msg = e.to_string() } } self.load(proj); }
}

pub(super) fn ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    if !st.loaded { st.load(proj); }
    ui.label(RichText::new("Input actions, autoloads and layer names are stored in project.godot. Restart the engine after changing them.").color(theme::BONE3).size(11.5));
    theme::section(ui, "Input actions");
    if let Some(i) = st.listen { if let Some(k) = ui.input(|inp| inp.events.iter().find_map(|e| if let egui::Event::Key { key, pressed: true, .. } = e { super::view::godot_key_pub(*key) } else { None })) { if let Some(a) = st.actions.get_mut(i) { if !a.keys.contains(&k) { a.keys.push(k); } } let acts = st.actions.clone(); st.listen = None; st.edit(proj, |t| write_actions(t, &acts)); } }
    let mut del: Option<usize> = None; let mut changed = false;
    for i in 0..st.actions.len() { ui.horizontal(|ui| {
        ui.add_sized([120.0, 18.0], egui::Label::new(RichText::new(&st.actions[i].name).monospace().color(theme::EMBER_HI)));
        let keys = st.actions[i].keys.clone(); let mut rm: Option<usize> = None; for (ki, k) in keys.iter().enumerate() { if ui.small_button(format!("{} ×", key_name(*k))).on_hover_text("Remove this key").clicked() { rm = Some(ki); } }
        if let Some(ki) = rm { st.actions[i].keys.remove(ki); changed = true; }
        if st.actions[i].other > 0 { ui.label(RichText::new(format!("+{} pad/mouse", st.actions[i].other)).color(theme::BONE3).size(11.0)); }
        if st.listen == Some(i) { ui.label(RichText::new("press a key…").color(theme::EMBER_HI)); } else if ui.small_button("+ key").clicked() { st.listen = Some(i); }
        if ui.small_button("Delete").clicked() { del = Some(i); } }); }
    if let Some(i) = del { st.actions.remove(i); changed = true; }
    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.new_action).hint_text("new action, e.g. jump").desired_width(180.0)); if ui.button("Add action").clicked() { let n = st.new_action.trim().to_lowercase().replace(' ', "_"); if n.is_empty() { crate::tabs::notify(crate::tabs::Level::Warn, "Type a name for the action first, for example jump"); } else if st.actions.iter().any(|a| a.name == n) { crate::tabs::notify(crate::tabs::Level::Warn, format!("There is already an action called {n}")); } if !n.is_empty() && !st.actions.iter().any(|a| a.name == n) { st.actions.push(Action { name: n, deadzone: 0.5, keys: vec![], other: 0, raw: String::new(), orig_keys: vec![] }); st.new_action.clear(); changed = true; } } });
    if changed { let acts = st.actions.clone(); st.edit(proj, |t| write_actions(t, &acts)); }
    theme::section(ui, "Autoloads");
    let mut rm: Option<String> = None; for (n, p) in st.autoloads.clone() { ui.horizontal(|ui| { ui.add_sized([140.0, 18.0], egui::Label::new(RichText::new(&n).monospace().color(theme::EMBER_HI))); ui.label(RichText::new(&p).size(11.5).color(theme::BONE2)); if ui.small_button("Remove").clicked() { rm = Some(n.clone()); } }); }
    if let Some(n) = rm { st.edit(proj, |t| super::hub::set_autoloads(t, &[], &[n])); }
    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.new_auto.0).hint_text("Name").desired_width(110.0)); ui.add(egui::TextEdit::singleline(&mut st.new_auto.1).hint_text("res://path/script.gd").desired_width(240.0)); if ui.button("Add autoload").clicked() && !st.new_auto.0.trim().is_empty() && st.new_auto.1.starts_with("res://") { let e = (st.new_auto.0.trim().to_string(), st.new_auto.1.trim().to_string()); st.new_auto = Default::default(); st.edit(proj, |t| super::hub::set_autoloads(t, &[e], &[])); } });
    theme::section(ui, "Layer names");
    ui.horizontal(|ui| { let cur = st.kind; egui::ComboBox::from_id_salt("ps_layers").selected_text(LAYER_KINDS[cur].1).show_ui(ui, |ui| { for (i, k) in LAYER_KINDS.iter().enumerate() { if ui.selectable_label(cur == i, k.1).clicked() { st.kind = i; st.layers = read_layers(&std::fs::read_to_string(proj.join("project.godot")).unwrap_or_default(), k.0); } } }); if theme::quiet_button(ui, "Save names", "Write layer names to project.godot").clicked() { let (k, n) = (LAYER_KINDS[st.kind].0, st.layers.clone()); st.edit(proj, |t| write_layers(t, k, &n)); } });
    egui::ScrollArea::vertical().id_salt("ps_layer_rows").max_height(200.0).show(ui, |ui| { for i in 0..32 { ui.horizontal(|ui| { ui.add_sized([28.0, 16.0], egui::Label::new(RichText::new(format!("{}", i + 1)).color(theme::BONE3).size(11.0))); ui.add(egui::TextEdit::singleline(&mut st.layers[i]).desired_width(220.0)); }); } });
    if !st.msg.is_empty() { ui.label(RichText::new(&st.msg).size(11.5).color(Color32::from_rgb(130, 196, 100))); }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[input]\n\njump={\n\"deadzone\": 0.5,\n\"events\": [Object(InputEventKey,\"resource_local_to_scene\":false,\"physical_keycode\":32,\"keycode\":0,\"script\":null)\n, Object(InputEventJoypadButton,\"button_index\":0,\"script\":null)]\n}\n\n[layer_names]\n\n2d_physics/layer_1=\"Walls\"\n3d_physics/layer_2=\"Foes\"\n\n[rendering]\n\nx=1\n";
    #[test] fn actions_parse_and_roundtrip() {
        let a = read_actions(T); assert_eq!(a.len(), 1); assert_eq!(a[0].keys, vec![32]); assert_eq!(a[0].other, 1); assert_eq!(write_actions(T, &a), T.to_string().replacen("\n\n[layer_names]", "\n\n[layer_names]", 1));
        let mut b = a.clone(); b[0].keys.push(65); b.push(Action { name: "run".into(), deadzone: 0.5, keys: vec![4194325], other: 0, raw: String::new(), orig_keys: vec![] }); let w = write_actions(T, &b); let back = read_actions(&w); assert_eq!(back.len(), 2); assert_eq!(back[0].keys, vec![32, 65]); assert_eq!(back[0].other, 1); assert_eq!(back[1].keys, vec![4194325]); assert!(w.contains("[application]") && w.contains("[rendering]") && w.contains("Walls"));
    }
    #[test] fn layers_roundtrip() { let v = read_layers(T, "2d_physics"); assert_eq!(v[0], "Walls"); assert_eq!(read_layers(T, "3d_physics")[1], "Foes"); let mut n = v.clone(); n[2] = "Coins".into(); let w = write_layers(T, "2d_physics", &n); assert_eq!(read_layers(&w, "2d_physics")[2], "Coins"); assert_eq!(read_layers(&w, "3d_physics")[1], "Foes"); assert!(w.contains("[rendering]")); let e = write_layers("a=1\n", "2d_render", &["Sky".into()]); assert!(e.contains("[layer_names]") && e.contains("2d_render/layer_1=\"Sky\"")); }
    #[test] fn autoloads_read() { let t = "[autoload]\n\nKilnSave=\"*res://addons/kiln_kit/save.gd\"\n"; assert_eq!(read_autoloads(t), vec![("KilnSave".to_string(), "res://addons/kiln_kit/save.gd".to_string())]); }
    #[test] #[ignore] fn dump_sample_project() { let d = std::path::PathBuf::from(std::env::var("KILN_DUMP").unwrap()); std::fs::create_dir_all(&d).unwrap(); let acts = vec![Action { name: "jump".into(), deadzone: 0.5, keys: vec![32, 65], other: 0, raw: String::new(), orig_keys: vec![] }]; std::fs::write(d.join("project.godot"), write_actions("config_version=5\n", &acts)).unwrap(); }
}
