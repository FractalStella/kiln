use super::*;
use super::{pcfg, psettings};
use eframe::egui::{Color32, RichText};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ev { Mouse(i64), JoyBtn(i64), JoyAxis(i64, i64), Unknown(String) }
#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct Action { pub name: String, pub deadzone: f32, pub keys: Vec<i64>, pub other: usize, pub raw: String, pub orig_keys: Vec<i64>, pub ev: Vec<Ev>, pub orig_ev: Vec<Ev> }

const MOUSE: &[&str] = &["", "Left", "Right", "Middle", "Wheel up", "Wheel down", "Wheel left", "Wheel right", "Extra 1", "Extra 2"];
const PAD: &[&str] = &["A", "B", "X", "Y", "Back", "Guide", "Start", "Left stick", "Right stick", "Left bumper", "Right bumper", "D-pad up", "D-pad down", "D-pad left", "D-pad right"];
const AXES: &[&str] = &["Left stick X", "Left stick Y", "Right stick X", "Right stick Y", "Left trigger", "Right trigger"];
pub(super) fn ev_name(e: &Ev) -> String {
    match e { Ev::Mouse(b) => format!("Mouse {}", MOUSE.get(*b as usize).copied().unwrap_or("button")), Ev::JoyBtn(b) => format!("Pad {}", PAD.get(*b as usize).copied().unwrap_or("button")), Ev::JoyAxis(a, sg) => format!("{} {}", AXES.get(*a as usize).copied().unwrap_or("Axis"), if *sg < 0 { "-" } else { "+" }), Ev::Unknown(_) => "Other".into() }
}
pub(super) const BUILTINS: &[(&str, &str, &[i64])] = &[("ui_accept", "Enter, Space", &[4194309, 32]), ("ui_select", "Space", &[32]), ("ui_cancel", "Escape", &[4194305]), ("ui_focus_next", "Tab", &[4194306]), ("ui_left", "Left arrow, pad left", &[4194319]), ("ui_right", "Right arrow, pad right", &[4194321]), ("ui_up", "Up arrow, pad up", &[4194320]), ("ui_down", "Down arrow, pad down", &[4194322]), ("ui_page_up", "Page up", &[4194323]), ("ui_page_down", "Page down", &[4194324]), ("ui_home", "Home", &[4194317]), ("ui_end", "End", &[4194318])];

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
    let mut keys = vec![]; let mut other = 0; let mut evs = vec![];
    for ev in raw.split("Object(").skip(1) {
        if ev.starts_with("InputEventKey") { let pk = int_after(ev, "\"physical_keycode\":").unwrap_or(0); let k = int_after(ev, "\"keycode\":").unwrap_or(0); keys.push(if pk != 0 { pk } else { k }); continue; }
        other += 1;
        evs.push(if ev.starts_with("InputEventMouseButton") { Ev::Mouse(int_after(ev, "\"button_index\":").unwrap_or(1)) } else if ev.starts_with("InputEventJoypadButton") { Ev::JoyBtn(int_after(ev, "\"button_index\":").unwrap_or(0)) } else if ev.starts_with("InputEventJoypadMotion") { let v = after(ev, "\"axis_value\":").and_then(|t| t.trim_start().split(|c| c == ',' || c == ')').next().and_then(|x| x.trim().parse::<f32>().ok())).unwrap_or(1.0); Ev::JoyAxis(int_after(ev, "\"axis\":").unwrap_or(0), if v < 0.0 { -1 } else { 1 }) } else { let end = ev.find("script\":null)").map(|i| i + "script\":null)".len()).unwrap_or(ev.len()); Ev::Unknown(format!("Object({}", &ev[..end])) });
    }
    Action { name: name.to_string(), deadzone: dz, orig_keys: keys.clone(), keys, other, raw: raw.to_string(), orig_ev: evs.clone(), ev: evs }
}
fn event_text(k: i64) -> String { format!("Object(InputEventKey,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"window_id\":0,\"alt_pressed\":false,\"shift_pressed\":false,\"ctrl_pressed\":false,\"meta_pressed\":false,\"pressed\":false,\"keycode\":0,\"physical_keycode\":{k},\"key_label\":0,\"unicode\":0,\"location\":0,\"echo\":false,\"script\":null)") }
fn ev_text(e: &Ev) -> String {
    match e {
        Ev::Mouse(b) => format!("Object(InputEventMouseButton,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"window_id\":0,\"alt_pressed\":false,\"shift_pressed\":false,\"ctrl_pressed\":false,\"meta_pressed\":false,\"button_mask\":0,\"position\":Vector2(0, 0),\"global_position\":Vector2(0, 0),\"factor\":1.0,\"button_index\":{b},\"canceled\":false,\"pressed\":true,\"double_click\":false,\"script\":null)"),
        Ev::JoyBtn(b) => format!("Object(InputEventJoypadButton,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"button_index\":{b},\"pressure\":0.0,\"pressed\":true,\"script\":null)"),
        Ev::JoyAxis(a, sg) => format!("Object(InputEventJoypadMotion,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"axis\":{a},\"axis_value\":{:.1},\"script\":null)", *sg as f32),
        Ev::Unknown(t) => t.clone(),
    }
}
fn action_text(a: &Action) -> String {
    if a.keys == a.orig_keys && a.ev == a.orig_ev && !a.raw.is_empty() && parse_action(&a.name, &a.raw).deadzone == a.deadzone { return a.raw.clone(); }
    let mut evs: Vec<String> = a.keys.iter().map(|k| event_text(*k)).collect();
    evs.extend(a.ev.iter().map(ev_text));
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

pub(super) const LAYER_KINDS: &[(&str, &str)] = &[("2d_physics", "2D physics"), ("2d_render", "2D render"), ("2d_navigation", "2D navigation"), ("3d_physics", "3D physics"), ("3d_render", "3D render"), ("3d_navigation", "3D navigation"), ("avoidance", "Avoidance")];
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

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Sub { #[default] General, Input, Autoloads, Layers, Groups, Locale, Plugins }
#[derive(Clone, Copy, PartialEq)]
enum PickFor { AutoNew, AutoRow(usize), Trans }
#[derive(Clone, Debug, Default)]
pub(super) struct Plugin { pub dir: String, pub name: String, pub desc: String, pub version: String, pub author: String, pub enabled: bool }

const TRANS_KEY: &str = "internationalization/locale/translations";
const PLUGIN_KEY: &str = "editor_plugins/enabled";

pub(super) fn read_autoloads3(text: &str) -> Vec<(String, String, bool)> {
    pcfg::section(text, "autoload").into_iter().map(|(k, v)| { let v = pcfg::unquote(&v); (k, v.trim_start_matches('*').to_string(), v.starts_with('*')) }).collect()
}
pub(super) fn write_autoloads3(text: &str, list: &[(String, String, bool)]) -> String {
    let lines: Vec<String> = list.iter().map(|(n, p, s)| format!("{n}={}", pcfg::quote(&format!("{}{p}", if *s { "*" } else { "" })))).collect();
    pcfg::replace_section(text, "autoload", &lines)
}
pub(super) fn read_groups(text: &str) -> Vec<(String, String)> { pcfg::section(text, "global_group").into_iter().map(|(k, v)| (k, pcfg::unquote(&v))).collect() }
pub(super) fn write_groups(text: &str, list: &[(String, String)]) -> String { let lines: Vec<String> = list.iter().map(|(n, d)| format!("{n}={}", pcfg::quote(d))).collect(); pcfg::replace_section(text, "global_group", &lines) }
pub(super) fn read_list(text: &str, key: &str) -> Vec<String> { pcfg::get(text, key).map(|v| pcfg::psa_parse(&v)).unwrap_or_default() }
pub(super) fn write_list(text: &str, key: &str, list: &[String]) -> String { if list.is_empty() { pcfg::remove(text, key) } else { pcfg::set(text, key, &pcfg::psa_fmt(list)) } }
pub(super) fn scan_plugins(proj: &Path, text: &str) -> Vec<Plugin> {
    let on = read_list(text, PLUGIN_KEY); let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(proj.join("addons")) { for e in rd.flatten() { let dir = e.file_name().to_string_lossy().to_string(); let cfg = e.path().join("plugin.cfg"); let Ok(t) = std::fs::read_to_string(&cfg) else { continue };
        let f = |k: &str| pcfg::get(&t, &format!("plugin/{k}")).map(|v| pcfg::unquote(&v)).unwrap_or_default();
        let path = format!("res://addons/{dir}/plugin.cfg"); out.push(Plugin { name: if f("name").is_empty() { dir.clone() } else { f("name") }, desc: f("description"), version: f("version"), author: f("author"), enabled: on.contains(&path), dir }); } }
    out.sort_by(|a, b| a.dir.cmp(&b.dir)); out
}

#[derive(Default)]
pub(super) struct ProjSet {
    pub loaded: bool, pub actions: Vec<Action>, pub autoloads: Vec<(String, String, bool)>, pub new_action: String, pub listen: Option<usize>, pub new_auto: (String, String), pub kind: usize, pub layers: Vec<String>, pub msg: String, pub text_seen: String,
    pub sub: Sub, pub g: psettings::PSet, pub builtin: bool, pub afilter: String, pub groups: Vec<(String, String)>, pub new_group: (String, String), pub trans: Vec<String>, pub plugins: Vec<Plugin>, pick: Option<PickFor>,
}

impl ProjSet {
    fn load(&mut self, proj: &Path) {
        let t = std::fs::read_to_string(proj.join("project.godot")).unwrap_or_default();
        self.actions = read_actions(&t); self.autoloads = read_autoloads3(&t); self.layers = read_layers(&t, LAYER_KINDS[self.kind].0); self.groups = read_groups(&t); self.trans = read_list(&t, TRANS_KEY); self.plugins = scan_plugins(proj, &t); self.loaded = true;
    }
    fn edit(&mut self, proj: &Path, f: impl FnOnce(&str) -> String) {
        let p = proj.join("project.godot"); let t = std::fs::read_to_string(&p).unwrap_or_default(); let n = f(&t);
        if n != t { match std::fs::write(&p, n) { Ok(_) => { self.msg = "Saved. Restart the engine to apply".into(); self.g.restart_needed = true; } Err(e) => self.msg = e.to_string() } }
        self.load(proj); self.g.loaded = false;
    }
}

fn info(ui: &mut egui::Ui, s: &str) { ui.label(RichText::new(s).color(theme::BONE3).size(11.5)); }
fn pick_res(proj: &Path, p: &Path) -> String { if p.starts_with(proj) { super::res_path(proj, p) } else { p.display().to_string() } }
fn pick_dialog(proj: &Path, exts: &'static [&'static str]) -> impl FnOnce() -> rfd::FileDialog + Send + 'static { let p = proj.to_path_buf(); move || rfd::FileDialog::new().set_directory(&p).add_filter("Files", exts) }

pub(super) fn ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    if !st.loaded { st.load(proj); }
    if let Some(pf) = st.pick { if let Some(v) = fd::take_many("ps_pick2") { st.pick = None; let res: Vec<String> = v.iter().map(|p| pick_res(proj, p)).collect(); match pf {
        PickFor::AutoNew => { if let Some(r) = res.first() { st.new_auto.1 = r.clone(); if st.new_auto.0.is_empty() { st.new_auto.0 = std::path::Path::new(r).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); } } }
        PickFor::AutoRow(i) => { if let Some(r) = res.first() { let mut l = st.autoloads.clone(); if let Some(e) = l.get_mut(i) { e.1 = r.clone(); } st.edit(proj, |t| write_autoloads3(t, &l)); } }
        PickFor::Trans => { let mut l = st.trans.clone(); for r in res { if !l.contains(&r) { l.push(r); } } st.edit(proj, |t| write_list(t, TRANS_KEY, &l)); } } } }
    ui.horizontal(|ui| { theme::segmented(ui, &mut st.sub, &[(Sub::General, "General", "Name, icon, splash, window, physics, rendering and every other setting"), (Sub::Input, "Input Map", "Actions and the keys, buttons and sticks that trigger them"), (Sub::Autoloads, "Autoloads", "Scripts and scenes loaded at start"), (Sub::Layers, "Layer names", "Names for physics, render, navigation and avoidance layers"), (Sub::Groups, "Groups", "Global groups"), (Sub::Locale, "Localization", "Translations and pseudolocalization"), (Sub::Plugins, "Plugins", "Plugins found in addons")]); });
    ui.add_space(4.0);
    match st.sub {
        Sub::General => psettings::ui(ui, &mut st.g, proj),
        Sub::Input => input_ui(ui, st, proj),
        Sub::Autoloads => autoload_ui(ui, st, proj),
        Sub::Layers => layers_ui(ui, st, proj),
        Sub::Groups => groups_ui(ui, st, proj),
        Sub::Locale => locale_ui(ui, st, proj),
        Sub::Plugins => plugins_ui(ui, st, proj),
    }
    if st.sub != Sub::General && !st.msg.is_empty() { ui.label(RichText::new(&st.msg).size(11.5).color(Color32::from_rgb(130, 196, 100))); }
}

