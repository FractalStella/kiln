use super::*;
use super::{pcfg, psettings};
use crate::lang::dot_ember;
use eframe::egui::{Color32, RichText};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ev {
    Mouse(i64),
    JoyBtn(i64),
    JoyAxis(i64, i64),
    Unknown(String),
}
#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct Action {
    pub name: String,
    pub deadzone: f32,
    pub keys: Vec<i64>,
    pub other: usize,
    pub raw: String,
    pub orig_keys: Vec<i64>,
    pub ev: Vec<Ev>,
    pub orig_ev: Vec<Ev>,
}

const MOUSE: &[&str] = &["", "Left", "Right", "Middle", "Wheel up", "Wheel down", "Wheel left", "Wheel right", "Extra 1", "Extra 2"];
const PAD: &[&str] = &[
    "A",
    "B",
    "X",
    "Y",
    "Back",
    "Guide",
    "Start",
    "Left stick",
    "Right stick",
    "Left bumper",
    "Right bumper",
    "D-pad up",
    "D-pad down",
    "D-pad left",
    "D-pad right",
];
const AXES: &[&str] = &["Left stick X", "Left stick Y", "Right stick X", "Right stick Y", "Left trigger", "Right trigger"];
pub(super) fn ev_name(e: &Ev) -> String {
    match e {
        Ev::Mouse(b) => format!("Mouse {}", MOUSE.get(*b as usize).copied().unwrap_or("button")),
        Ev::JoyBtn(b) => format!("Pad {}", PAD.get(*b as usize).copied().unwrap_or("button")),
        Ev::JoyAxis(a, sg) => format!("{} {}", AXES.get(*a as usize).copied().unwrap_or("Axis"), if *sg < 0 { "-" } else { "+" }),
        Ev::Unknown(_) => "Other".into(),
    }
}
pub(super) const BUILTINS: &[(&str, &str, &[i64])] = &[
    ("ui_accept", "Enter, Space", &[4194309, 32]),
    ("ui_select", "Space", &[32]),
    ("ui_cancel", "Escape", &[4194305]),
    ("ui_focus_next", "Tab", &[4194306]),
    ("ui_left", "Left arrow, pad left", &[4194319]),
    ("ui_right", "Right arrow, pad right", &[4194321]),
    ("ui_up", "Up arrow, pad up", &[4194320]),
    ("ui_down", "Down arrow, pad down", &[4194322]),
    ("ui_page_up", "Page up", &[4194323]),
    ("ui_page_down", "Page down", &[4194324]),
    ("ui_home", "Home", &[4194317]),
    ("ui_end", "End", &[4194318]),
];

pub(super) fn key_name(k: i64) -> String {
    match k {
        32 => "Space".into(),
        48..=57 | 65..=90 => ((k as u8) as char).to_string(),
        4194305 => "Escape".into(),
        4194306 => "Tab".into(),
        4194308 => "Backspace".into(),
        4194309 | 4194310 => "Enter".into(),
        4194311 => "Insert".into(),
        4194312 => "Delete".into(),
        4194317 => "Home".into(),
        4194318 => "End".into(),
        4194323 => "Page Up".into(),
        4194324 => "Page Down".into(),
        4194327 => "Meta".into(),
        4194329 => "Caps Lock".into(),
        33..=47 | 58..=64 | 91..=96 | 123..=126 => ((k as u8) as char).to_string(),
        4194319 => "Left".into(),
        4194320 => "Up".into(),
        4194321 => "Right".into(),
        4194322 => "Down".into(),
        4194325 => "Shift".into(),
        4194326 => "Ctrl".into(),
        4194328 => "Alt".into(),
        4194332..=4194343 => format!("F{}", k - 4194331),
        _ => format!("key {k}"),
    }
}

fn after<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.find(key).map(|i| &s[i + key.len()..])
}
fn int_after(s: &str, key: &str) -> Option<i64> {
    let t = after(s, key)?;
    let e = t.find(|c: char| !c.is_ascii_digit() && c != '-').unwrap_or(t.len());
    t[..e].parse().ok()
}

