use super::pcfg;
use super::projset::Sub;
use super::*;
use eframe::egui::RichText;
use std::sync::mpsc;

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Kind {
    Bool,
    Int(Option<(f64, f64)>),
    Float(Option<(f64, f64)>),
    Str,
    Text,
    File(String),
    Dir,
    Image,
    Color,
    Enum(Vec<(i64, String)>),
    EnumStr(Vec<String>),
    V2,
    V2i,
    V3,
    Raw,
}

#[derive(Clone, Debug)]
pub(super) struct Row {
    pub name: String,
    pub label: String,
    pub desc: String,
    pub kind: Kind,
    pub val: String,
    pub def: String,
    pub basic: bool,
}
impl Row {
    fn changed(&self) -> bool {
        !self.def.is_empty() && self.val != self.def
    }
}

const WINDOW_MODES: &[(i64, &str)] = &[(0, "Windowed"), (1, "Minimised"), (2, "Maximised"), (3, "Fullscreen"), (4, "Exclusive fullscreen")];
const FILTERS: &[(i64, &str)] = &[(0, "Nearest"), (1, "Linear"), (2, "Linear mipmap"), (3, "Nearest mipmap")];
const MSAA: &[(i64, &str)] = &[(0, "Disabled"), (1, "2x"), (2, "4x"), (3, "8x")];
const VSYNC: &[(i64, &str)] = &[(0, "Disabled"), (1, "Enabled"), (2, "Adaptive"), (3, "Mailbox")];

fn en(v: &[(i64, &str)]) -> Kind {
    Kind::Enum(v.iter().map(|(a, b)| (*a, b.to_string())).collect())
}
fn es(v: &[&str]) -> Kind {
    Kind::EnumStr(v.iter().map(|s| s.to_string()).collect())
}