fn input_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Actions are stored in project.godot. Restart the engine after changing them.");
    if let Some(i) = st.listen { if let Some(k) = ui.input(|inp| inp.events.iter().find_map(|e| if let egui::Event::Key { key, pressed: true, .. } = e { super::view::godot_key_pub(*key) } else { None })) { if let Some(a) = st.actions.get_mut(i) { if !a.keys.contains(&k) { a.keys.push(k); } } let acts = st.actions.clone(); st.listen = None; st.edit(proj, |t| write_actions(t, &acts)); } }
    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.afilter).hint_text("Filter actions").desired_width(160.0)); ui.checkbox(&mut st.builtin, "Show built-in ui_* actions"); });
    let f = st.afilter.trim().to_lowercase(); let mut del: Option<usize> = None; let mut changed = false;
    egui::ScrollArea::vertical().id_salt("ps_input").max_height(ui.available_height() - 50.0).show(ui, |ui| {
        for i in 0..st.actions.len() {
            if !f.is_empty() && !st.actions[i].name.to_lowercase().contains(&f) { continue; }
            let is_b = BUILTINS.iter().any(|b| b.0 == st.actions[i].name);
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([130.0, 18.0], egui::Label::new(RichText::new(&st.actions[i].name).monospace().color(theme::EMBER_HI)));
                let keys = st.actions[i].keys.clone(); let mut rm: Option<usize> = None; for (ki, k) in keys.iter().enumerate() { if ui.small_button(format!("{} ×", key_name(*k))).on_hover_text("Remove this key").clicked() { rm = Some(ki); } }
                if let Some(ki) = rm { st.actions[i].keys.remove(ki); changed = true; }
                let evs = st.actions[i].ev.clone(); let mut rme: Option<usize> = None; for (ei, e) in evs.iter().enumerate() { if ui.small_button(format!("{} ×", ev_name(e))).on_hover_text("Remove this event").clicked() { rme = Some(ei); } }
                if let Some(ei) = rme { st.actions[i].ev.remove(ei); changed = true; }
                if st.listen == Some(i) { ui.label(RichText::new("press a key…").color(theme::EMBER_HI)); } else if ui.small_button("+ key").clicked() { st.listen = Some(i); }
                ui.menu_button("+ mouse", |ui| { for b in 1..=9usize { if ui.button(MOUSE[b]).clicked() { st.actions[i].ev.push(Ev::Mouse(b as i64)); changed = true; ui.close(); } } });
                ui.menu_button("+ pad", |ui| { for (b, n) in PAD.iter().enumerate() { if ui.button(*n).clicked() { st.actions[i].ev.push(Ev::JoyBtn(b as i64)); changed = true; ui.close(); } } ui.separator(); for (a, n) in AXES.iter().enumerate() { for sg in [-1i64, 1] { if ui.button(format!("{n} {}", if sg < 0 { "-" } else { "+" })).clicked() { st.actions[i].ev.push(Ev::JoyAxis(a as i64, sg)); changed = true; ui.close(); } } } });
                let mut dz = st.actions[i].deadzone; if ui.add(egui::DragValue::new(&mut dz).range(0.0..=1.0).speed(0.01).prefix("deadzone ")).changed() { st.actions[i].deadzone = dz; }
                if ui.small_button(if is_b { "Reset" } else { "Delete" }).on_hover_text(if is_b { "Remove the override and use the built-in keys again" } else { "Delete this action" }).clicked() { del = Some(i); }
            });
        }
        if st.builtin { theme::section(ui, "Built-in actions"); for (n, d, keys) in BUILTINS { if st.actions.iter().any(|a| a.name == *n) || (!f.is_empty() && !n.contains(&f)) { continue; } ui.horizontal(|ui| { ui.add_sized([130.0, 18.0], egui::Label::new(RichText::new(*n).monospace().color(theme::BONE2))); ui.label(RichText::new(format!("built in: {d}")).size(11.5).color(theme::BONE3)); if ui.small_button("Override").on_hover_text("Copy the default keys into the project so you can change them").clicked() { st.actions.push(Action { name: n.to_string(), deadzone: 0.5, keys: keys.to_vec(), ..Default::default() }); changed = true; } }); } }
    });
    if let Some(i) = del { st.actions.remove(i); changed = true; }
    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.new_action).hint_text("new action, e.g. jump").desired_width(180.0)); if ui.button("Add action").clicked() { let n = st.new_action.trim().to_lowercase().replace(' ', "_"); if n.is_empty() { crate::tabs::notify(crate::tabs::Level::Warn, "Type a name for the action first, for example jump"); } else if st.actions.iter().any(|a| a.name == n) { crate::tabs::notify(crate::tabs::Level::Warn, format!("There is already an action called {n}")); } else { st.actions.push(Action { name: n, deadzone: 0.5, ..Default::default() }); st.new_action.clear(); changed = true; } } });
    if changed { let acts = st.actions.clone(); st.edit(proj, |t| write_actions(t, &acts)); }
}