pub(super) fn read_actions(text: &str) -> Vec<Action> {
    let mut out = vec![];
    let mut inside = false;
    let mut cur: Option<(String, String)> = None;
    for l in text.lines() {
        let t = l.trim_end();
        if t.starts_with('[') {
            inside = t == "[input]";
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(c) = cur.as_mut() {
            c.1.push_str(t);
            c.1.push('\n');
            if t == "}" {
                let (name, raw) = cur.take().unwrap();
                out.push(parse_action(&name, &raw));
            }
            continue;
        }
        if let Some((name, rest)) = t.split_once('=') {
            if rest.trim() == "{" {
                cur = Some((name.trim().to_string(), format!("{t}\n")));
            }
        }
    }
    out
}
fn parse_action(name: &str, raw: &str) -> Action {
    let dz = after(raw, "\"deadzone\":")
        .and_then(|t| t.trim_start().split(',').next().and_then(|v| v.trim().parse::<f32>().ok()))
        .unwrap_or(0.5);
    let mut keys = vec![];
    let mut other = 0;
    let mut evs = vec![];
    for ev in raw.split("Object(").skip(1) {
        if ev.starts_with("InputEventKey") {
            let pk = int_after(ev, "\"physical_keycode\":").unwrap_or(0);
            let k = int_after(ev, "\"keycode\":").unwrap_or(0);
            keys.push(if pk != 0 { pk } else { k });
            continue;
        }
        other += 1;
        evs.push(if ev.starts_with("InputEventMouseButton") {
            Ev::Mouse(int_after(ev, "\"button_index\":").unwrap_or(1))
        } else if ev.starts_with("InputEventJoypadButton") {
            Ev::JoyBtn(int_after(ev, "\"button_index\":").unwrap_or(0))
        } else if ev.starts_with("InputEventJoypadMotion") {
            let v = after(ev, "\"axis_value\":")
                .and_then(|t| t.trim_start().split(|c| c == ',' || c == ')').next().and_then(|x| x.trim().parse::<f32>().ok()))
                .unwrap_or(1.0);
            Ev::JoyAxis(int_after(ev, "\"axis\":").unwrap_or(0), if v < 0.0 { -1 } else { 1 })
        } else {
            let end = ev.find("script\":null)").map(|i| i + "script\":null)".len()).unwrap_or(ev.len());
            Ev::Unknown(format!("Object({}", &ev[..end]))
        });
    }
    Action {
        name: name.to_string(),
        deadzone: dz,
        orig_keys: keys.clone(),
        keys,
        other,
        raw: raw.to_string(),
        orig_ev: evs.clone(),
        ev: evs,
    }
}
fn event_text(k: i64) -> String {
    format!(
        "Object(InputEventKey,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"window_id\":0,\"alt_pressed\":false,\"shift_pressed\":false,\"ctrl_pressed\":false,\"meta_pressed\":false,\"pressed\":false,\"keycode\":0,\"physical_keycode\":{k},\"key_label\":0,\"unicode\":0,\"location\":0,\"echo\":false,\"script\":null)"
    )
}
fn ev_text(e: &Ev) -> String {
    match e {
        Ev::Mouse(b) => format!(
            "Object(InputEventMouseButton,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"window_id\":0,\"alt_pressed\":false,\"shift_pressed\":false,\"ctrl_pressed\":false,\"meta_pressed\":false,\"button_mask\":0,\"position\":Vector2(0, 0),\"global_position\":Vector2(0, 0),\"factor\":1.0,\"button_index\":{b},\"canceled\":false,\"pressed\":true,\"double_click\":false,\"script\":null)"
        ),
        Ev::JoyBtn(b) => format!(
            "Object(InputEventJoypadButton,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"button_index\":{b},\"pressure\":0.0,\"pressed\":true,\"script\":null)"
        ),
        Ev::JoyAxis(a, sg) => format!(
            "Object(InputEventJoypadMotion,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"axis\":{a},\"axis_value\":{:.1},\"script\":null)",
            *sg as f32
        ),
        Ev::Unknown(t) => t.clone(),
    }
}
fn action_text(a: &Action) -> String {
    if a.keys == a.orig_keys && a.ev == a.orig_ev && !a.raw.is_empty() && parse_action(&a.name, &a.raw).deadzone == a.deadzone {
        return a.raw.clone();
    }
    let mut kept: Vec<(i64, String)> = vec![];
    for ev in a.raw.split("Object(").skip(1) {
        if !ev.starts_with("InputEventKey") {
            continue;
        }
        let pk = int_after(ev, "\"physical_keycode\":").unwrap_or(0);
        let code = if pk != 0 { pk } else { int_after(ev, "\"keycode\":").unwrap_or(0) };
        if let Some(end) = ev.find("script\":null)") {
            kept.push((code, format!("Object({}", &ev[..end + "script\":null)".len()])));
        }
    }
    let mut evs: Vec<String> = a
        .keys
        .iter()
        .map(|k| match kept.iter().position(|(code, _)| code == k) {
            Some(i) => kept.remove(i).1,
            None => event_text(*k),
        })
        .collect();
    evs.extend(a.ev.iter().map(ev_text));
    format!("{}={{\n\"deadzone\": {},\n\"events\": [{}]\n}}\n", a.name, a.deadzone, evs.join(", "))
}
pub(super) fn write_actions(text: &str, acts: &[Action]) -> String {
    let mut out = String::new();
    let mut skip = false;
    let mut had = false;
    for l in text.lines() {
        let t = l.trim_end();
        if t.starts_with('[') {
            if skip {
                skip = false;
            }
            if t == "[input]" {
                skip = true;
                had = true;
                out.push_str("[input]\n\n");
                for a in acts {
                    out.push_str(&action_text(a));
                    out.push('\n');
                }
                continue;
            }
        }
        if !skip {
            out.push_str(l);
            out.push('\n');
        }
    }
    if !had && !acts.is_empty() {
        if !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str("[input]\n\n");
        for a in acts {
            out.push_str(&action_text(a));
            out.push('\n');
        }
    }
    out
}

pub(super) fn read_autoloads(text: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    let mut inside = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            inside = t == "[autoload]";
            continue;
        }
        if inside {
            if let Some((k, p)) = t.split_once('=') {
                v.push((k.trim().to_string(), p.trim().trim_matches('"').trim_start_matches('*').to_string()));
            }
        }
    }
    v
}

pub(super) const LAYER_KINDS: &[(&str, &str)] = &[
    ("2d_physics", "2D physics"),
    ("2d_render", "2D render"),
    ("2d_navigation", "2D navigation"),
    ("3d_physics", "3D physics"),
    ("3d_render", "3D render"),
    ("3d_navigation", "3D navigation"),
    ("avoidance", "Avoidance"),
];
pub(super) fn read_layers(text: &str, kind: &str) -> Vec<String> {
    let mut v = vec![String::new(); 32];
    let mut inside = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            inside = t == "[layer_names]";
            continue;
        }
        if inside {
            if let Some((k, val)) = t.split_once('=') {
                if let Some(n) = k.trim().strip_prefix(&format!("{kind}/layer_")).and_then(|n| n.parse::<usize>().ok()) {
                    if (1..=32).contains(&n) {
                        v[n - 1] = val.trim().trim_matches('"').to_string();
                    }
                }
            }
        }
    }
    v
}
pub(super) fn write_layers(text: &str, kind: &str, names: &[String]) -> String {
    let mut lines: Vec<String> = vec![];
    let mut inside = false;
    let mut had = false;
    let mut insert_at: Option<usize> = None;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if inside && insert_at.is_none() {
                insert_at = Some(lines.len());
            }
            inside = t == "[layer_names]";
            had |= inside;
            lines.push(l.to_string());
            continue;
        }
        if inside && t.starts_with(&format!("{kind}/layer_")) {
            continue;
        }
        lines.push(l.to_string());
    }
    if inside && insert_at.is_none() {
        insert_at = Some(lines.len());
    }
    let new: Vec<String> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.trim().is_empty())
        .map(|(i, n)| format!("{kind}/layer_{}=\"{}\"", i + 1, n.trim()))
        .collect();
    if had {
        let at = insert_at.unwrap_or(lines.len());
        let mut at2 = at;
        while at2 > 0 && lines[at2 - 1].trim().is_empty() {
            at2 -= 1;
        }
        for (i, n) in new.into_iter().enumerate() {
            lines.insert(at2 + i, n);
        }
    } else if !new.is_empty() {
        if lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("[layer_names]".into());
        lines.push(String::new());
        lines.extend(new);
    }
    lines.join("\n") + "\n"
}

/// A page of Game settings, in the order of the list at the side.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) enum Sub {
    #[default]
    Game,
    Window,
    Controls,
    Graphics,
    Sound,
    Loaded,
    Layers,
    Groups,
    Languages,
    Plugins,
    Advanced,
}
impl Sub {
    pub(super) const ALL: [Sub; 11] = [
        Sub::Game,
        Sub::Window,
        Sub::Controls,
        Sub::Graphics,
        Sub::Sound,
        Sub::Loaded,
        Sub::Layers,
        Sub::Groups,
        Sub::Languages,
        Sub::Plugins,
        Sub::Advanced,
    ];

