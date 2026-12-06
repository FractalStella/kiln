pub mod table;
use eframe::egui;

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
fn table(classes: &[&str]) -> Vec<&'static P> {
    table::GODOT.iter().filter(|p| classes.contains(&p.class)).collect()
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
    let mut l = table(classes);
    l.sort_by_key(|p| !p.name.ends_with("_mode"));
    l.into_iter().filter_map(|p| o.get(&key(p)).map(|v| format!("{} = {}\n", p.name, godot_value(p, v)))).collect()
}
pub fn get(o: &Opts, class: &str, name: &str, fallback: f32) -> f32 {
    o.get(&format!("{class}.{name}")).map_or(fallback, |v| v[0])
}
pub fn props_ui(ui: &mut egui::Ui, classes: &[&str], o: &mut Opts, salt: &str) -> bool {
    let mut ch = false;
    let list = table(classes);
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
    pub class: &'static str,
    pub name: &'static str,
    pub kind: LK,
}
pub type Links = std::collections::BTreeMap<String, String>;
pub const LINKS: &[L] = &[
    L { class: "Environment", name: "adjustment_color_correction", kind: LK::Tex },
    L { class: "Environment", name: "glow_map", kind: LK::Tex },
    L { class: "ProceduralSkyMaterial", name: "sky_cover", kind: LK::Tex },
    L { class: "PhysicalSkyMaterial", name: "night_sky", kind: LK::Tex },
    L { class: "PanoramaSkyMaterial", name: "panorama", kind: LK::Tex },
    L { class: "Light3D", name: "light_projector", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "anisotropy_flowmap", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "ao_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "backlight_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "bent_normal_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "clearcoat_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "detail_albedo", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "detail_mask", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "detail_normal", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "emission_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "heightmap_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "metallic_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "normal_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "orm_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "refraction_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "rim_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "roughness_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "subsurf_scatter_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "subsurf_scatter_transmittance_texture", kind: LK::Tex },
    L { class: "BaseMaterial3D", name: "next_pass", kind: LK::Path("Material") },
    L { class: "GeometryInstance3D", name: "material_override", kind: LK::Path("Material") },
    L { class: "GeometryInstance3D", name: "material_overlay", kind: LK::Path("Material") },
    L { class: "GeometryInstance3D", name: "custom_aabb", kind: LK::Literal("AABB(0, 0, 0, 1, 1, 1)") },
    L { class: "Camera3D", name: "environment", kind: LK::Path("Environment") },
    L { class: "Camera3D", name: "attributes", kind: LK::Path("CameraAttributes") },
    L { class: "Camera3D", name: "compositor", kind: LK::Path("Compositor") },
    L { class: "Camera3D", name: "frustum_offset", kind: LK::Literal("Vector2(0, 0)") },
    L { class: "WorldEnvironment", name: "compositor", kind: LK::Path("Compositor") },
    L { class: "FogMaterial", name: "density_texture", kind: LK::Path("Texture3D") },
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
    for l in LINKS.iter().filter(|l| classes.contains(&l.class)) {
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
pub fn links_ui(ui: &mut egui::Ui, classes: &[&str], links: &mut Links, shared: &crate::tabs::Shared, salt: &str) -> bool {
    let mut ch = false;
    let names: Vec<(u32, String)> = shared.textures.iter().map(|t| (t.id, t.name.clone())).collect();
    for l in LINKS.iter().filter(|l| classes.contains(&l.class)) {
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