fn basic_specs() -> Vec<(&'static str, &'static str, &'static str, Kind, &'static str)> {
    let r = |a: f64, b: f64| Some((a, b));
    vec![
        ("application/config/name", "Name", "The game's title, shown in the window and the launcher", Kind::Str, "\"\""),
        ("application/config/description", "Description", "A short description of the game", Kind::Text, "\"\""),
        ("application/config/version", "Version", "Shown in builds and available to scripts", Kind::Str, "\"\""),
        ("application/config/icon", "Icon", "The picture used for the window and the exported app", Kind::Image, "\"\""),
        ("application/run/main_scene", "Main scene", "The scene that starts when you press Play", Kind::File("tscn,scn".into()), "\"\""),
        ("application/run/max_fps", "Max FPS", "0 means no limit", Kind::Int(r(0.0, 1000.0)), "0"),
        (
            "application/run/low_processor_mode",
            "Low processor mode",
            "Only redraw when something changes. Good for menus and tools",
            Kind::Bool,
            "false",
        ),
        ("application/boot_splash/show_image", "Show splash", "Show a picture while the game loads", Kind::Bool, "true"),
        ("application/boot_splash/image", "Splash image", "The picture shown while the game loads", Kind::Image, "\"\""),
        ("application/boot_splash/fullsize", "Splash full size", "Scale the splash picture to fill the window", Kind::Bool, "false"),
        (
            "application/boot_splash/use_filter",
            "Splash smoothing",
            "Smooth the splash picture when it is scaled. Turn off for pixel art",
            Kind::Bool,
            "true",
        ),
        (
            "application/boot_splash/bg_color",
            "Splash background",
            "The colour behind the splash picture",
            Kind::Color,
            "Color(0.141176, 0.141176, 0.141176, 1)",
        ),
        ("display/window/size/viewport_width", "Window width", "Width of the game area in pixels", Kind::Int(r(1.0, 16384.0)), "1152"),
        ("display/window/size/viewport_height", "Window height", "Height of the game area in pixels", Kind::Int(r(1.0, 16384.0)), "648"),
        ("display/window/size/mode", "Window mode", "How the window opens", en(WINDOW_MODES), "0"),
        ("display/window/size/resizable", "Resizable", "Let the player resize the window", Kind::Bool, "true"),
        ("display/window/size/borderless", "Borderless", "Remove the window frame", Kind::Bool, "false"),
        ("display/window/size/always_on_top", "Always on top", "Keep the window above others", Kind::Bool, "false"),
        (
            "display/window/size/window_width_override",
            "Window width override",
            "Opens the window at this width instead (0 = off)",
            Kind::Int(r(0.0, 16384.0)),
            "0",
        ),
        (
            "display/window/size/window_height_override",
            "Window height override",
            "Opens the window at this height instead (0 = off)",
            Kind::Int(r(0.0, 16384.0)),
            "0",
        ),
        (
            "display/window/stretch/mode",
            "Stretch mode",
            "How the game scales when the window is resized",
            es(&["disabled", "canvas_items", "viewport"]),
            "\"disabled\"",
        ),
        (
            "display/window/stretch/aspect",
            "Stretch aspect",
            "What happens when the window shape differs from the game shape",
            es(&["ignore", "keep", "keep_width", "keep_height", "expand"]),
            "\"keep\"",
        ),
        ("display/window/stretch/scale", "Stretch scale", "Extra zoom on top of stretching", Kind::Float(r(0.5, 8.0)), "1.0"),
        ("display/window/vsync/vsync_mode", "V-Sync", "Match the screen's refresh rate", en(VSYNC), "1"),
        ("display/window/energy_saving/keep_screen_on", "Keep screen on", "Stop the screen saver while the game runs", Kind::Bool, "true"),
        ("physics/common/physics_ticks_per_second", "Physics ticks per second", "How often physics runs", Kind::Int(r(1.0, 1000.0)), "60"),
        (
            "physics/common/max_physics_steps_per_frame",
            "Max physics steps per frame",
            "Caps catch-up work on slow frames",
            Kind::Int(r(1.0, 100.0)),
            "8",
        ),
        ("physics/2d/default_gravity", "2D gravity", "Pixels per second squared", Kind::Float(None), "980.0"),
        ("physics/2d/default_gravity_vector", "2D gravity direction", "Down is (0, 1)", Kind::V2, "Vector2(0, 1)"),
        ("physics/3d/default_gravity", "3D gravity", "Metres per second squared", Kind::Float(None), "9.8"),
        ("physics/3d/default_gravity_vector", "3D gravity direction", "Down is (0, -1, 0)", Kind::V3, "Vector3(0, -1, 0)"),
        (
            "rendering/environment/defaults/default_clear_color",
            "Default clear colour",
            "The colour behind everything",
            Kind::Color,
            "Color(0.3, 0.3, 0.3, 1)",
        ),
        (
            "rendering/renderer/rendering_method",
            "Renderer",
            "Forward+ is the most capable, Compatibility runs everywhere",
            es(&["forward_plus", "mobile", "gl_compatibility"]),
            "\"forward_plus\"",
        ),
        (
            "rendering/textures/canvas_textures/default_texture_filter",
            "Default texture filter",
            "Nearest keeps pixel art sharp",
            en(FILTERS),
            "1",
        ),
        ("rendering/anti_aliasing/quality/msaa_2d", "2D anti-aliasing", "MSAA for 2D", en(MSAA), "0"),
        ("rendering/anti_aliasing/quality/msaa_3d", "3D anti-aliasing", "MSAA for 3D", en(MSAA), "0"),
        ("rendering/2d/snap/snap_2d_transforms_to_pixel", "Snap 2D to pixels", "Reduces shimmer in pixel art", Kind::Bool, "false"),
        (
            "audio/buses/default_bus_layout",
            "Audio bus layout",
            "The mixer layout loaded at start",
            Kind::File("tres".into()),
            "\"res://default_bus_layout.tres\"",
        ),
        ("audio/driver/mix_rate", "Mix rate", "Audio samples per second", Kind::Int(r(8000.0, 192000.0)), "44100"),
        (
            "input_devices/pointing/emulate_touch_from_mouse",
            "Emulate touch from mouse",
            "Mouse clicks act like touches",
            Kind::Bool,
            "false",
        ),
        (
            "input_devices/pointing/emulate_mouse_from_touch",
            "Emulate mouse from touch",
            "Touches act like mouse clicks",
            Kind::Bool,
            "true",
        ),
        ("debug/settings/stdout/print_fps", "Print FPS", "Log the frame rate once a second", Kind::Bool, "false"),
        ("internationalization/locale/fallback", "Fallback language", "Used when a translation is missing", Kind::Str, "\"en\""),
        ("gui/theme/custom", "Custom theme", "A theme resource applied to every UI", Kind::File("tres,theme".into()), "\"\""),
        ("gui/theme/custom_font", "Custom font", "A font used by every UI", Kind::File("ttf,otf,woff,woff2".into()), "\"\""),
    ]
}