    /// Its name, its icon, and the words search finds it by besides its settings.
    fn about(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sub::Game => ("Game", "play", "name icon start scene splash physics"),
            Sub::Window => ("Window", "frame", "screen size fullscreen"),
            Sub::Controls => ("Controls", "keyboard", "input map action key button gamepad controller touch"),
            Sub::Graphics => ("Graphics", "gauge", "quality preset renderer theme font"),
            Sub::Sound => ("Sound", "volume", "audio bus"),
            Sub::Loaded => ("Always loaded", "refresh", "autoload singleton shader globals"),
            Sub::Layers => ("Layer names", "layers", "physics collision render navigation"),
            Sub::Groups => ("Groups", "group", "global groups"),
            Sub::Languages => ("Languages", "globe", "translation localization locale remap pseudolocalization"),
            Sub::Plugins => ("Plugins", "plug", "addons add-ons"),
            Sub::Advanced => ("Advanced", "sliders", "every setting engine per-platform override upgrade project files"),
        }
    }
    pub(super) fn name(self) -> &'static str {
        self.about().0
    }
    pub(super) fn icon(self) -> &'static str {
        self.about().1
    }
    pub(super) fn words(self) -> &'static str {
        self.about().2
    }
    fn found(self, q: &str) -> bool {
        let (name, _, words) = self.about();
        name.to_lowercase().contains(q) || words.contains(q)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum PickFor {
    AutoNew,
    AutoRow(usize),
    Trans,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Plugin {
    pub dir: String,
    pub name: String,
    pub desc: String,
    pub version: String,
    pub author: String,
    pub enabled: bool,
}

const TRANS_KEY: &str = "internationalization/locale/translations";
const PLUGIN_KEY: &str = "editor_plugins/enabled";

pub(super) fn read_autoloads3(text: &str) -> Vec<(String, String, bool)> {
    pcfg::section(text, "autoload")
        .into_iter()
        .map(|(k, v)| {
            let v = pcfg::unquote(&v);
            (k, v.trim_start_matches('*').to_string(), v.starts_with('*'))
        })
        .collect()
}
pub(super) fn write_autoloads3(text: &str, list: &[(String, String, bool)]) -> String {
    let lines: Vec<String> =
        list.iter().map(|(n, p, s)| format!("{n}={}", pcfg::quote(&format!("{}{p}", if *s { "*" } else { "" })))).collect();
    pcfg::replace_section(text, "autoload", &lines)
}
pub(super) fn read_groups(text: &str) -> Vec<(String, String)> {
    pcfg::section(text, "global_group").into_iter().map(|(k, v)| (k, pcfg::unquote(&v))).collect()
}
pub(super) fn write_groups(text: &str, list: &[(String, String)]) -> String {
    let lines: Vec<String> = list.iter().map(|(n, d)| format!("{n}={}", pcfg::quote(d))).collect();
    pcfg::replace_section(text, "global_group", &lines)
}
pub(super) fn read_list(text: &str, key: &str) -> Vec<String> {
    pcfg::get(text, key).map(|v| pcfg::psa_parse(&v)).unwrap_or_default()
}
pub(super) fn write_list(text: &str, key: &str, list: &[String]) -> String {
    if list.is_empty() { pcfg::remove(text, key) } else { pcfg::set(text, key, &pcfg::psa_fmt(list)) }
}
pub(super) fn scan_plugins(proj: &Path, text: &str) -> Vec<Plugin> {
    let on = read_list(text, PLUGIN_KEY);
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(proj.join("addons")) {
        for e in rd.flatten() {
            let dir = e.file_name().to_string_lossy().to_string();
            let cfg = e.path().join("plugin.cfg");
            let Ok(t) = std::fs::read_to_string(&cfg) else { continue };
            let f = |k: &str| pcfg::get(&t, &format!("plugin/{k}")).map(|v| pcfg::unquote(&v)).unwrap_or_default();
            let path = format!("res://addons/{dir}/plugin.cfg");
            out.push(Plugin {
                name: if f("name").is_empty() { dir.clone() } else { f("name") },
                desc: f("description"),
                version: f("version"),
                author: f("author"),
                enabled: on.contains(&path),
                dir,
            });
        }
    }
    out.sort_by(|a, b| a.dir.cmp(&b.dir));
    out
}

#[derive(Default)]
pub(super) struct ProjSet {
    pub gfx: super::graphics::GfxUi,
    pub more: super::projset_more::More,
    pub listen_pad: Option<usize>,
    pub loaded: bool,
    /// When the settings file was last written, as these pages know it.
    seen: Option<std::time::SystemTime>,
    pub actions: Vec<Action>,
    pub autoloads: Vec<(String, String, bool)>,
    pub new_action: String,
    pub listen: Option<usize>,
    pub new_auto: (String, String),
    pub kind: usize,
    pub layers: Vec<String>,
    /// The same names as the file has them: one typed over them is not saved yet.
    saved_layers: Vec<String>,
    pub msg: String,
    pub sub: Sub,
    pub g: psettings::PSet,
    pub builtin: bool,
    pub afilter: String,
    pub groups: Vec<(String, String)>,
    pub new_group: (String, String),
    pub trans: Vec<String>,
    pub plugins: Vec<Plugin>,
    pick: Option<PickFor>,
    pub new_key: Option<i64>,
    pub focus_name: bool,
    pub new_trans: String,
}

impl ProjSet {
    /// Reads the settings file again when something else wrote it, such as the Packages page: a list is written back
    /// whole, so an old one would take out what the other added.
    fn refresh(&mut self, proj: &Path) {
        let now = psettings::settings_written(proj);
        if !self.loaded || self.seen != now {
            self.load(proj);
        }
        // A setting changed in its own row is known there already: its page stays as it is.
        self.g.loaded &= self.g.seen == now;
    }
    /// The layer names of the kind shown, as the settings file has them.
    fn read_layers(&mut self, text: &str) {
        self.saved_layers = read_layers(text, LAYER_KINDS[self.kind].0);
        self.layers = self.saved_layers.clone();
    }
    fn load(&mut self, proj: &Path) {
        self.seen = psettings::settings_written(proj);
        let t = crate::project::godot::settings_text(proj);
        self.actions = read_actions(&t);
        self.autoloads = read_autoloads3(&t);
        let typed = std::mem::take(&mut self.layers);
        let before = std::mem::take(&mut self.saved_layers);
        self.read_layers(&t);
        // Names typed but not saved stay, except after Reload.
        if self.loaded {
            for (i, name) in typed.into_iter().enumerate().filter(|(i, name)| before[*i].trim() != name.trim()) {
                self.layers[i] = name;
            }
        }
        self.groups = read_groups(&t);
        self.trans = read_list(&t, TRANS_KEY);
        self.plugins = scan_plugins(proj, &t);
        self.loaded = true;
    }
    fn edit(&mut self, proj: &Path, f: impl FnOnce(&str) -> String) {
        match crate::project::godot::edit_settings(proj, f) {
            Ok(true) => {
                self.msg = SAVED.into();
                self.g.restart_needed = true;
            }
            Ok(false) => {}
            Err(e) => self.msg = e.to_string(),
        }
        self.load(proj);
        self.g.loaded = false;
    }
}

fn info(ui: &mut egui::Ui, s: &str) {
    crate::theme::note(ui, if s.starts_with("No ") { crate::theme::Tone::Gold } else { crate::theme::Tone::Teal }, s);
}
fn pick_res(proj: &Path, p: &Path) -> String {
    if p.starts_with(proj) { super::res_path(proj, p) } else { p.display().to_string() }
}
fn pick_dialog(proj: &Path, exts: &'static [&'static str]) -> impl FnOnce() -> crate::ui::files::Dialog + Send + 'static {
    let p = proj.to_path_buf();
    move || crate::ui::files::Dialog::new().set_directory(&p).add_filter("Files", exts)
}