fn autoload_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Autoloads start with the game, in this order. A singleton is reachable by its name from every script.");
    let list = st.autoloads.clone(); let mut new = list.clone(); let mut dirty = false; let mut pick: Option<PickFor> = None;
    for (i, (n, p, s)) in list.iter().enumerate() { ui.horizontal(|ui| {
        ui.add_sized([140.0, 18.0], egui::Label::new(RichText::new(n).monospace().color(theme::EMBER_HI)));
        ui.label(RichText::new(p).size(11.5).color(theme::BONE2));
        let mut sg = *s; if ui.checkbox(&mut sg, "Singleton").changed() { new[i].2 = sg; dirty = true; }
        if ui.small_button("Change").clicked() { pick = Some(PickFor::AutoRow(i)); }
        if ui.add_enabled(i > 0, egui::Button::new("Up").small()).clicked() { new.swap(i, i - 1); dirty = true; }
        if ui.add_enabled(i + 1 < list.len(), egui::Button::new("Down").small()).clicked() { new.swap(i, i + 1); dirty = true; }
        if ui.small_button("Remove").clicked() { new.remove(i); dirty = true; } }); if dirty { break; } }
    if list.is_empty() { info(ui, "No autoloads yet"); }
    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.new_auto.0).hint_text("Name").desired_width(110.0)); ui.add(egui::TextEdit::singleline(&mut st.new_auto.1).hint_text("res://path/script.gd").desired_width(260.0)); if ui.small_button("Browse").clicked() { pick = Some(PickFor::AutoNew); }
        if ui.button("Add autoload").clicked() && !st.new_auto.0.trim().is_empty() && st.new_auto.1.starts_with("res://") { new.push((st.new_auto.0.trim().to_string(), st.new_auto.1.trim().to_string(), true)); st.new_auto = Default::default(); dirty = true; } });
    if let Some(pf) = pick { st.pick = Some(pf); fd::pick_many("ps_pick2", pick_dialog(proj, &["gd", "tscn", "scn", "cs", "kn"])); }
    if dirty { st.edit(proj, |t| write_autoloads3(t, &new)); }
}