fn parse_enum(hs: &str) -> Vec<(i64, String)> {
    let mut next = 0;
    let mut out = vec![];
    for part in hs.split(',') {
        let (label, v) = match part.rsplit_once(':') {
            Some((l, v)) if v.trim().parse::<i64>().is_ok() => (l, v.trim().parse().unwrap()),
            _ => (part, next),
        };
        next = v + 1;
        out.push((v, label.trim().to_string()));
    }
    out
}
fn exts(hs: &str) -> String {
    hs.split(',').map(|e| e.trim().trim_start_matches("*.").to_string()).filter(|e| !e.is_empty()).collect::<Vec<_>>().join(",")
}

fn host_kind(t: i64, k: &str, hs: &str) -> Kind {
    let range = || {
        let p: Vec<f64> = hs.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if p.len() >= 2 { Some((p[0], if hs.contains("or_greater") { 1e9 } else { p[1] })) } else { None }
    };
    match (t, k) {
        (1, _) => Kind::Bool,
        (2, "enum") => Kind::Enum(parse_enum(hs)),
        (4, "enum") | (4, "enum_sugg") => {
            Kind::EnumStr(hs.split(',').map(|s| s.split(':').next().unwrap_or("").trim().to_string()).collect())
        }
        (2, "range") => Kind::Int(range()),
        (3, "range") => Kind::Float(range()),
        (2, _) => Kind::Int(None),
        (3, _) => Kind::Float(None),
        (4, "file") => {
            let e = exts(hs);
            if ["png", "jpg", "jpeg", "webp", "svg", "bmp", "tga"].iter().any(|x| e.split(',').any(|y| y == *x)) {
                Kind::Image
            } else {
                Kind::File(e)
            }
        }
        (4, "dir") => Kind::Dir,
        (4, "multiline") => Kind::Text,
        (4, _) | (21, _) => Kind::Str,
        (5, _) => Kind::V2,
        (6, _) => Kind::V2i,
        (9, _) => Kind::V3,
        (20, _) => Kind::Color,
        _ => Kind::Raw,
    }
}

pub(super) fn pretty(seg: &str) -> String {
    match seg {
        "internationalization" => return "Localization".into(),
        "input_devices" => return "Input devices".into(),
        "gui" => return "GUI".into(),
        "xr" => return "XR".into(),
        "2d" => return "2D".into(),
        "3d" => return "3D".into(),
        _ => {}
    }
    let s = seg.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}
const CAT_ORDER: &[&str] = &[
    "application",
    "display",
    "audio",
    "input_devices",
    "physics",
    "rendering",
    "debug",
    "internationalization",
    "navigation",
    "network",
    "xr",
    "gui",
    "filesystem",
    "memory",
    "threading",
];
fn parts(name: &str) -> (String, String, String) {
    let p: Vec<&str> = name.split('/').collect();
    let sub = if p.len() >= 3 { p[1].to_string() } else { String::new() };
    let group = if p.len() >= 4 { p[2..p.len() - 1].join("/") } else { String::new() };
    (p[0].to_string(), sub, group)
}

/// When the game's settings file was last written.
pub(super) fn settings_written(proj: &Path) -> Option<std::time::SystemTime> {
    crate::util::files::written_at(&crate::project::godot::settings_file(proj))
}