pub(super) fn ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    st.refresh(proj);
    if let Some(pf) = st.pick {
        if let Some(v) = crate::ui::files::take_many(&crate::ui::files::Asker::of(proj).key("ps_pick2")) {
            st.pick = None;
            let res: Vec<String> = v.iter().map(|p| pick_res(proj, p)).collect();
            match pf {
                PickFor::AutoNew => {
                    if let Some(r) = res.first() {
                        st.new_auto.1 = r.clone();
                        if st.new_auto.0.is_empty() {
                            st.new_auto.0 = autoload_default_name(r);
                        }
                    }
                }
                PickFor::AutoRow(i) => {
                    if let Some(r) = res.first() {
                        let mut l = st.autoloads.clone();
                        if let Some(e) = l.get_mut(i) {
                            e.1 = r.clone();
                        }
                        st.edit(proj, |t| write_autoloads3(t, &l));
                    }
                }
                PickFor::Trans => {
                    let mut l = st.trans.clone();
                    for r in res {
                        if !l.contains(&r) {
                            l.push(r);
                        }
                    }
                    st.edit(proj, |t| write_list(t, TRANS_KEY, &l));
                }
            }
        }
    }
    psettings::tick(ui, &mut st.g, proj);
    notices(ui, st, proj);
    let query = st.g.search.trim().to_lowercase();
    if !query.is_empty() {
        results(ui, st, proj, &query);
        return;
    }
    match st.sub {
        Sub::Game | Sub::Window | Sub::Sound => psettings::page(ui, &mut st.g, proj, st.sub),
        Sub::Graphics => {
            super::graphics::ui(ui, &mut st.gfx, proj);
            psettings::page(ui, &mut st.g, proj, st.sub);
        }
        Sub::Controls => {
            crate::theme::kit::section_card(
                ui,
                "Input map",
                "The actions your game listens for and the keys, buttons and sticks that trigger them",
                "sliders",
                |ui| input_ui(ui, st, proj),
            );
            psettings::page(ui, &mut st.g, proj, st.sub);
        }
        Sub::Loaded => {
            crate::theme::kit::section_card(
                ui,
                "Always loaded",
                "Scripts and scenes that load before everything else and stay for the whole game",
                "sliders",
                |ui| autoload_ui(ui, st, proj),
            );
            crate::theme::kit::Fold::new("Shader globals: values every shader in the game can read").id_salt("ps_shader_globals").show(
                ui,
                |ui| {
                    if let Some(change) = super::projset_more::globals_ui(ui, &mut st.more, proj) {
                        st.edit(proj, |t| change(t));
                    }
                },
            );
        }
        Sub::Layers => crate::theme::kit::section_card(
            ui,
            "Layer names",
            "Readable names for the physics, render and navigation layers",
            "sliders",
            |ui| layers_ui(ui, st, proj),
        ),
        Sub::Groups => crate::theme::kit::section_card(ui, "Global groups", "Groups every scene in the game can use", "sliders", |ui| {
            groups_ui(ui, st, proj)
        }),
        Sub::Languages => {
            psettings::page(ui, &mut st.g, proj, st.sub);
            crate::theme::kit::section_card(ui, "Translations", "Languages and the files that hold the words", "sliders", |ui| {
                locale_ui(ui, st, proj)
            });
        }
        Sub::Plugins => {
            crate::theme::kit::section_card(ui, "Plugins", "Add-ons switched on for this project", "sliders", |ui| plugins_ui(ui, st, proj))
        }
        Sub::Advanced => {
            let known: Vec<(String, String)> = st.g.rows.iter().map(|r| (r.name.clone(), r.val.clone())).collect();
            if let Some(change) = super::projset_more::overrides_ui(ui, &mut st.more, proj, &known) {
                st.edit(proj, |t| change(t));
            }
            psettings::advanced(ui, &mut st.g, proj);
        }
    }
}

const SAVED: &str = "Saved. Restart the engine to apply";

/// What every page says at its top: what was saved, what went wrong, and the way to read the file again.
fn notices(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    theme::row(ui, |ui| {
        if theme::quiet_button(ui, "Reload", "Read game.kgame and the engine again").clicked() {
            st.g.load(proj);
            st.loaded = false;
        }
        if st.g.restart_needed {
            ui.label(RichText::new(SAVED).size(crate::theme::text::BODY).color(crate::theme::SUCCESS));
            if theme::primary_button(ui, "refresh", "Restart the engine", "Reload every script and setting").clicked() {
                st.g.restart = true;
                st.g.restart_needed = false;
                st.msg.clear();
            }
        }
    });
    if !st.g.msg.is_empty() {
        ui.label(RichText::new(&st.g.msg).size(crate::theme::text::BODY).color(theme::TEXT));
    }
    if !st.msg.is_empty() && st.msg != SAVED {
        ui.label(RichText::new(&st.msg).size(crate::theme::text::BODY).color(theme::TEXT));
    }
}

/// The settings that match, then the other pages that hold what was asked for.
fn results(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path, query: &str) {
    let mut found = false;
    for page in Sub::ALL {
        if page.found(query) {
            found = true;
            if theme::btn_any(ui, format!("Open {}", page.name())).clicked() {
                st.sub = page;
                st.g.search.clear();
            }
        }
    }
    if !psettings::matching(ui, &mut st.g, proj, query) && !found {
        ui.label(RichText::new("No settings match").color(theme::TEXT_MUTED));
    }
}

fn ev_chip(ui: &mut egui::Ui, text: String, tip: &str) -> bool {
    theme::icon_text_button(ui, "delete", &text, false, tip).clicked()
}
fn name_cell(ui: &mut egui::Ui, text: &str, col: Color32) {
    ui.add_sized([theme::LABEL_W, theme::ROW_H], egui::Label::new(RichText::new(text).monospace().color(col)).truncate());
}

fn add_new_action(st: &mut ProjSet) -> bool {
    let n = st.new_action.trim().to_lowercase().replace(' ', "_");
    if n.is_empty() {
        crate::modules::notify(crate::modules::Level::Warn, "Type a name for the action first, for example jump");
        return false;
    }
    if st.actions.iter().any(|a| a.name == n) {
        crate::modules::notify(crate::modules::Level::Warn, format!("There is already an action called {n}"));
        return false;
    }
    st.actions.push(Action { name: n, deadzone: 0.5, keys: st.new_key.take().into_iter().collect(), ..Default::default() });
    st.new_action.clear();
    st.focus_name = true;
    true
}