fn layers_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    ui.horizontal(|ui| { let cur = st.kind; egui::ComboBox::from_id_salt("ps_layers").selected_text(LAYER_KINDS[cur].1).show_ui(ui, |ui| { for (i, k) in LAYER_KINDS.iter().enumerate() { if ui.selectable_label(cur == i, k.1).clicked() { st.kind = i; st.layers = read_layers(&std::fs::read_to_string(proj.join("project.godot")).unwrap_or_default(), k.0); } } }); if theme::quiet_button(ui, "Save names", "Write layer names to project.godot").clicked() { let (k, n) = (LAYER_KINDS[st.kind].0, st.layers.clone()); st.edit(proj, |t| write_layers(t, k, &n)); } });
    egui::ScrollArea::vertical().id_salt("ps_layer_rows").auto_shrink([false, false]).show(ui, |ui| { for i in 0..32 { ui.horizontal(|ui| { ui.add_sized([28.0, 16.0], egui::Label::new(RichText::new(format!("{}", i + 1)).color(theme::BONE3).size(11.0))); ui.add(egui::TextEdit::singleline(&mut st.layers[i]).desired_width(240.0)); }); } });
}

fn groups_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Global groups can be used from any scene without adding nodes to them first.");
    let mut new = st.groups.clone(); let mut dirty = false;
    for i in 0..new.len() { ui.horizontal(|ui| { ui.add_sized([140.0, 18.0], egui::Label::new(RichText::new(&new[i].0).monospace().color(theme::EMBER_HI))); let r = ui.add(egui::TextEdit::singleline(&mut new[i].1).hint_text("description").desired_width(280.0)); if r.lost_focus() && new[i].1 != st.groups[i].1 { dirty = true; } if ui.small_button("Remove").clicked() { new.remove(i); dirty = true; } }); if dirty { break; } }
    if new.is_empty() { info(ui, "No global groups yet"); }
    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut st.new_group.0).hint_text("group name").desired_width(140.0)); ui.add(egui::TextEdit::singleline(&mut st.new_group.1).hint_text("description").desired_width(280.0)); if ui.button("Add group").clicked() { let n = st.new_group.0.trim().replace(' ', "_"); if !n.is_empty() && !new.iter().any(|g| g.0 == n) { new.push((n, st.new_group.1.trim().to_string())); st.new_group = Default::default(); dirty = true; } } });
    if dirty { st.edit(proj, |t| write_groups(t, &new)); }
}