#[derive(Default)]
pub(super) struct PSet {
    pub rows: Vec<Row>,
    pub loaded: bool,
    /// When the settings file was last written, as these rows know it.
    pub seen: Option<std::time::SystemTime>,
    pub host_ready: bool,
    pub host_loaded: bool,
    pub requested: bool,
    pub search: String,
    pub out: Vec<(&'static str, String)>,
    pub rx: Option<mpsc::Receiver<String>>,
    pub restart_needed: bool,
    pub restart: bool,
    pub msg: String,
    editing: Option<String>,
    buf: String,
    pub pick: Option<String>,
    pending: Vec<String>,
}

impl PSet {
    pub(super) fn load(&mut self, proj: &Path) {
        self.seen = settings_written(proj);
        let t = crate::project::godot::settings_text(proj);
        self.rows = basic_specs()
            .into_iter()
            .map(|(n, l, d, k, def)| Row {
                name: n.into(),
                label: l.into(),
                desc: d.into(),
                kind: k,
                val: pcfg::get(&t, n).unwrap_or_else(|| def.to_string()),
                def: def.into(),
                basic: true,
            })
            .collect();
        self.loaded = true;
        self.host_loaded = false;
        self.requested = false;
        self.rx = None;
    }
    /// The rows of every setting the engine has. What the file `text` holds wins: the engine keeps the values it started with.
    fn merge(&mut self, list: &[Value], text: &str) {
        let specs = basic_specs();
        // Read once: the engine has more than a thousand settings.
        let file: std::collections::HashMap<String, String> = pcfg::parse(text).items.into_iter().map(|i| (i.name, i.value)).collect();
        let mut rows = vec![];
        for e in list {
            let name = e["n"].as_str().unwrap_or("").to_string();
            if name.is_empty() {
                continue;
            }
            let kind = host_kind(e["t"].as_i64().unwrap_or(0), e["k"].as_str().unwrap_or(""), e["hs"].as_str().unwrap_or(""));
            let (def_s, v, d) =
                (specs.iter().find(|s| s.0 == name), e["v"].as_str().unwrap_or("").to_string(), e["d"].as_str().unwrap_or("").to_string());
            // A setting the file doesn't hold is at its default, whatever the engine still has.
            let v = file.get(&name).cloned().unwrap_or(if d.is_empty() { v } else { d.clone() });
            rows.push(match def_s {
                Some(s) => Row {
                    name,
                    label: s.1.into(),
                    desc: s.2.into(),
                    kind: s.3.clone(),
                    val: v,
                    def: if d.is_empty() { s.4.into() } else { d },
                    basic: true,
                },
                None => Row {
                    label: name.rsplit('/').next().map(pretty).unwrap_or_default(),
                    name,
                    desc: String::new(),
                    kind,
                    val: v,
                    def: d,
                    basic: false,
                },
            });
        }
        for s in specs {
            if !rows.iter().any(|r| r.name == s.0) {
                if let Some(old) = self.rows.iter().find(|r| r.name == s.0) {
                    rows.push(old.clone());
                }
            }
        }
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        self.rows = rows;
        self.host_loaded = true;
    }
    fn poll(&mut self, proj: &Path) {
        let Some(rx) = &self.rx else { return };
        let Ok(r) = rx.try_recv() else { return };
        self.rx = None;
        let v: Value = serde_json::from_str(&r).unwrap_or(Value::Null);
        match v["settings"].as_array() {
            Some(a) => {
                self.merge(a, &crate::project::godot::settings_text(proj));
            }
            None => self.msg = "The engine could not list its settings".into(),
        }
    }
    pub(super) fn set_val(&mut self, proj: &Path, name: &str, text: &str) {
        let Some(r) = self.rows.iter_mut().find(|r| r.name == name) else { return };
        r.val = text.to_string();
        let remove = !r.def.is_empty() && r.val == r.def;
        self.write(proj, name, if remove { None } else { Some(text) });
    }
    pub(super) fn reset(&mut self, proj: &Path, name: &str) {
        if name == "application/config/icon" {
            if let Some(res) = super::newgame::use_kiln_icon(proj) {
                let quoted: String = format!("\"{res}\"");
                if let Some(r) = self.rows.iter_mut().find(|r| r.name == name) {
                    r.val = quoted.clone();
                }
                self.write(proj, name, Some(&quoted));
                return;
            }
        }
        if let Some(r) = self.rows.iter_mut().find(|r| r.name == name) {
            r.val = r.def.clone();
        }
        self.write(proj, name, None);
    }
    fn write(&mut self, proj: &Path, name: &str, val: Option<&str>) {
        let saved = crate::project::godot::edit_settings(proj, |t| match val {
            Some(v) => pcfg::set(t, name, v),
            None => pcfg::remove(t, name),
        });
        self.seen = settings_written(proj);
        match saved {
            Ok(true) => {
                self.restart_needed = true;
                self.msg.clear();
            }
            Ok(false) => {}
            Err(e) => self.msg = e.to_string(),
        }
    }