fn pad_status(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    use super::pad;
    use crate::theme::{Tone, note as callout};
    pad::ensure(ui.ctx());
    if !pad::working() && pad::started() {
        callout(
            ui,
            Tone::Gold,
            "Kiln could not open the controller system on this computer. On Linux it needs read access to /dev/input (your user is usually in the input group or has a seat rule).",
        );
    }
    if let Some(i) = st.listen_pad {
        callout(ui, Tone::Ember, "Press a button or push a stick on your controller to add it. Esc cancels.");
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        if theme::esc(ui.ctx()) {
            st.listen_pad = None;
            pad::forget_presses();
        } else if let Some(p) = pad::take_press() {
            let ev = match p {
                pad::PadEv::Button(_, b, _) => Ev::JoyBtn(b as i64),
                pad::PadEv::Axis(_, a, v) => Ev::JoyAxis(a as i64, if v < 0.0 { -1 } else { 1 }),
            };
            if let Some(a) = st.actions.get_mut(i) {
                if !a.ev.contains(&ev) {
                    a.ev.push(ev);
                }
            }
            let acts = st.actions.clone();
            st.listen_pad = None;
            st.edit(proj, |t| write_actions(t, &acts));
        }
    }
}

fn input_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    pad_status(ui, st, proj);
    info(
        ui,
        "An action is a name your game listens for, like jump. Give it keys, mouse buttons or pad buttons, then use it in scripts with Input.is_action_pressed(\"jump\"). Restart the engine after changing them.",
    );
    if let Some(i) = st.listen {
        let mods_id = egui::Id::unique("ps_listen_mods");
        let now = ui.input(|inp| inp.modifiers);
        let before: egui::Modifiers = ui.data(|d| d.get_temp(mods_id)).unwrap_or(now);
        ui.data_mut(|d| d.insert_temp(mods_id, now));
        // Taken out of the input: the Esc or Space given to an action must not also close the page or press a button.
        let key = ui.input_mut(|inp| {
            let mut pressed = None;
            inp.events.retain(|e| match e {
                egui::Event::Key { key, pressed: true, .. } => {
                    pressed = pressed.or(super::view::godot_key(*key));
                    false
                }
                _ => true,
            });
            pressed
        });
        let held_id = egui::Id::unique("ps_listen_held");
        let mut held: Option<i64> = ui.data(|d| d.get_temp(held_id)).flatten();
        for (was, is, code) in [(before.shift, now.shift, 4194325), (before.ctrl, now.ctrl, 4194326), (before.alt, now.alt, 4194328)] {
            if is && !was && held.is_none() {
                held = Some(code);
            }
        }
        let released = match held {
            Some(4194325) => !now.shift,
            Some(4194326) => !now.ctrl,
            Some(4194328) => !now.alt,
            _ => false,
        };
        if key.is_some() {
            held = None;
        }
        let modifier = if released { held.take() } else { None };
        ui.data_mut(|d| d.insert_temp(held_id, held));
        if let Some(k) = key.or(modifier) {
            ui.data_mut(|d| {
                d.remove::<egui::Modifiers>(mods_id);
                d.remove::<Option<i64>>(held_id);
            });
            if let Some(a) = st.actions.get_mut(i) {
                if !a.keys.contains(&k) {
                    a.keys.push(k);
                }
            }
            let acts = st.actions.clone();
            st.listen = None;
            st.edit(proj, |t| write_actions(t, &acts));
        }
    }
    theme::row(ui, |ui| {
        ui.add(crate::theme::kit::TextEdit::search(&mut st.afilter, "Filter actions").desired_width(160.0));
        crate::forge_ui::toggle(ui, &mut st.builtin, "Show built-in ui_* actions", "");
        {
            use crate::theme::Tone;
            use crate::theme::kit::chip;
            let names = super::pad::names();
            if !super::pad::working() {
                chip(ui, "no controller support", Tone::Rust);
            } else if names.is_empty() {
                chip(ui, "no controller found", Tone::Gold);
            } else {
                for n in names {
                    chip(ui, &n, Tone::Moss);
                }
            }
        }
    });
    let f = st.afilter.trim().to_lowercase();
    let mut del: Option<usize> = None;
    let mut changed = false;
    ui.scope(|ui| {
        theme::grid("ps_input_grid").show(ui, |ui| {
            for h in ["Action", "Keys and buttons", "Add", "Deadzone", ""] {
                ui.label(RichText::new(h).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            }
            ui.end_row();
            for i in 0..st.actions.len() {
                if !f.is_empty() && !st.actions[i].name.to_lowercase().contains(&f) {
                    continue;
                }
                let is_b = BUILTINS.iter().any(|b| b.0 == st.actions[i].name);
                name_cell(ui, &st.actions[i].name.clone(), theme::ACCENT);
                ui.horizontal(|ui| {
                    let keys = st.actions[i].keys.clone();
                    let mut rm: Option<usize> = None;
                    for (ki, k) in keys.iter().enumerate() {
                        if ev_chip(ui, key_name(*k), "Remove this key") {
                            rm = Some(ki);
                        }
                    }
                    if let Some(ki) = rm {
                        st.actions[i].keys.remove(ki);
                        changed = true;
                    }
                    let evs = st.actions[i].ev.clone();
                    let mut rme: Option<usize> = None;
                    for (ei, e) in evs.iter().enumerate() {
                        if ev_chip(ui, ev_name(e), "Remove this event") {
                            rme = Some(ei);
                        }
                    }
                    if let Some(ei) = rme {
                        st.actions[i].ev.remove(ei);
                        changed = true;
                    }
                    if keys.is_empty() && evs.is_empty() {
                        ui.label(RichText::new("nothing yet").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                    }
                });
                ui.horizontal(|ui| {
                    if st.listen == Some(i) {
                        ui.label(RichText::new("press a key…").color(theme::ACCENT));
                    } else if theme::sbtn(ui, "+ key").clicked() {
                        st.listen = Some(i);
                    }
                    crate::theme::kit::menu_button(ui, "+ mouse", |ui| {
                        for b in 1..=9usize {
                            if crate::ui::menu::item(ui, "", &MOUSE[b]).clicked() {
                                st.actions[i].ev.push(Ev::Mouse(b as i64));
                                changed = true;
                                ui.close();
                            }
                        }
                    });
                    crate::theme::kit::menu_button(ui, "+ pad", |ui| {
                        if crate::ui::menu::item(ui, "record", "Listen: press a button")
                            .on_hover_text("Press a button or push a stick on your controller instead of picking from the list")
                            .clicked()
                        {
                            st.listen_pad = Some(i);
                            super::pad::forget_presses();
                            ui.close();
                        }
                        ui.separator();
                        for (b, n) in PAD.iter().enumerate() {
                            if crate::ui::menu::item(ui, "", &n).clicked() {
                                st.actions[i].ev.push(Ev::JoyBtn(b as i64));
                                changed = true;
                                ui.close();
                            }
                        }
                        ui.separator();
                        for (a, n) in AXES.iter().enumerate() {
                            for sg in [-1i64, 1] {
                                if crate::ui::menu::item(ui, "", &format!("{n} {}", if sg < 0 { "-" } else { "+" })).clicked() {
                                    st.actions[i].ev.push(Ev::JoyAxis(a as i64, sg));
                                    changed = true;
                                    ui.close();
                                }
                            }
                        }
                    });
                });
                let mut dz = st.actions[i].deadzone;
                if ui.add(crate::theme::kit::DragValue::new(&mut dz).range(0.0..=1.0).speed(0.01)).changed() {
                    st.actions[i].deadzone = dz;
                }
                if theme::sbtn(ui, if is_b { "Reset" } else { "Delete" })
                    .on_hover_text(if is_b { "Remove the override and use the built-in keys again" } else { "Delete this action" })
                    .clicked()
                {
                    del = Some(i);
                }
                ui.end_row();
            }
            if st.builtin {
                for (n, d, keys) in BUILTINS {
                    if st.actions.iter().any(|a| a.name == *n) || (!f.is_empty() && !n.contains(&f)) {
                        continue;
                    }
                    name_cell(ui, n, theme::TEXT_SECONDARY);
                    ui.label(RichText::new(format!("built in: {d}")).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                    ui.label("");
                    ui.label("");
                    if theme::sbtn(ui, "Override").on_hover_text("Copy the default keys into the project so you can change them").clicked()
                    {
                        st.actions.push(Action { name: n.to_string(), deadzone: 0.5, keys: keys.to_vec(), ..Default::default() });
                        changed = true;
                    }
                    ui.end_row();
                }
            }
        });
    });
    if let Some(i) = del {
        st.actions.remove(i);
        changed = true;
    }
    if st.actions.is_empty() && !st.builtin {
        info(ui, "No actions yet. Type a name below, press Tab, press the key, then Enter.");
    }
    ui.separator();
    let name_id = egui::Id::unique("ps_new_action");
    let cap_id = egui::Id::unique("ps_new_key");
    theme::row(ui, |ui| {
        let r = ui.add(
            crate::theme::kit::TextEdit::singleline(&mut st.new_action).id(name_id).hint_text("New action, e.g. jump").desired_width(180.0),
        );
        if theme::submitted(ui, &r) && !st.new_action.trim().is_empty() {
            changed |= add_new_action(st);
        }
        let was = ui.data(|d| d.get_temp::<bool>(cap_id)).unwrap_or(false);
        let label = match (st.new_key, was) {
            (_, true) => "press a key…".to_string(),
            (Some(k), _) => format!("Key: {}", key_name(k)),
            _ => "Key (Tab)".to_string(),
        };
        let cap = ui
            .add(crate::theme::kit::Button::new(label).wide(120.0).sense(egui::Sense::click()))
            .on_hover_text("Click, then press the key. Enter adds the action");
        // It listens for keys, so it keeps the focus a click gives it; other buttons lose it (`release_focus`).
        crate::modules::keyboard_owner(cap.id);
        if cap.clicked() {
            cap.request_focus();
        }
        let capturing = cap.has_focus();
        ui.data_mut(|d| d.insert_temp(cap_id, capturing));
        if capturing {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(cap.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })
            });
            let keys: Vec<egui::Key> = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { Some(*key) } else { None })
                    .collect()
            });
            for k in keys {
                match k {
                    egui::Key::Enter => {
                        if !st.new_action.trim().is_empty() {
                            changed |= add_new_action(st);
                        }
                    }
                    egui::Key::Tab | egui::Key::Escape => {}
                    other => {
                        if let Some(g) = super::view::godot_key(other) {
                            st.new_key = Some(g);
                        }
                    }
                }
            }
        }
        if theme::sbtn(ui, "Add action").clicked() {
            changed |= add_new_action(st);
        }
        if st.focus_name {
            st.focus_name = false;
            theme::focus(ui.ctx(), name_id);
        }
    });
    if changed {
        let acts = st.actions.clone();
        st.edit(proj, |t| write_actions(t, &acts));
    }
}

