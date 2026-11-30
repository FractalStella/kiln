pub mod godot_table;
pub mod shader;
pub mod unity_table;
use eframe::egui;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum T {
    Float,
    Int,
    Bool,
    Enum,
    Color,
    Vec3,
}
pub struct P {
    pub class: &'static str,
    pub name: &'static str,
    pub ty: T,
    pub def: [f32; 4],
    pub labels: &'static [(&'static str, i32)],
}
pub type Opts = std::collections::BTreeMap<String, [f32; 4]>;
pub fn key(p: &P) -> String {
    format!("{}.{}", p.class, p.name)
}
fn table(classes: &[&str], godot: bool) -> Vec<&'static P> {
    let t: &'static [P] = if godot { godot_table::GODOT } else { unity_table::UNITY };
    t.iter().filter(|p| classes.contains(&p.class)).collect()
}
fn fnum(v: f32) -> String {
    let s = format!("{}", (v * 100000.0).round() / 100000.0);
    s
}
fn godot_value(p: &P, v: &[f32; 4]) -> String {
    match p.ty {
        T::Float => fnum(v[0]),
        T::Int | T::Enum => format!("{}", v[0] as i64),
        T::Bool => (v[0] > 0.5).to_string(),
        T::Color => format!("Color({}, {}, {}, {})", fnum(v[0]), fnum(v[1]), fnum(v[2]), fnum(v[3])),
        T::Vec3 => format!("Vector3({}, {}, {})", fnum(v[0]), fnum(v[1]), fnum(v[2])),
    }
}
pub fn godot_lines(classes: &[&str], o: &Opts) -> String {
    let mut l = table(classes, true);
    l.sort_by_key(|p| !p.name.ends_with("_mode"));
    l.into_iter().filter_map(|p| o.get(&key(p)).map(|v| format!("{} = {}\n", p.name, godot_value(p, v)))).collect()
}
pub fn unity_props(classes: &[&str], o: &Opts) -> Vec<Value> {
    table(classes, false)
        .into_iter()
        .filter_map(|p| {
            o.get(&key(p)).map(|v| {
                let (ty, val): (&str, Vec<f32>) = match p.ty {
                    T::Float => ("float", vec![v[0]]),
                    T::Int | T::Enum => ("int", vec![v[0]]),
                    T::Bool => ("bool", vec![v[0]]),
                    T::Color => ("color", v.to_vec()),
                    T::Vec3 => ("vector", v[..3].to_vec()),
                };
                json!({"target": p.class, "name": p.name, "type": ty, "v": val})
            })
        })
        .collect()
}
pub fn get(o: &Opts, class: &str, name: &str, fallback: f32) -> f32 {
    o.get(&format!("{class}.{name}")).map_or(fallback, |v| v[0])
}
pub fn props_ui(ui: &mut egui::Ui, classes: &[&str], o: &mut Opts, salt: &str) -> bool {
    let (godot, mut ch) = (!is_unity(), false);
    let list = table(classes, godot);
    let mut groups: Vec<(String, Vec<&P>)> = vec![];
    for p in list {
        let g = if p.class == "Environment" || p.class == "BaseMaterial3D" {
            let w = p.name.split(['_', '/']).next().unwrap_or(p.name);
            format!("{w}")
        } else {
            p.class.trim_end_matches("3D").to_string()
        };
        match groups.iter_mut().find(|x| x.0 == g) {
            Some(x) => x.1.push(p),
            None => groups.push((g, vec![p])),
        }
    }
    for (g, ps) in groups {
        let n = ps.iter().filter(|p| o.contains_key(&key(p))).count();
        let title = if n > 0 { format!("{g} ({n})") } else { g.clone() };
        egui::CollapsingHeader::new(title).id_salt((salt, g)).show(ui, |ui| {
            for p in ps {
                let k = key(p);
                let mut v = o.get(&k).copied().unwrap_or(p.def);
                let was = v;
                ui.horizontal_wrapped(|ui| {
                    ui.label(p.name.replace('_', " "));
                    match p.ty {
                        T::Float => {
                            ui.add(crate::theme::drag_value(&mut v[0]).speed(0.01).max_decimals(4));
                        }
                        T::Int => {
                            let mut i = v[0] as i64;
                            ui.add(crate::theme::drag_value(&mut i));
                            v[0] = i as f32;
                        }
                        T::Bool => {
                            let mut b = v[0] > 0.5;
                            ui.checkbox(&mut b, "");
                            v[0] = b as u8 as f32;
                        }
                        T::Enum => {
                            let cur = p.labels.iter().find(|l| l.1 == v[0] as i32).map_or("?", |l| l.0);
                            egui::ComboBox::from_id_salt((salt, p.class, p.name)).selected_text(cur).show_ui(ui, |ui| {
                                for (l, x) in p.labels {
                                    if ui.selectable_label(v[0] as i32 == *x, *l).clicked() {
                                        v[0] = *x as f32;
                                    }
                                }
                            });
                        }
                        T::Color => {
                            crate::theme::color_rgba(ui, &mut v);
                        }
                        T::Vec3 => {
                            for x in v.iter_mut().take(3) {
                                ui.add(crate::theme::drag_value(x).speed(0.01).max_decimals(3));
                            }
                        }
                    }
                    if o.contains_key(&k) && crate::theme::icon_btn(ui, "close", "").on_hover_text("Back to the default").clicked() {
                        v = p.def;
                    }
                });
                if v != was {
                    ch = true;
                    if v == p.def {
                        o.remove(&k);
                    } else {
                        o.insert(k, v);
                    }
                }
            }
        });
    }
    ch
}
#[derive(Clone, Copy, PartialEq)]
pub enum LK {
    Tex,
    Path(&'static str),
    Literal(&'static str),
}
pub struct L {
    pub godot: bool,
    pub class: &'static str,
    pub name: &'static str,
    pub kind: LK,
}
pub type Links = std::collections::BTreeMap<String, String>;
pub const LINKS: &[L] = &[
    L { godot: true, class: "Environment", name: "adjustment_color_correction", kind: LK::Tex },
    L { godot: true, class: "Environment", name: "glow_map", kind: LK::Tex },
    L { godot: true, class: "ProceduralSkyMaterial", name: "sky_cover", kind: LK::Tex },
    L { godot: true, class: "PhysicalSkyMaterial", name: "night_sky", kind: LK::Tex },
    L { godot: true, class: "PanoramaSkyMaterial", name: "panorama", kind: LK::Tex },
    L { godot: true, class: "Light3D", name: "light_projector", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "anisotropy_flowmap", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "ao_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "backlight_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "bent_normal_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "clearcoat_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "detail_albedo", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "detail_mask", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "detail_normal", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "emission_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "heightmap_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "metallic_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "normal_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "orm_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "refraction_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "rim_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "roughness_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "subsurf_scatter_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "subsurf_scatter_transmittance_texture", kind: LK::Tex },
    L { godot: true, class: "BaseMaterial3D", name: "next_pass", kind: LK::Path("Material") },
    L { godot: true, class: "GeometryInstance3D", name: "material_override", kind: LK::Path("Material") },
    L { godot: true, class: "GeometryInstance3D", name: "material_overlay", kind: LK::Path("Material") },
    L { godot: true, class: "GeometryInstance3D", name: "custom_aabb", kind: LK::Literal("AABB(0, 0, 0, 1, 1, 1)") },
    L { godot: true, class: "Camera3D", name: "environment", kind: LK::Path("Environment") },
    L { godot: true, class: "Camera3D", name: "attributes", kind: LK::Path("CameraAttributes") },
    L { godot: true, class: "Camera3D", name: "compositor", kind: LK::Path("Compositor") },
    L { godot: true, class: "Camera3D", name: "frustum_offset", kind: LK::Literal("Vector2(0, 0)") },
    L { godot: true, class: "WorldEnvironment", name: "compositor", kind: LK::Path("Compositor") },
    L { godot: true, class: "FogMaterial", name: "density_texture", kind: LK::Path("Texture3D") },
    L { godot: false, class: "Material", name: "_BumpMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_MetallicGlossMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_SpecGlossMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_OcclusionMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_EmissionMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_ParallaxMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_DetailMask", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_DetailAlbedoMap", kind: LK::Tex },
    L { godot: false, class: "Material", name: "_DetailNormalMap", kind: LK::Tex },
    L { godot: false, class: "Light", name: "cookie", kind: LK::Tex },
    L { godot: false, class: "Bloom", name: "dirtTexture", kind: LK::Tex },
    L { godot: false, class: "ColorLookup", name: "texture", kind: LK::Tex },
    L { godot: false, class: "PanoramaSkyMaterial", name: "panorama", kind: LK::Tex },
];
pub fn link_key(l: &L) -> String {
    format!("{}.{}", l.class, l.name)
}
fn tex_file(v: &str, shared: &crate::tabs::Shared, files: &mut Vec<(String, Vec<u8>)>) -> Option<String> {
    let t = shared.texture(v.parse().ok()?)?;
    let p = format!("textures/{}.png", crate::tabs::build::glb::slug(&t.name));
    if !files.iter().any(|f| f.0 == p) {
        files.push((p.clone(), crate::tabs::library::export::png_bytes(t.w, t.h, &t.rgba)));
    }
    Some(p)
}
pub fn godot_links(
    classes: &[&str],
    links: &Links,
    shared: &crate::tabs::Shared,
    res: &str,
    files: &mut Vec<(String, Vec<u8>)>,
    ext: &mut Vec<String>,
) -> String {
    let mut out = String::new();
    for l in LINKS.iter().filter(|l| l.godot && classes.contains(&l.class)) {
        let Some(v) = links.get(&link_key(l)) else { continue };
        if v.is_empty() {
            continue;
        }
        let id = format!("kl{}_{}", ext.len(), l.name);
        match l.kind {
            LK::Literal(_) => out += &format!("{} = {v}\n", l.name),
            LK::Path(ty) => {
                ext.push(format!("[ext_resource type=\"{ty}\" path=\"{v}\" id=\"{id}\"]"));
                out += &format!("{} = ExtResource(\"{id}\")\n", l.name);
            }
            LK::Tex => {
                let path = if v.starts_with("res://") {
                    v.clone()
                } else {
                    let Some(p) = tex_file(v, shared, files) else { continue };
                    format!("{res}/{p}")
                };
                ext.push(format!("[ext_resource type=\"Texture2D\" path=\"{path}\" id=\"{id}\"]"));
                out += &format!("{} = ExtResource(\"{id}\")\n", l.name);
            }
        }
    }
    out
}
pub fn with_ext(text: String, ext: &[String]) -> String {
    if ext.is_empty() {
        return text;
    }
    match text.find("\n\n") {
        Some(i) => format!("{}\n\n{}{}", &text[..i], ext.join("\n"), &text[i..]),
        None => text,
    }
}
pub fn unity_links(classes: &[&str], links: &Links, shared: &crate::tabs::Shared, files: &mut Vec<(String, Vec<u8>)>) -> Vec<Value> {
    LINKS
        .iter()
        .filter(|l| !l.godot && classes.contains(&l.class))
        .filter_map(|l| {
            let v = links.get(&link_key(l))?;
            let p = tex_file(v, shared, files)?;
            Some(json!({"target": l.class, "name": l.name, "type": "tex", "path": p, "v": []}))
        })
        .collect()
}
pub fn links_ui(ui: &mut egui::Ui, classes: &[&str], links: &mut Links, shared: &crate::tabs::Shared, salt: &str) -> bool {
    let (godot, mut ch) = (!is_unity(), false);
    let names: Vec<(u32, String)> = shared.textures.iter().map(|t| (t.id, t.name.clone())).collect();
    for l in LINKS.iter().filter(|l| l.godot == godot && classes.contains(&l.class)) {
        let k = link_key(l);
        ui.horizontal_wrapped(|ui| {
            ui.label(l.name.trim_start_matches('_').replace('_', " "));
            match l.kind {
                LK::Tex => {
                    let cur = links.get(&k).cloned().unwrap_or_default();
                    let shown = names.iter().find(|n| n.0.to_string() == cur).map_or("none", |n| n.1.as_str());
                    egui::ComboBox::from_id_salt((salt, l.class, l.name)).selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(cur.is_empty(), "none").clicked() {
                            links.remove(&k);
                            ch = true;
                        }
                        for (id, n) in &names {
                            if ui.selectable_label(cur == id.to_string(), n).clicked() {
                                links.insert(k.clone(), id.to_string());
                                ch = true;
                            }
                        }
                    });
                }
                LK::Path(_) | LK::Literal(_) => {
                    let hint = match l.kind {
                        LK::Literal(h) => h,
                        _ => "res://…",
                    };
                    let mut v = links.get(&k).cloned().unwrap_or_default();
                    if ui.add(egui::TextEdit::singleline(&mut v).hint_text(hint).desired_width(150.0)).changed() {
                        if v.is_empty() {
                            links.remove(&k);
                        } else {
                            links.insert(k.clone(), v);
                        }
                        ch = true;
                    }
                }
            }
        });
    }
    ch
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Godot,
    Unity(Pipeline),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pipeline {
    Urp,
    Builtin,
}
impl Pipeline {
    pub fn label(self) -> &'static str {
        match self {
            Pipeline::Urp => "URP",
            Pipeline::Builtin => "Built-in",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Pipeline::Urp => "urp",
            Pipeline::Builtin => "builtin",
        }
    }
}
static ENGINE: AtomicU8 = AtomicU8::new(0);
pub fn set_engine(code: u8) {
    ENGINE.store(code.min(2), Ordering::Relaxed);
}
pub fn engine() -> Engine {
    match ENGINE.load(Ordering::Relaxed) {
        1 => Engine::Unity(Pipeline::Urp),
        2 => Engine::Unity(Pipeline::Builtin),
        _ => Engine::Godot,
    }
}
pub fn pipeline() -> Option<Pipeline> {
    match engine() {
        Engine::Unity(p) => Some(p),
        Engine::Godot => None,
    }
}
pub fn is_unity() -> bool {
    pipeline().is_some()
}
pub fn name() -> &'static str {
    if is_unity() { "Unity" } else { "Forge" }
}

pub const PACKAGE: &[(&str, &str)] = &[
    ("Editor/KilnBuilder.cs", include_str!("pkg/KilnBuilder.cs")),
    ("Runtime/KilnClipSounds.cs", include_str!("pkg/KilnClipSounds.cs")),
    ("Runtime/KilnEnvironment.cs", include_str!("pkg/KilnEnvironment.cs")),
    ("Runtime/KilnFogVolume.cs", include_str!("pkg/KilnFogVolume.cs")),
    ("Runtime/KilnScreenFx.cs", include_str!("pkg/KilnScreenFx.cs")),
    ("Runtime/KilnDialogue.cs", include_str!("pkg/KilnDialogue.cs")),
    ("Runtime/KilnEntity.cs", include_str!("pkg/KilnEntity.cs")),
    ("Runtime/KilnDialogueBox.cs", include_str!("pkg/KilnDialogueBox.cs")),
    ("Shaders/KilnSky.shader", include_str!("pkg/KilnSky.shader")),
    ("Shaders/KilnFogVolume.shader", include_str!("pkg/KilnFogVolume.shader")),
];
pub fn project_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().find(|a| a.join("Assets").is_dir() && a.join("ProjectSettings").is_dir()).map(Path::to_path_buf)
}
pub fn package_files(prefix: &str) -> Vec<(String, Vec<u8>)> {
    PACKAGE.iter().map(|(p, s)| (format!("{prefix}{p}"), s.as_bytes().to_vec())).collect()
}
pub fn install_package(dir: &Path) -> std::io::Result<Option<String>> {
    let (kiln, note) = match project_root(dir) {
        Some(r) => {
            let note =
                (!dir.starts_with(r.join("Assets"))).then(|| "Export into the project's Assets folder so Unity imports it".to_string());
            (r.join("Assets/Kiln"), note)
        }
        None => (dir.join("Kiln"), Some("Not inside a Unity project: copy this folder into Assets".to_string())),
    };
    for (p, s) in PACKAGE {
        let f = kiln.join(p);
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        if std::fs::read(&f).map_or(true, |o| o != s.as_bytes()) {
            std::fs::write(f, s)?;
        }
    }
    Ok(note)
}
pub fn write_export(dir: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<String> {
    for (n, b) in files {
        let p = dir.join(n);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(p, b)?;
    }
    let note = install_package(dir)?;
    Ok(match note {
        Some(n) => format!("Wrote {} files to {}. {n}", files.len(), dir.display()),
        None => format!("Wrote {} files to {}", files.len(), dir.display()),
    })
}
pub fn to_unity_pos(p: glam::Vec3) -> [f32; 3] {
    [-p.x, p.y, p.z]
}
pub fn to_unity_rot(q: glam::Quat) -> [f32; 4] {
    [q.x, -q.y, -q.z, q.w]
}
pub fn clip_events(table: Option<&Value>, clips: &[(String, bool)]) -> Value {
    json!(clips.iter().map(|(n, looping)| json!({"name": n, "loop": looping, "events": table.and_then(|t| t["clips"].get(n).or_else(|| t["clips"].get(format!("{n}-loop")))).cloned().unwrap_or(json!([]))})).collect::<Vec<_>>())
}