    fn text_field(&mut self, ui: &mut egui::Ui, name: &str, cur: &str, width: f32) -> Option<String> {
        let mine = self.editing.as_deref() == Some(name);
        let mut tmp = cur.to_string();
        let resp = if mine {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.buf).desired_width(width))
        } else {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut tmp).desired_width(width))
        };
        if resp.gained_focus() {
            self.editing = Some(name.to_string());
            self.buf = tmp;
        }
        if resp.lost_focus() && mine {
            self.editing = None;
            if self.buf != cur {
                return Some(self.buf.clone());
            }
        }
        None
    }
}

fn to_res(proj: &Path, p: &Path) -> String {
    if p.starts_with(proj) { super::res_path(proj, p) } else { p.display().to_string() }
}

fn preview(ctx: &egui::Context, proj: &Path, res: &str) -> Option<(egui::TextureId, egui::Vec2)> {
    let id = egui::Id::unique(("ps_preview", res));
    if let Some(t) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        return t.map(|h| (h.id(), h.size_vec2()));
    }
    let path = proj.join(res.trim_start_matches("res://"));
    let tex = if res.to_lowercase().ends_with(".svg") {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| crate::util::svg::rasterize(&t, 320, 180))
            .map(|(w, h, px)| crate::ui::texture::upload(ctx, format!("ps:{res}"), [w, h], &px, egui::TextureOptions::LINEAR))
    } else {
        crate::imgfmt::open(&path).ok().map(|im| {
            let im = im.thumbnail(320, 180).to_rgba8();
            crate::ui::texture::upload(
                ctx,
                format!("ps:{res}"),
                [im.width() as usize, im.height() as usize],
                im.as_raw(),
                egui::TextureOptions::LINEAR,
            )
        })
    };
    let out = tex.as_ref().map(|t| (t.id(), t.size_vec2()));
    ctx.data_mut(|d| d.insert_temp(id, tex));
    out
}

enum Ev {
    Val(String, bool),
    Reset,
    Browse,
}