pub(super) fn autoload_default_name(res: &str) -> String {
    let stem = std::path::Path::new(res).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = String::new();
    let mut up = true;
    for c in stem.chars() {
        if c == '_' || c == '-' || c == ' ' {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Why Godot would refuse this autoload name, if it would.
/// `file` is what it would load. An Ember script may load under the name of its own class; the compiler sees to it.
pub(super) fn autoload_name_problem(name: &str, file: &Path, others: &[String], proj: &Path) -> Option<String> {
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Some(format!("\"{name}\" cannot be an autoload name: use letters, digits and _ only, not starting with a digit"));
    }
    if others.iter().any(|o| o == name) {
        return Some(format!("There is already an autoload called {name}"));
    }
    if crate::gdscript::names::is_type(name) {
        return Some(format!("{name} is the name of an engine class. Pick another name"));
    }
    fn scripts(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if path.is_dir() {
                scripts(&path, out);
            } else if path.extension().is_some_and(|e| e == "gd" || e == "ember") {
                out.push(path);
            }
        }
    }
    let mut found = vec![];
    scripts(proj, &mut found);
    for script in found.into_iter().filter(|script| script != file || !dot_ember::is_ember(script)) {
        let Ok(text) = std::fs::read_to_string(&script) else { continue };
        let has_it = if dot_ember::is_ember(&script) {
            dot_ember::main_class(&text).as_deref() == Some(name)
        } else {
            text.lines().any(|l| {
                l.trim_start()
                    .strip_prefix("class_name ")
                    .is_some_and(|r| r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next() == Some(name))
            })
        };
        if has_it {
            let shown = script.strip_prefix(proj).unwrap_or(&script).to_string_lossy().into_owned();
            return Some(format!("{shown} already has a class named {name}. The engine cannot have both; pick another autoload name"));
        }
    }
    None
}

fn autoload_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "These start with the game, in this order. A singleton is reachable by its name from every script.");
    let list = st.autoloads.clone();
    let mut new = list.clone();
    let mut dirty = false;
    let mut pick: Option<PickFor> = None;
    theme::grid("ps_auto_grid").show(ui, |ui| {
        for h in ["Name", "Path", "Singleton", "", "", "", ""] {
            ui.label(RichText::new(h).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
        }
        ui.end_row();
        for (i, (n, p, s)) in list.iter().enumerate() {
            name_cell(ui, n, theme::ACCENT);
            ui.add_sized(
                [300.0, theme::ROW_H],
                egui::Label::new(RichText::new(p).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).truncate(),
            );
            let mut sg = *s;
            if crate::forge_ui::toggle(ui, &mut sg, "", "") {
                new[i].2 = sg;
                dirty = true;
            }
            if theme::sbtn(ui, "Change").clicked() {
                pick = Some(PickFor::AutoRow(i));
            }
            if theme::btn_if(ui, i > 0, "Up").on_disabled_hover_text("Already at the top").clicked() {
                new.swap(i, i - 1);
                dirty = true;
            }
            if theme::btn_if(ui, i + 1 < list.len(), "Down").on_disabled_hover_text("Already at the bottom").clicked() {
                new.swap(i, i + 1);
                dirty = true;
            }
            if theme::sbtn(ui, "Remove").clicked() {
                new.remove(i);
                dirty = true;
            }
            ui.end_row();
            if dirty {
                break;
            }
        }
    });
    if list.is_empty() {
        info(ui, "Nothing is always loaded yet");
    }
    ui.separator();
    let (nid, pid) = (egui::Id::unique("ps_auto_name"), egui::Id::unique("ps_auto_path"));
    theme::row(ui, |ui| {
        let rn =
            ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_auto.0).id(nid).hint_text("Name").desired_width(theme::LABEL_W));
        let rp = ui.add(
            crate::theme::kit::TextEdit::singleline(&mut st.new_auto.1).id(pid).hint_text("res://path/script.gd").desired_width(300.0),
        );
        if theme::sbtn(ui, "Browse").clicked() {
            pick = Some(PickFor::AutoNew);
        }
        let has_path = !st.new_auto.1.trim().is_empty();
        let add = theme::btn_if(ui, has_path, "Add autoload").on_disabled_hover_text("Pick a script or a scene first").clicked();
        if theme::submitted(ui, &rn) && !st.new_auto.0.trim().is_empty() && st.new_auto.1.trim().is_empty() {
            theme::focus(ui.ctx(), pid);
        } else if add || theme::submitted(ui, &rn) || theme::submitted(ui, &rp) {
            let path = {
                let t = st.new_auto.1.trim();
                if t.is_empty() || t.starts_with("res://") { t.to_string() } else { format!("res://{}", t.trim_start_matches('/')) }
            };
            let typed = st.new_auto.0.trim();
            let name = if typed.is_empty() { autoload_default_name(&path) } else { typed.to_string() };
            let others: Vec<String> = new.iter().map(|a| a.0.clone()).collect();
            if path.len() > "res://".len() {
                let file = proj.join(path.trim_start_matches("res://"));
                if let Some(problem) = autoload_name_problem(&name, &file, &others, proj) {
                    crate::modules::notify(crate::modules::Level::Warn, problem);
                } else if !file.exists() {
                    crate::modules::notify(crate::modules::Level::Warn, format!("{path} is not in the project"));
                } else {
                    new.push((name, path, true));
                    st.new_auto = Default::default();
                    dirty = true;
                    theme::focus(ui.ctx(), nid);
                }
            }
        }
    });
    if let Some(pf) = pick {
        st.pick = Some(pf);
        crate::ui::files::pick_many(&crate::ui::files::Asker::of(proj).key("ps_pick2"), pick_dialog(proj, &["gd", "ember", "tscn", "scn"]));
    }
    if dirty {
        st.edit(proj, |t| write_autoloads3(t, &new));
    }
}