fn locale_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Translation files (.csv, .po, .translation) loaded when the game starts.");
    let mut l = st.trans.clone(); let mut dirty = false;
    for i in 0..l.len() { ui.horizontal(|ui| { ui.label(RichText::new(&l[i]).size(12.0).color(theme::BONE2)); if ui.small_button("Remove").clicked() { l.remove(i); dirty = true; } }); if dirty { break; } }
    if l.is_empty() { info(ui, "No translations added"); }
    if ui.button("Add translations").clicked() { st.pick = Some(PickFor::Trans); fd::pick_many("ps_pick2", pick_dialog(proj, &["csv", "po", "mo", "translation"])); }
    if dirty { st.edit(proj, |t| write_list(t, TRANS_KEY, &l)); }
    theme::section(ui, "Pseudolocalization");
    let t = std::fs::read_to_string(proj.join("project.godot")).unwrap_or_default(); let key = "internationalization/pseudolocalization/use_pseudolocalization"; let mut on = pcfg::get(&t, key).as_deref() == Some("true");
    if ui.checkbox(&mut on, "Use pseudolocalization").on_hover_text("Replaces letters with accented ones to reveal text that is not translated or does not fit").changed() { st.edit(proj, |t| if on { pcfg::set(t, key, "true") } else { pcfg::remove(t, key) }); }
    info(ui, "More options (expansion ratio, prefix, suffix) are under General, Localization (Advanced).");
}