fn editor(st: &mut PSet, ui: &mut egui::Ui, r: &Row, proj: &Path) -> Option<Ev> {
    let mut ev = None;
    match &r.kind {
        Kind::Bool => {
            let mut b = r.val == "true";
            let word = if b { "On" } else { "Off" };
            if crate::forge_ui::toggle(ui, &mut b, word, &r.desc) {
                ev = Some(Ev::Val(b.to_string(), true));
            }
        }
        Kind::Int(range) => {
            let mut x = r.val.parse::<f64>().unwrap_or(0.0) as i64;
            let mut d = crate::theme::kit::DragValue::new(&mut x);
            if let Some((a, b)) = range {
                d = d.range(*a as i64..=*b as i64);
            }
            if ui.add(d).changed() {
                ev = Some(Ev::Val(x.to_string(), false));
            }
        }
        Kind::Float(range) => {
            let mut x = r.val.parse::<f64>().unwrap_or(0.0);
            let mut d = crate::theme::kit::DragValue::new(&mut x)
                .max_decimals(4)
                .speed(range.map(|(a, b)| ((b - a) / 400.0).clamp(0.001, 1.0)).unwrap_or(0.1));
            if let Some((a, b)) = range {
                d = d.range(*a..=*b);
            }
            if ui.add(d).changed() {
                ev = Some(Ev::Val(pcfg::fnum(x), false));
            }
        }
        Kind::Enum(opts) => {
            let cur: i64 = r.val.parse().unwrap_or(0);
            let label = opts.iter().find(|o| o.0 == cur).map(|o| o.1.clone()).unwrap_or_else(|| r.val.clone());
            crate::theme::kit::ComboBox::from_id_salt(("psen", &r.name)).selected_text(label).show_ui(ui, |ui| {
                for (v, l) in opts {
                    if crate::theme::kit::selectable_label(ui, *v == cur, l).clicked() {
                        ev = Some(Ev::Val(v.to_string(), true));
                    }
                }
            });
        }
        Kind::EnumStr(opts) => {
            let cur = pcfg::unquote(&r.val);
            crate::theme::kit::ComboBox::from_id_salt(("psen", &r.name)).selected_text(cur.clone()).show_ui(ui, |ui| {
                for o in opts {
                    if crate::theme::kit::selectable_label(ui, *o == cur, o).clicked() {
                        ev = Some(Ev::Val(pcfg::quote(o), true));
                    }
                }
            });
        }
        Kind::Color => {
            let mut c = pcfg::color_parse(&r.val);
            if crate::ui::colour::button(ui, &mut c).changed() {
                ev = Some(Ev::Val(pcfg::color_fmt(c), false));
            }
        }
        Kind::V2 | Kind::V2i | Kind::V3 => {
            let (ty, n, int) = match r.kind {
                Kind::V2 => ("Vector2", 2, false),
                Kind::V2i => ("Vector2i", 2, true),
                _ => ("Vector3", 3, false),
            };
            let mut v = pcfg::nums(&r.val);
            v.resize(n, 0.0);
            let mut ch = false;
            for x in v.iter_mut() {
                ch |= if int {
                    let mut i = *x as i64;
                    let c = ui.add(crate::theme::kit::DragValue::new(&mut i)).changed();
                    *x = i as f64;
                    c
                } else {
                    ui.add(crate::theme::kit::DragValue::new(x).max_decimals(4).speed(0.05)).changed()
                };
            }
            if ch {
                ev = Some(Ev::Val(pcfg::vec_fmt(ty, &v, int), false));
            }
        }
        Kind::Str | Kind::Text | Kind::Raw | Kind::File(_) | Kind::Dir | Kind::Image => {
            let quoted = !matches!(r.kind, Kind::Raw);
            let cur = if quoted { pcfg::unquote(&r.val) } else { r.val.clone() };
            // Room is left for Browse, Clear and Reset.
            let width = (ui.available_width() - 180.0).clamp(120.0, 260.0);
            if let Some(t) = st.text_field(ui, &r.name, &cur, width) {
                ev = Some(Ev::Val(if quoted { pcfg::quote(&t) } else { t }, true));
            }
            if matches!(r.kind, Kind::File(_) | Kind::Dir | Kind::Image) {
                if theme::sbtn(ui, "Browse").clicked() {
                    ev = Some(Ev::Browse);
                }
                if !cur.is_empty() && theme::sbtn(ui, "Clear").clicked() {
                    ev = Some(Ev::Val("\"\"".into(), true));
                }
            }
        }
    }
    if matches!(r.kind, Kind::Image) {
        let cur = pcfg::unquote(&r.val);
        if let Some((tex, sz)) = (!cur.is_empty()).then(|| preview(ui.ctx(), proj, &cur)).flatten() {
            let k = (160.0 / sz.x).min(90.0 / sz.y).min(1.0);
            ui.image((tex, sz * k));
        }
    }
    ev
}