fn layers_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(
        ui,
        "Names for the 32 layers of each kind, so the collision settings say Walls and Enemies instead of Layer 1 and Layer 2. Pick the kind, type names, press Save names.",
    );
    theme::row(ui, |ui| {
        let cur = st.kind;
        crate::theme::kit::ComboBox::from_id_salt("ps_layers").selected_text(LAYER_KINDS[cur].1).show_ui(ui, |ui| {
            for (i, k) in LAYER_KINDS.iter().enumerate() {
                if crate::theme::kit::selectable_label(ui, cur == i, k.1).clicked() {
                    st.kind = i;
                    st.read_layers(&crate::project::godot::settings_text(proj));
                }
            }
        });
        if theme::quiet_button(ui, "Save names", "Saved with the game (Enter in a name does this too)").clicked() {
            let (k, n) = (LAYER_KINDS[st.kind].0, st.layers.clone());
            st.edit(proj, |t| write_layers(t, k, &n));
        }
    });
    let mut save = false;
    ui.scope(|ui| {
        theme::grid("ps_layer_grid").show(ui, |ui| {
            for i in 0..32 {
                ui.add_sized(
                    [28.0, theme::ROW_H],
                    egui::Label::new(RichText::new(format!("{}", i + 1)).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL)),
                );
                let field =
                    crate::theme::kit::TextEdit::singleline(&mut st.layers[i]).id(egui::Id::unique(("ps_layer", i))).desired_width(250.0);
                let r = ui.add_sized([260.0, theme::ROW_H], field);
                if theme::submitted(ui, &r) {
                    save = true;
                    if i < 31 {
                        theme::focus(ui.ctx(), egui::Id::unique(("ps_layer", i + 1)));
                    }
                }
                ui.end_row();
            }
        });
    });
    if save {
        let (k, n) = (LAYER_KINDS[st.kind].0, st.layers.clone());
        st.edit(proj, |t| write_layers(t, k, &n));
    }
}

fn groups_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Global groups can be used from any scene without adding nodes to them first.");
    let mut new = st.groups.clone();
    let mut dirty = false;
    theme::grid("ps_group_grid").show(ui, |ui| {
        for i in 0..new.len() {
            name_cell(ui, &new[i].0.clone(), theme::ACCENT);
            let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut new[i].1).hint_text("Description").desired_width(300.0));
            if r.lost_focus() && new[i].1 != st.groups[i].1 {
                dirty = true;
            }
            if theme::sbtn(ui, "Remove").clicked() {
                new.remove(i);
                dirty = true;
            }
            ui.end_row();
            if dirty {
                break;
            }
        }
    });
    if new.is_empty() {
        info(ui, "No global groups yet");
    }
    ui.separator();
    let (nid, did) = (egui::Id::unique("ps_group_name"), egui::Id::unique("ps_group_desc"));
    theme::row(ui, |ui| {
        let rn = ui.add(
            crate::theme::kit::TextEdit::singleline(&mut st.new_group.0).id(nid).hint_text("Group name").desired_width(theme::LABEL_W),
        );
        let rd = ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_group.1).id(did).hint_text("Description").desired_width(300.0));
        let add = theme::sbtn(ui, "Add group").clicked();
        if theme::submitted(ui, &rn) && !st.new_group.0.trim().is_empty() && st.new_group.1.trim().is_empty() {
            theme::focus(ui.ctx(), did);
        } else if add || theme::submitted(ui, &rn) || theme::submitted(ui, &rd) {
            let n = st.new_group.0.trim().replace(' ', "_");
            if !n.is_empty() && !new.iter().any(|g| g.0 == n) {
                new.push((n, st.new_group.1.trim().to_string()));
                st.new_group = Default::default();
                dirty = true;
                theme::focus(ui.ctx(), nid);
            }
        }
    });
    if dirty {
        st.edit(proj, |t| write_groups(t, &new));
    }
}