fn plugins_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Plugins found in res://addons. Enabled plugins are saved to project.godot.");
    if st.plugins.is_empty() { info(ui, "No plugins in this project"); }
    let mut flip: Option<usize> = None;
    for (i, p) in st.plugins.iter().enumerate() { ui.horizontal(|ui| { let mut on = p.enabled; if ui.checkbox(&mut on, "").changed() { flip = Some(i); } ui.vertical(|ui| { ui.label(RichText::new(format!("{} {}", p.name, p.version)).color(theme::BONE)); let d = [p.desc.clone(), if p.author.is_empty() { String::new() } else { format!("by {}", p.author) }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  "); if !d.is_empty() { info(ui, &d); } }); }); }
    if let Some(i) = flip { let path = format!("res://addons/{}/plugin.cfg", st.plugins[i].dir); let mut on = read_list(&std::fs::read_to_string(proj.join("project.godot")).unwrap_or_default(), PLUGIN_KEY); if st.plugins[i].enabled { on.retain(|x| *x != path); } else { on.push(path); } st.edit(proj, |t| write_list(t, PLUGIN_KEY, &on)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[input]\n\njump={\n\"deadzone\": 0.5,\n\"events\": [Object(InputEventKey,\"resource_local_to_scene\":false,\"physical_keycode\":32,\"keycode\":0,\"script\":null)\n, Object(InputEventJoypadButton,\"button_index\":0,\"script\":null)]\n}\n\n[layer_names]\n\n2d_physics/layer_1=\"Walls\"\n3d_physics/layer_2=\"Foes\"\n\n[rendering]\n\nx=1\n";
    #[test] fn actions_parse_and_roundtrip() {
        let a = read_actions(T); assert_eq!(a.len(), 1); assert_eq!(a[0].keys, vec![32]); assert_eq!(a[0].other, 1); assert_eq!(write_actions(T, &a), T.to_string().replacen("\n\n[layer_names]", "\n\n[layer_names]", 1));
        let mut b = a.clone(); b[0].keys.push(65); b.push(Action { name: "run".into(), deadzone: 0.5, keys: vec![4194325], ..Default::default() }); let w = write_actions(T, &b); let back = read_actions(&w); assert_eq!(back.len(), 2); assert_eq!(back[0].keys, vec![32, 65]); assert_eq!(back[0].other, 1); assert_eq!(back[1].keys, vec![4194325]); assert!(w.contains("[application]") && w.contains("[rendering]") && w.contains("Walls"));
    }
    #[test] fn layers_roundtrip() { let v = read_layers(T, "2d_physics"); assert_eq!(v[0], "Walls"); assert_eq!(read_layers(T, "3d_physics")[1], "Foes"); let mut n = v.clone(); n[2] = "Coins".into(); let w = write_layers(T, "2d_physics", &n); assert_eq!(read_layers(&w, "2d_physics")[2], "Coins"); assert_eq!(read_layers(&w, "3d_physics")[1], "Foes"); assert!(w.contains("[rendering]")); let e = write_layers("a=1\n", "2d_render", &["Sky".into()]); assert!(e.contains("[layer_names]") && e.contains("2d_render/layer_1=\"Sky\"")); }
    #[test] fn autoloads_read() { let t = "[autoload]\n\nKilnSave=\"*res://addons/kiln_kit/save.gd\"\n"; assert_eq!(read_autoloads(t), vec![("KilnSave".to_string(), "res://addons/kiln_kit/save.gd".to_string())]); }
    #[test] #[ignore] fn dump_sample_project() { let d = std::path::PathBuf::from(std::env::var("KILN_DUMP").unwrap()); std::fs::create_dir_all(&d).unwrap(); let acts = vec![Action { name: "jump".into(), deadzone: 0.5, keys: vec![32, 65], ..Default::default() }]; std::fs::write(d.join("project.godot"), write_actions("config_version=5\n", &acts)).unwrap(); }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    const T: &str = "config_version=5\n\n[autoload]\n\nA=\"*res://a.gd\"\nB=\"res://b.tscn\"\n\n[input]\n\nfire={\n\"deadzone\": 0.3,\n\"events\": [Object(InputEventMouseButton,\"button_index\":1,\"pressed\":true,\"script\":null)\n, Object(InputEventJoypadMotion,\"axis\":4,\"axis_value\":1.0,\"script\":null)\n, Object(InputEventJoypadButton,\"button_index\":2,\"pressed\":true,\"script\":null)]\n}\n";
    #[test] fn autoloads_keep_order_and_singleton() { let l = read_autoloads3(T); assert_eq!(l, vec![("A".into(), "res://a.gd".into(), true), ("B".into(), "res://b.tscn".into(), false)]); let mut n = l.clone(); n.swap(0, 1); n[0].2 = true; let w = write_autoloads3(T, &n); assert_eq!(read_autoloads3(&w), vec![("B".into(), "res://b.tscn".into(), true), ("A".into(), "res://a.gd".into(), true)]); assert!(w.contains("[input]")); }
    #[test] fn groups_and_lists_roundtrip() { let w = write_groups("a=1\n", &[("enemies".into(), "Foes".into())]); assert_eq!(read_groups(&w), vec![("enemies".into(), "Foes".into())]); let w = write_list(&w, TRANS_KEY, &["res://t.csv".into()]); assert_eq!(read_list(&w, TRANS_KEY), vec!["res://t.csv"]); let w = write_list(&w, TRANS_KEY, &[]); assert!(read_list(&w, TRANS_KEY).is_empty()); assert!(read_groups(&w).len() == 1); }
    #[test] fn pad_and_mouse_events_parse_edit_write() {
        let a = read_actions(T); assert_eq!(a[0].ev, vec![Ev::Mouse(1), Ev::JoyAxis(4, 1), Ev::JoyBtn(2)]); assert_eq!(a[0].deadzone, 0.3);
        let mut b = a.clone(); b[0].ev.remove(0); b[0].ev.push(Ev::JoyAxis(0, -1)); b[0].deadzone = 0.2; let w = write_actions(T, &b); let back = read_actions(&w); assert_eq!(back[0].ev, vec![Ev::JoyAxis(4, 1), Ev::JoyBtn(2), Ev::JoyAxis(0, -1)]); assert_eq!(back[0].deadzone, 0.2);
        let mut c = a.clone(); c[0].deadzone = 0.9; assert_eq!(read_actions(&write_actions(T, &c))[0].deadzone, 0.9);
    }
}