fn dialog(proj: &Path, kind: &Kind) -> impl FnOnce() -> crate::ui::files::Dialog + Send + 'static {
    let (dir, kind, proj) = (proj.to_path_buf(), kind.clone(), proj.to_path_buf());
    move || {
        let d = crate::ui::files::Dialog::new().set_directory(&proj);
        let _ = &dir;
        match kind {
            Kind::Image => d.add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "svg", "bmp", "tga"]),
            Kind::File(e) if !e.is_empty() => {
                let v: Vec<&str> = e.split(',').collect();
                d.add_filter("Files", &v)
            }
            _ => d,
        }
    }
}

/// Which page of Game settings a common setting is on.
pub(super) fn page_of(name: &str) -> Sub {
    match name {
        "application/run/max_fps" => Sub::Graphics,
        "application/run/low_processor_mode" => Sub::Window,
        n if n.starts_with("internationalization/") => Sub::Languages,
        n if n.starts_with("display/") => Sub::Window,
        n if n.starts_with("input_devices/") => Sub::Controls,
        n if n.starts_with("rendering/") || n.starts_with("gui/") => Sub::Graphics,
        n if n.starts_with("audio/") => Sub::Sound,
        _ => Sub::Game,
    }
}

/// The card a common setting is under on its page.
fn heading_of(name: &str) -> &'static str {
    match name {
        "application/run/max_fps" => "Drawing",
        "application/run/low_processor_mode" => "Display",
        n if n.starts_with("application/boot_splash/") => "Splash screen",
        n if n.starts_with("application/") => "The game",
        n if n.starts_with("physics/") => "Physics",
        n if n.starts_with("debug/") => "Debugging",
        n if n.starts_with("display/window/size/") => "Window",
        n if n.starts_with("display/window/stretch/") => "Scaling",
        n if n.starts_with("display/") => "Display",
        n if n.starts_with("input_devices/") => "Touch and mouse",
        n if n.starts_with("rendering/") => "Drawing",
        n if n.starts_with("gui/") => "Your game's interface",
        n if n.starts_with("audio/") => "Sound",
        _ => "Language",
    }
}

fn add_to(groups: &mut Vec<(String, Vec<usize>)>, head: String, row: usize) {
    match groups.iter_mut().find(|g| g.0 == head) {
        Some(g) => g.1.push(row),
        None => groups.push((head, vec![row])),
    }
}

/// An engine setting's group under its category, as a card title.
fn engine_heading(name: &str) -> String {
    let (_, s, g) = parts(name);
    let head = std::iter::once(s.as_str()).chain(g.split('/')).filter(|x| !x.is_empty()).map(pretty).collect::<Vec<_>>().join(" / ");
    if head.is_empty() { "General".into() } else { head }
}

/// Reads the file and the engine's answers, and takes a picked file. Call once a frame, before drawing rows.
pub(super) fn tick(ui: &mut egui::Ui, st: &mut PSet, proj: &Path) {
    if !st.loaded {
        st.load(proj);
    }
    if st.host_ready && !st.requested {
        st.requested = true;
        st.out.push(("settings_list", "[]".into()));
    }
    st.poll(proj);
    if st.rx.is_some() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    if let Some(n) = st.pick.clone() {
        if let Some(mut v) = crate::ui::files::take_many(&crate::ui::files::Asker::of(proj).key("ps_pick")) {
            st.pick = None;
            if let Some(p) = v.pop() {
                let r = to_res(proj, &p);
                st.set_val(proj, &n, &pcfg::quote(&r));
            }
        }
    }
}