fn locale_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Translation files (.csv, .po, .translation) loaded when the game starts.");
    let mut l = st.trans.clone();
    let mut dirty = false;
    theme::grid("ps_trans_grid").show(ui, |ui| {
        for i in 0..l.len() {
            ui.add_sized(
                [380.0, theme::ROW_H],
                egui::Label::new(RichText::new(&l[i]).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).truncate(),
            );
            if theme::sbtn(ui, "Remove").clicked() {
                l.remove(i);
                dirty = true;
            }
            ui.end_row();
            if dirty {
                break;
            }
        }
    });
    if l.is_empty() {
        info(ui, "No translations added");
    }
    let tid = egui::Id::unique("ps_trans_path");
    theme::row(ui, |ui| {
        let r = ui.add(
            crate::theme::kit::TextEdit::singleline(&mut st.new_trans)
                .id(tid)
                .hint_text("res://translations/text.csv")
                .desired_width(300.0),
        );
        let add = theme::sbtn(ui, "Add").clicked();
        if add || theme::submitted(ui, &r) {
            let t = st.new_trans.trim();
            if !t.is_empty() {
                let p = if t.starts_with("res://") { t.to_string() } else { format!("res://{}", t.trim_start_matches('/')) };
                if !l.contains(&p) {
                    l.push(p);
                }
                st.new_trans.clear();
                dirty = true;
                theme::focus(ui.ctx(), tid);
            }
        }
        if theme::sbtn(ui, "Browse").clicked() {
            st.pick = Some(PickFor::Trans);
            crate::ui::files::pick_many(
                &crate::ui::files::Asker::of(proj).key("ps_pick2"),
                pick_dialog(proj, &["csv", "po", "mo", "translation"]),
            );
        }
    });
    if dirty {
        st.edit(proj, |t| write_list(t, TRANS_KEY, &l));
    }
    theme::row(ui, |ui| {
        if theme::sbtn(ui, "Make a translation template (.pot)").on_hover_text("Collects every tr(\"...\") in scripts and every label, title, tooltip and placeholder text in scenes into translations/translations.pot, ready to hand to translators").clicked() {
            let (text, count) = super::pot::generate(proj);
            let dir = proj.join("translations");
            let result = std::fs::create_dir_all(&dir).and_then(|_| crate::util::files::save_file(dir.join("translations.pot"), text));
            match result { Ok(()) => st.msg = format!("Wrote translations/translations.pot with {count} text{}", if count == 1 { "" } else { "s" }), Err(e) => st.msg = format!("Could not write the template: {e}") }
        }
    });
    crate::theme::kit::Fold::new("Remaps: swap a file in another language").id_salt("ps_remaps").show(ui, |ui| {
        if let Some(change) = super::projset_more::remaps_ui(ui, &mut st.more, proj) {
            st.edit(proj, |t| change(t));
        }
    });
    theme::section(ui, "Pseudolocalization");
    let t = crate::project::godot::settings_text(proj);
    let key = "internationalization/pseudolocalization/use_pseudolocalization";
    let mut on = pcfg::get(&t, key).as_deref() == Some("true");
    if crate::forge_ui::toggle(
        ui,
        &mut on,
        "Use pseudolocalization",
        "Replaces letters with accented ones to reveal text that is not translated or does not fit",
    ) {
        st.edit(proj, |t| if on { pcfg::set(t, key, "true") } else { pcfg::remove(t, key) });
    }
    info(ui, "More options (expansion ratio, prefix, suffix) are under Advanced, Localization.");
}

fn plugins_ui(ui: &mut egui::Ui, st: &mut ProjSet, proj: &Path) {
    info(ui, "Plugins found in res://addons. Enabled plugins are saved with the game.");
    if st.plugins.is_empty() {
        info(ui, "No plugins in this project");
    }
    let mut flip: Option<usize> = None;
    for (i, p) in st.plugins.iter().enumerate() {
        crate::theme::kit::item_card(ui, "plug", if p.enabled { theme::SUCCESS } else { theme::TEXT_MUTED }, false, false, |ui| {
            theme::row(ui, |ui| {
                let mut on = p.enabled;
                if crate::forge_ui::toggle(ui, &mut on, "", "") {
                    flip = Some(i);
                }
                ui.label(RichText::new(&p.name).font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT));
                if !p.version.is_empty() {
                    crate::theme::kit::chip(ui, &p.version, crate::theme::Tone::Plain);
                }
                crate::ui::tip::titled(
                    crate::theme::kit::chip(
                        ui,
                        if p.enabled { "On" } else { "Off" },
                        if p.enabled { crate::theme::Tone::Moss } else { crate::theme::Tone::Plain },
                    ),
                    if p.enabled { "Switched on" } else { "Switched off" },
                    "Tick the box to change it. It is saved with the game.",
                );
            });
            if !p.desc.is_empty() {
                ui.add(egui::Label::new(RichText::new(&p.desc).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).wrap());
            }
            if !p.author.is_empty() {
                ui.label(RichText::new(format!("by {}", p.author)).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            }
            let report: super::addons::Report = super::addons::report_for(proj, &p.dir);
            let works: Vec<String> = report
                .types
                .iter()
                .map(|t| format!("node type {}", t.name))
                .chain(report.autoloads.iter().map(|a| format!("autoload {}", a.0)))
                .collect();
            if !works.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Works here: {}. Its game scripts run too.", works.join(", ")))
                            .size(crate::theme::text::BODY)
                            .color(crate::theme::SUCCESS),
                    )
                    .wrap(),
                );
            }
            if !report.missing.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Not available in Kiln: {}. Kiln has no full editor for add-on screens.",
                            report.missing.join(", ")
                        ))
                        .size(crate::theme::text::BODY)
                        .color(theme::WARNING),
                    )
                    .wrap(),
                );
            }
        });
    }
    if let Some(i) = flip {
        let path = format!("res://addons/{}/plugin.cfg", st.plugins[i].dir);
        let mut on = read_list(&crate::project::godot::settings_text(proj), PLUGIN_KEY);
        let enabling: bool = !st.plugins[i].enabled;
        let report: super::addons::Report = super::addons::report_for(proj, &st.plugins[i].dir);
        if st.plugins[i].enabled {
            on.retain(|x| *x != path);
        } else {
            on.push(path);
        }
        st.edit(proj, |t| super::addons::apply_autoloads(&write_list(t, PLUGIN_KEY, &on), &report, enabling));
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/projset/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/projset/more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/projset/e2e_keyboard.rs"]
mod e2e_keyboard;