/// One setting: its name and what it does at the left, its control in the shared value column.
fn row(ui: &mut egui::Ui, st: &mut PSet, proj: &Path, i: usize) {
    let r = st.rows[i].clone();
    // A setting the engine listed has no description, so its key stands there.
    let about = if r.basic { r.desc.as_str() } else { r.name.as_str() };
    let mut ev = None;
    crate::theme::kit::PropRow::new(&r.label).about(about).help(&r.name).changed(r.changed()).show(ui, |ui| {
        ev = editor(st, ui, &r, proj);
        if r.changed() && theme::sbtn(ui, "Reset").on_hover_text(format!("Back to {}", r.def)).clicked() {
            ev = Some(Ev::Reset);
        }
    });
    match ev {
        Some(Ev::Val(v, now)) => {
            st.rows[i].val = v.clone();
            if now {
                st.set_val(proj, &r.name, &v);
            } else if !st.pending.contains(&r.name) {
                st.pending.push(r.name.clone());
            }
        }
        Some(Ev::Reset) => st.reset(proj, &r.name),
        Some(Ev::Browse) => {
            st.pick = Some(r.name.clone());
            crate::ui::files::pick_many(&crate::ui::files::Asker::of(proj).key("ps_pick"), dialog(proj, &r.kind));
        }
        None => {}
    }
}

fn cards(ui: &mut egui::Ui, st: &mut PSet, proj: &Path, groups: Vec<(String, Vec<usize>)>) {
    for (head, idxs) in groups {
        crate::theme::kit::section_card(ui, &head, "", "sliders", |ui| {
            for i in idxs {
                row(ui, st, proj, i);
            }
        });
    }
    // A dragged value is written when it is let go.
    if !st.pending.is_empty() && !ui.input(|i| i.pointer.any_down()) {
        for n in std::mem::take(&mut st.pending) {
            let v = st.rows.iter().find(|r| r.name == n).map(|r| r.val.clone()).unwrap_or_default();
            st.set_val(proj, &n, &v);
        }
    }
}

/// The common settings of one page.
pub(super) fn page(ui: &mut egui::Ui, st: &mut PSet, proj: &Path, page: Sub) {
    let mut groups = vec![];
    for spec in basic_specs().iter().filter(|s| page_of(s.0) == page) {
        if let Some(i) = st.rows.iter().position(|r| r.name == spec.0) {
            add_to(&mut groups, heading_of(spec.0).into(), i);
        }
    }
    cards(ui, st, proj, groups);
}

fn engine_note(ui: &mut egui::Ui, st: &PSet) {
    if st.host_loaded {
        return;
    }
    let text = if st.host_ready {
        "Asking the engine for every setting…"
    } else {
        "Start the engine to see every setting. Showing the common ones."
    };
    ui.label(RichText::new(text).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
}

/// Every setting the engine has, a fold for each of its categories.
pub(super) fn advanced(ui: &mut egui::Ui, st: &mut PSet, proj: &Path) {
    engine_note(ui, st);
    let mut cats: Vec<String> = vec![];
    for r in &st.rows {
        let c = parts(&r.name).0;
        if !cats.contains(&c) {
            cats.push(c);
        }
    }
    cats.sort_by_key(|c| (CAT_ORDER.iter().position(|o| o == c).unwrap_or(CAT_ORDER.len()), c.clone()));
    for c in cats {
        crate::theme::kit::Fold::new(pretty(&c)).id_salt(("ps_cat", &c)).show(ui, |ui| {
            let mut groups = vec![];
            for (i, r) in st.rows.iter().enumerate().filter(|(_, r)| parts(&r.name).0 == c) {
                add_to(&mut groups, engine_heading(&r.name), i);
            }
            cards(ui, st, proj, groups);
        });
    }
}

/// Every setting whose name, description or key holds `q`. False when none does.
pub(super) fn matching(ui: &mut egui::Ui, st: &mut PSet, proj: &Path, q: &str) -> bool {
    let q = q.to_lowercase();
    let mut groups = vec![];
    for (i, r) in st.rows.iter().enumerate() {
        if [&r.name, &r.label, &r.desc].iter().any(|t| t.to_lowercase().contains(&q)) {
            let head = if r.basic {
                page_of(&r.name).name().to_string()
            } else {
                format!("{}: {}", pretty(&parts(&r.name).0), engine_heading(&r.name))
            };
            add_to(&mut groups, head, i);
        }
    }
    let any = !groups.is_empty();
    engine_note(ui, st);
    cards(ui, st, proj, groups);
    any
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/psettings/tests.rs"]
mod tests;
