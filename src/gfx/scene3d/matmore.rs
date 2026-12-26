use super::*;
use anyhow::Context as _;
use serde::{Deserialize, Serialize};

fn half() -> f32 {
    0.5
}
fn glass() -> f32 {
    1.5
}
fn white() -> [f32; 3] {
    [1.0; 3]
}
fn coat_rough() -> f32 {
    0.03
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coat {
    #[serde(default)]
    pub clearcoat: f32,
    #[serde(default = "coat_rough")]
    pub clearcoat_rough: f32,
    #[serde(default)]
    pub transmission: f32,
    #[serde(default = "glass")]
    pub ior: f32,
    #[serde(default = "half")]
    pub specular: f32,
    #[serde(default = "white")]
    pub specular_tint: [f32; 3],
    #[serde(default)]
    pub height_scale: f32,
}
impl Default for Coat {
    fn default() -> Self {
        Coat {
            clearcoat: 0.0,
            clearcoat_rough: 0.03,
            transmission: 0.0,
            ior: 1.5,
            specular: 0.5,
            specular_tint: [1.0; 3],
            height_scale: 0.0,
        }
    }
}
impl Coat {
    pub fn plain(&self) -> bool {
        *self == Coat::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapKind {
    Roughness,
    Metal,
    Occlusion,
    Height,
}
impl MapKind {
    pub const ALL: [MapKind; 4] = [MapKind::Roughness, MapKind::Metal, MapKind::Occlusion, MapKind::Height];
    pub fn label(self) -> &'static str {
        match self {
            MapKind::Roughness => "Roughness map",
            MapKind::Metal => "Metal map",
            MapKind::Occlusion => "Occlusion map",
            MapKind::Height => "Height map",
        }
    }
    pub fn links(self) -> [&'static str; 2] {
        match self {
            MapKind::Roughness => ["BaseMaterial3D.roughness_texture", "Material._SpecGlossMap"],
            MapKind::Metal => ["BaseMaterial3D.metallic_texture", "Material._MetallicGlossMap"],
            MapKind::Occlusion => ["BaseMaterial3D.ao_texture", "Material._OcclusionMap"],
            MapKind::Height => ["BaseMaterial3D.heightmap_texture", "Material._ParallaxMap"],
        }
    }
    fn switch(self) -> Option<&'static str> {
        match self {
            MapKind::Occlusion => Some("BaseMaterial3D.ao_enabled"),
            MapKind::Height => Some("BaseMaterial3D.heightmap_enabled"),
            _ => None,
        }
    }
}

impl Material {
    pub fn map(&self, kind: MapKind) -> Option<u32> {
        kind.links().iter().find_map(|k| self.links.get(*k)?.parse().ok())
    }
    pub fn set_map(&mut self, kind: MapKind, texture: Option<u32>) {
        for k in kind.links() {
            match texture {
                Some(t) => {
                    self.links.insert(k.to_string(), t.to_string());
                }
                None => {
                    self.links.remove(k);
                }
            }
        }
        if let Some(switch) = kind.switch() {
            if texture.is_some() {
                self.engine.insert(switch.into(), [1.0, 0.0, 0.0, 0.0]);
            } else {
                self.engine.remove(switch);
            }
        }
        if texture.is_some() {
            match kind {
                MapKind::Roughness => self.roughness = 1.0,
                MapKind::Metal => self.metallic = 1.0,
                MapKind::Height => {
                    if self.coat.height_scale == 0.0 {
                        self.coat.height_scale = 0.03;
                    }
                }
                MapKind::Occlusion => {}
            }
        }
    }
    pub fn all_textures(&self) -> impl Iterator<Item = u32> + '_ {
        [self.tex, self.normal_map()].into_iter().chain(MapKind::ALL.into_iter().map(|k| self.map(k))).flatten()
    }
    pub fn set_coat(&mut self, coat: Coat) {
        self.coat = coat;
        let mut put = |key: &str, on: bool, value: f32| {
            if on {
                self.engine.insert(key.into(), [value, 0.0, 0.0, 0.0]);
            } else {
                self.engine.remove(key);
            }
        };
        let cc = coat.clearcoat > 0.0;
        put("BaseMaterial3D.clearcoat_enabled", cc, 1.0);
        put("BaseMaterial3D.clearcoat", cc, coat.clearcoat);
        put("BaseMaterial3D.clearcoat_roughness", cc, coat.clearcoat_rough);
        let see = coat.transmission > 0.0;
        put("BaseMaterial3D.refraction_enabled", see, 1.0);
        put("BaseMaterial3D.refraction_scale", see, (coat.ior - 1.0) * 0.1 * coat.transmission);
        put("BaseMaterial3D.metallic_specular", (coat.specular - 0.5).abs() > 1e-4, coat.specular);
        put(
            "BaseMaterial3D.heightmap_scale",
            coat.height_scale > 0.0 && self.links.contains_key("BaseMaterial3D.heightmap_texture"),
            coat.height_scale * 100.0,
        );
    }
}

pub fn gltf_extensions(c: &Coat) -> Vec<(&'static str, serde_json::Value)> {
    let mut out = vec![];
    if c.clearcoat > 0.0 {
        out.push((
            "KHR_materials_clearcoat",
            serde_json::json!({"clearcoatFactor": c.clearcoat, "clearcoatRoughnessFactor": c.clearcoat_rough}),
        ));
    }
    if c.transmission > 0.0 {
        out.push(("KHR_materials_transmission", serde_json::json!({"transmissionFactor": c.transmission})));
    }
    if (c.ior - 1.5).abs() > 1e-4 {
        out.push(("KHR_materials_ior", serde_json::json!({"ior": c.ior})));
    }
    let tinted = c.specular_tint.iter().any(|v| (*v - 1.0).abs() > 1e-4);
    if (c.specular - 0.5).abs() > 1e-4 || tinted {
        out.push((
            "KHR_materials_specular",
            serde_json::json!({"specularFactor": (c.specular * 2.0).min(1.0), "specularColorFactor": render::lin3(c.specular_tint)}),
        ));
    }
    out
}

pub fn coat_from_gltf(material: &serde_json::Value) -> Coat {
    let mut c = Coat::default();
    let ext = |name: &str, key: &str| {
        material.get("extensions").and_then(|e| e.get(name)).and_then(|e| e.get(key)).and_then(serde_json::Value::as_f64).map(|v| v as f32)
    };
    if let Some(v) = ext("KHR_materials_clearcoat", "clearcoatFactor") {
        c.clearcoat = v.clamp(0.0, 1.0);
        c.clearcoat_rough = ext("KHR_materials_clearcoat", "clearcoatRoughnessFactor").unwrap_or(0.0).clamp(0.0, 1.0);
    }
    if let Some(v) = ext("KHR_materials_transmission", "transmissionFactor") {
        c.transmission = v.clamp(0.0, 1.0);
    }
    if let Some(v) = ext("KHR_materials_ior", "ior") {
        c.ior = v.clamp(1.0, 3.0);
    }
    if let Some(v) = ext("KHR_materials_specular", "specularFactor") {
        c.specular = (v * 0.5).clamp(0.0, 1.0);
    }
    if let Some(v) = material
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_specular"))
        .and_then(|e| e.get("specularColorFactor"))
        .and_then(|v| v.as_array())
    {
        for k in 0..3 {
            if let Some(x) = v.get(k).and_then(serde_json::Value::as_f64) {
                c.specular_tint[k] = render::srgb_of((x as f32).clamp(0.0, 1.0));
            }
        }
    }
    c
}

pub fn gltf_json(bytes: &[u8]) -> serde_json::Value {
    let text = if bytes.starts_with(b"glTF") {
        let len = bytes.get(12..16).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        bytes.get(20..20 + len).unwrap_or(&[])
    } else {
        bytes
    };
    serde_json::from_slice(text).unwrap_or(serde_json::Value::Null)
}

pub fn channel(rgba: &[u8], k: usize) -> Vec<u8> {
    rgba.chunks_exact(4).flat_map(|c| [c[k], c[k], c[k], 255]).collect()
}

fn grey_at(t: &crate::modules::SharedTex, u: f32, v: f32) -> u8 {
    let (x, y) = (((u * t.w as f32) as u32).min(t.w.saturating_sub(1)), ((v * t.h as f32) as u32).min(t.h.saturating_sub(1)));
    let i = ((y * t.w + x) * 4) as usize;
    t.rgba.get(i..i + 3).map_or(255, |c| ((u32::from(c[0]) * 54 + u32::from(c[1]) * 183 + u32::from(c[2]) * 19) / 256) as u8)
}

pub fn pack_maps(maps: [Option<&crate::modules::SharedTex>; 4]) -> Option<(u32, u32, Vec<u8>)> {
    let [rough, metal, occlusion, height] = maps;
    let w = maps.iter().flatten().map(|t| t.w).max()?.clamp(1, 2048);
    let h = maps.iter().flatten().map(|t| t.h).max()?.clamp(1, 2048);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let read = |t: Option<&crate::modules::SharedTex>, otherwise: u8| t.map_or(otherwise, |t| grey_at(t, u, v));
            out.extend_from_slice(&[read(occlusion, 255), read(rough, 255), read(metal, 255), read(height, 128)]);
        }
    }
    Some((w, h, out))
}

pub fn harmonics(w: u32, h: u32, rgba: &[u8], strength: f32) -> [[f32; 4]; 9] {
    let mut sum = [[0.0f32; 3]; 9];
    let (sw, sh) = (w.clamp(1, 128), h.clamp(1, 64));
    if rgba.len() < (w * h * 4) as usize {
        return [[0.0; 4]; 9];
    }
    let mut total = 0.0;
    for y in 0..sh {
        let theta = (y as f32 + 0.5) / sh as f32 * std::f32::consts::PI;
        let area = theta.sin();
        for x in 0..sw {
            let phi = ((x as f32 + 0.5) / sw as f32 - 0.5) * std::f32::consts::TAU;
            let d = Vec3::new(theta.sin() * phi.sin(), theta.cos(), -theta.sin() * phi.cos());
            let (px, py) = ((x * w / sw).min(w - 1), (y * h / sh).min(h - 1));
            let i = ((py * w + px) * 4) as usize;
            let c = [0, 1, 2].map(|k| render::srgb_to_lin(f32::from(rgba[i + k]) / 255.0));
            for (j, b) in basis(d).iter().enumerate() {
                for k in 0..3 {
                    sum[j][k] += c[k] * b * area;
                }
            }
            total += area;
        }
    }
    let norm = 4.0 * std::f32::consts::PI / total.max(1e-6);
    let band = [1.0, 2.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 0.25, 0.25, 0.25, 0.25, 0.25];
    let mut out = [[0.0; 4]; 9];
    for j in 0..9 {
        for k in 0..3 {
            out[j][k] = sum[j][k] * norm * band[j] * strength;
        }
    }
    out[0][3] = 1.0;
    out
}

pub fn basis(d: Vec3) -> [f32; 9] {
    [
        0.282_095,
        0.488_603 * d.y,
        0.488_603 * d.z,
        0.488_603 * d.x,
        1.092_548 * d.x * d.y,
        1.092_548 * d.y * d.z,
        0.315_392 * (3.0 * d.z * d.z - 1.0),
        1.092_548 * d.x * d.z,
        0.546_274 * (d.x * d.x - d.y * d.y),
    ]
}

pub fn read_hdr(bytes: &[u8]) -> anyhow::Result<(u32, u32, Vec<[f32; 3]>)> {
    let mut at = 0;
    let line = |at: &mut usize| -> Option<String> {
        let start = *at;
        while *at < bytes.len() && bytes[*at] != b'\n' {
            *at += 1;
        }
        if *at >= bytes.len() {
            return None;
        }
        let s = String::from_utf8_lossy(&bytes[start..*at]).into_owned();
        *at += 1;
        Some(s)
    };
    let first = line(&mut at).context("Empty file")?;
    if !first.starts_with("#?") {
        return Err(anyhow::anyhow!("Not a Radiance .hdr picture"));
    }
    loop {
        let l = line(&mut at).context("The header never ends")?;
        if l.trim().is_empty() {
            break;
        }
    }
    let size = line(&mut at).context("No size line")?;
    let parts: Vec<&str> = size.split_whitespace().collect();
    if parts.len() != 4 || parts[0] != "-Y" || parts[2] != "+X" {
        return Err(anyhow::anyhow!("This .hdr is stored in an order that is not supported"));
    }
    let (h, w) = (
        parts[1].parse::<u32>().map_err(|_| "Bad height").map_err(anyhow::Error::msg)?,
        parts[3].parse::<u32>().map_err(|_| "Bad width").map_err(anyhow::Error::msg)?,
    );
    if w == 0 || h == 0 || w > 16384 || h > 8192 {
        return Err(anyhow::anyhow!("The picture is too large"));
    }
    let mut out = Vec::with_capacity((w * h) as usize);
    let take = |at: &mut usize| -> anyhow::Result<u8> {
        let b = *bytes.get(*at).context("The picture is cut off")?;
        *at += 1;
        Ok(b)
    };
    for _ in 0..h {
        let head = [take(&mut at)?, take(&mut at)?, take(&mut at)?, take(&mut at)?];
        let mut row = vec![[0u8; 4]; w as usize];
        if head[0] == 2 && head[1] == 2 && (u32::from(head[2]) << 8 | u32::from(head[3])) == w {
            for channel in 0..4 {
                let mut x = 0;
                while x < w as usize {
                    let n = take(&mut at)?;
                    if n > 128 {
                        let v = take(&mut at)?;
                        for _ in 0..n - 128 {
                            if x >= w as usize {
                                return Err(anyhow::anyhow!("A run is too long"));
                            }
                            row[x][channel] = v;
                            x += 1;
                        }
                    } else {
                        if n == 0 {
                            return Err(anyhow::anyhow!("An empty run"));
                        }
                        for _ in 0..n {
                            if x >= w as usize {
                                return Err(anyhow::anyhow!("A run is too long"));
                            }
                            row[x][channel] = take(&mut at)?;
                            x += 1;
                        }
                    }
                }
            }
        } else {
            row[0] = head;
            for p in row.iter_mut().skip(1) {
                *p = [take(&mut at)?, take(&mut at)?, take(&mut at)?, take(&mut at)?];
            }
        }
        for p in row {
            let f = if p[3] == 0 { 0.0 } else { 2f32.powi(i32::from(p[3]) - 136) };
            out.push([f32::from(p[0]) * f, f32::from(p[1]) * f, f32::from(p[2]) * f]);
        }
    }
    Ok((w, h, out))
}

pub fn expose(pixels: &[[f32; 3]]) -> Vec<u8> {
    let mean =
        pixels.iter().map(|p| (p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722).max(1e-4).ln()).sum::<f32>() / pixels.len().max(1) as f32;
    let scale = 0.18 / mean.exp().max(1e-4);
    pixels
        .iter()
        .flat_map(|p| {
            let c = p.map(|v| {
                let v = v.max(0.0) * scale;
                render::srgb_of((v / (1.0 + v) * 1.15).min(1.0))
            });
            [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]
        })
        .collect()
}

pub fn used_materials(o: &Object) -> Vec<Option<MatId>> {
    let mut out: Vec<Option<MatId>> = vec![];
    for f in &o.mesh.faces {
        if !out.contains(&f.m) {
            out.push(f.m);
        }
    }
    out.sort_by_key(|m| m.map_or(0, |m| m + 1));
    out
}

pub struct BallView {
    renderer: render::Renderer,
    scene: BuildScene,
    key: u64,
    picture: Option<egui::TextureHandle>,
}

impl BuildTab {
    pub(super) fn material_slots(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        if self.kind != Kind::Model {
            return;
        }
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())) else { return };
        let Some(o) = scene.obj(id) else { return };
        let mut used = used_materials(o);
        // A new or freshly picked one has no faces yet, but it is what Assign gives.
        if let Some(active) = self.active_mat.filter(|m| !used.contains(&Some(*m)) && scene.mat(*m).is_some()) {
            used.push(Some(active));
        }
        crate::theme::section(ui, "Slots on this object");
        let mut choose = None;
        for slot in &used {
            let (name, colour) =
                slot.and_then(|m| scene.mat(m)).map_or(("No material".to_string(), [0.5; 3]), |m| (m.name.clone(), m.color));
            let count = o.mesh.faces.iter().filter(|f| f.m == *slot).count();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    r,
                    3.0,
                    egui::Color32::from_rgb((colour[0] * 255.0) as u8, (colour[1] * 255.0) as u8, (colour[2] * 255.0) as u8),
                );
                if crate::theme::kit::selectable_label(ui, slot.is_some() && *slot == self.active_mat, format!("{name}  ({count})"))
                    .clicked()
                {
                    if slot.is_some() {
                        self.active_mat = *slot;
                    }
                    choose = Some((*slot, 0u8));
                }
            });
        }
        let editing = self.sel.mode == Mode::Face;
        ui.horizontal_wrapped(|ui| {
            let active = self.active_mat;
            if ui
                .add_enabled(active.is_some(), crate::theme::kit::Button::new("Assign"))
                .on_disabled_hover_text("Pick a material slot first")
                .on_hover_text(if editing {
                    "Give the selected faces the active material"
                } else {
                    "Give the whole object the active material"
                })
                .clicked()
            {
                choose = Some((active, 1));
            }
            if ui
                .add_enabled(active.is_some() && self.sel.mode != Mode::Object, crate::theme::kit::Button::new("Select"))
                .on_disabled_hover_text("Press Tab first")
                .clicked()
            {
                choose = Some((active, 2));
            }
            if ui
                .add_enabled(active.is_some() && self.sel.mode != Mode::Object, crate::theme::kit::Button::new("Deselect"))
                .on_disabled_hover_text("Press Tab first")
                .clicked()
            {
                choose = Some((active, 3));
            }
            let others: Vec<(u32, String)> =
                scene.materials.iter().filter(|m| !used.contains(&Some(m.id))).map(|m| (m.id, m.name.clone())).collect();
            if !others.is_empty() {
                crate::theme::kit::menu_button(ui, "Use another", |ui| {
                    for (m, name) in &others {
                        if crate::ui::menu::item(ui, "", name).clicked() {
                            self.active_mat = Some(*m);
                            choose = Some((Some(*m), 1));
                        }
                    }
                })
                .response
                .on_hover_text("A material this file already has, given to the selected faces or the whole object");
            }
            if crate::theme::btn(ui, "+ New slot")
                .on_hover_text("A new material, given to the selected faces or the whole object")
                .clicked()
            {
                let name = format!("material {}", scene.materials.len() + 1);
                let m = scene.new_material(&name, None);
                self.active_mat = Some(m);
                choose = Some((Some(m), 1));
            }
        });
        match choose {
            Some((slot, 1)) => {
                let faces: HashSet<usize> = self.sel.faces.clone();
                if let Some(o) = scene.obj_mut(id) {
                    for (i, f) in o.mesh_mut().faces.iter_mut().enumerate() {
                        if !editing || faces.contains(&i) {
                            f.m = slot;
                        }
                    }
                }
                scene.touch();
                self.commit(scene, "assign material");
            }
            Some((slot, 2 | 3)) => {
                let select = choose.map(|c| c.1) == Some(2);
                if let Some(o) = scene.obj(id) {
                    let matching: HashSet<usize> = o.mesh.faces.iter().enumerate().filter(|(_, f)| f.m == slot).map(|(i, _)| i).collect();
                    let mut now = self.sel.sel_faces(&o.mesh);
                    if select {
                        now.extend(matching);
                    } else {
                        now.retain(|f| !matching.contains(f));
                    }
                    self.sel.clear_sub();
                    self.sel.mode = Mode::Face;
                    self.sel.faces = now;
                    self.sel.touch();
                }
            }
            _ => {}
        }
    }

    /// The rows of the maps beside the normal map (Model only).
    pub(super) fn material_maps(&mut self, ui: &mut egui::Ui, shared: &Shared, m: &mut Material) {
        if self.kind != Kind::Model {
            return;
        }
        for kind in MapKind::ALL {
            crate::theme::kit::prop_row(ui, kind.label(), "", |ui| {
                let now = m.map(kind);
                let shown = now.and_then(|t| shared.texture(t)).map_or("- none -".to_string(), |t| t.name.clone());
                let mut pick = now;
                crate::theme::kit::ComboBox::from_id_salt(("material_map", kind.label())).selected_text(shown).show_ui(ui, |ui| {
                    crate::theme::kit::selectable_value(ui, &mut pick, None, "- none -");
                    for t in &shared.textures {
                        crate::theme::kit::selectable_value(ui, &mut pick, Some(t.id), &t.name);
                    }
                });
                if pick != now {
                    m.set_map(kind, pick);
                }
                if kind == MapKind::Height && m.map(kind).is_some() {
                    let mut c = m.coat;
                    if ui
                        .add(crate::theme::drag_value(&mut c.height_scale).range(0.0..=0.3).speed(0.001).max_decimals(3))
                        .on_hover_text("How deep the surface looks")
                        .changed()
                    {
                        m.set_coat(c);
                    }
                }
            });
        }
    }

    pub(super) fn material_coat(&mut self, ui: &mut egui::Ui, m: &mut Material) {
        if self.kind != Kind::Model {
            return;
        }
        crate::theme::kit::Fold::new("Coat, glass and specular").id_salt("material_coat").show(ui, |ui| {
            let mut c = m.coat;
            let row = |ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, tip: &str| {
                crate::theme::kit::prop_row(ui, label, "", |ui| {
                    ui.add(crate::theme::drag_value(v).range(range).speed(0.005).max_decimals(3)).on_hover_text(tip);
                });
            };
            row(ui, "Clearcoat", &mut c.clearcoat, 0.0..=1.0, "A clear glossy layer on top: car paint, varnish");
            if c.clearcoat > 0.0 {
                row(ui, "Coat roughness", &mut c.clearcoat_rough, 0.0..=1.0, "How blurry the coat's reflections are");
            }
            row(ui, "Transmission", &mut c.transmission, 0.0..=1.0, "Light passes through: glass, water");
            row(ui, "Index of refraction", &mut c.ior, 1.0..=3.0, "Water 1.33, glass 1.5, diamond 2.42");
            row(ui, "Specular", &mut c.specular, 0.0..=1.0, "How strong reflections are on things that are not metal. 0.5 is normal");
            crate::theme::kit::prop_row(ui, "Specular tint", "", |ui| {
                crate::ui::colour::button(ui, &mut c.specular_tint);
            });
            if ui
                .add_enabled(!c.plain(), crate::theme::kit::Button::new("Reset these"))
                .on_disabled_hover_text("Nothing has been changed yet")
                .clicked()
            {
                c = Coat { height_scale: c.height_scale, ..Default::default() };
            }
            if c != m.coat {
                m.set_coat(c);
            }
        });
    }

    pub(super) fn material_ball(&mut self, ui: &mut egui::Ui, scene: &BuildScene, shared: &Shared) {
        if self.kind != Kind::Model {
            return;
        }
        let Some(material) = self.active_mat.and_then(|m| scene.mat(m)).cloned() else { return };
        crate::theme::kit::Fold::new("Preview ball").default_open(true).id_salt("material_ball").show(ui, |ui| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_vec(&material).unwrap_or_default().hash(&mut h);
            for t in material.all_textures() {
                shared.texture(t).map(|t| (t.id, t.rev)).hash(&mut h);
            }
            scene.env.sky_panorama.hash(&mut h);
            scene.env.links.hash(&mut h);
            let key = h.finish() | 1;
            let ball = self.ball.get_or_insert_with(|| {
                let mut s = BuildScene::default();
                let mut mesh = emesh::make_sphere(1.0, 48, 24);
                for f in mesh.faces.iter_mut() {
                    f.m = Some(1);
                }
                let uvs: Vec<Vec<[f32; 2]>> = mesh
                    .faces
                    .iter()
                    .map(|f| {
                        let mut uv: Vec<[f32; 2]> =
                            f.v.iter()
                                .map(|&v| {
                                    let p = Vec3::from(mesh.verts[v as usize]);
                                    [
                                        p.x.atan2(p.z) / std::f32::consts::TAU * 2.0 + 1.0,
                                        0.5 + p.y.clamp(-1.0, 1.0).asin() / std::f32::consts::PI,
                                    ]
                                })
                                .collect();
                        if let Some(first) = uv.first().map(|u| u[0]) {
                            for u in uv.iter_mut() {
                                if u[0] - first > 1.0 {
                                    u[0] -= 2.0;
                                } else if first - u[0] > 1.0 {
                                    u[0] += 2.0;
                                }
                            }
                        }
                        uv
                    })
                    .collect();
                for (f, uv) in mesh.faces.iter_mut().zip(uvs) {
                    f.uv = uv;
                    f.tx.auto = false;
                }
                let id = s.add_mesh_object("ball", mesh);
                if let Some(o) = s.obj_mut(id) {
                    o.smooth = true;
                }
                Box::new(BallView { renderer: render::Renderer::new(&self.gpu, &self.rs), scene: s, key: 0, picture: None })
            });
            if ball.key != key {
                let mut shown = material.clone();
                shown.id = 1;
                ball.scene.materials = vec![shown];
                ball.scene.env = scene.env.clone();
                ball.scene.touch();
                let view =
                    render::ViewOpts { grid: false, helpers: false, wire: false, xray: false, transparent: true, ..Default::default() };
                let mut cam = camera::Cam::default();
                cam.target = Vec3::ZERO;
                cam.yaw = 0.0;
                cam.pitch = 0.15;
                cam.dist = 2.35;
                let sel = Sel::default();
                let transient = helpers::HelperGeo::default();
                let fp = render::FrameParams {
                    scene: &ball.scene,
                    shared,
                    cam: &cam,
                    px: (192, 192),
                    view: &view,
                    sel: &sel,
                    work_y: 0.0,
                    hover: Default::default(),
                    transient: &transient,
                    aside: None,
                };
                ball.renderer.forget_frame();
                let _ = ball.renderer.render(&fp);
                if let Some((w, h, px)) = ball.renderer.read_pixels() {
                    ball.picture = Some(crate::ui::texture::upload(
                        &ui.ctx(),
                        "material_ball",
                        [w as usize, h as usize],
                        &px,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                ball.key = key;
            }
            if let Some(picture) = &ball.picture {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(picture).fit_to_exact_size(vec2(150.0, 150.0)));
                });
            }
        });
    }

    pub(super) fn world_picture(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, shared: &mut Shared) {
        if self.kind != Kind::Model {
            return;
        }
        crate::theme::kit::Fold::new("World lighting from a picture").id_salt("world_picture").show(ui, |ui| {
            if let Some(path) = crate::ui::files::take("world_hdri") {
                let made = std::fs::read(&path).map_err(anyhow::Error::from).and_then(|bytes| {
                    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("hdr")) {
                        read_hdr(&bytes).map(|(w, h, p)| (w, h, expose(&p)))
                    } else {
                        crate::imgfmt::decode_rgba(&bytes).ok_or_else(|| anyhow::anyhow!("That picture could not be read"))
                    }
                });
                match made {
                    Ok((w, h, px)) => {
                        let name = path.file_stem().map_or_else(|| "world".to_string(), |s| s.to_string_lossy().into_owned());
                        let t = shared.add_texture(&name, w, h, px);
                        scene.env.sky_panorama = true;
                        scene.env.links.insert("PanoramaSkyMaterial.panorama".into(), t.to_string());
                        scene.touch();
                        self.commit(scene, "world picture");
                    }
                    Err(e) => crate::modules::notify_brief(format!("{e:#}")),
                }
            }
            let now = if scene.env.sky_panorama {
                scene.env.links.get("PanoramaSkyMaterial.panorama").and_then(|v| v.parse::<u32>().ok())
            } else {
                None
            };
            let shown = now.and_then(|t| shared.texture(t)).map_or("- none -".to_string(), |t| t.name.clone());
            let mut pick = now;
            crate::theme::kit::ComboBox::from_id_salt("world_texture").selected_text(shown).show_ui(ui, |ui| {
                crate::theme::kit::selectable_value(ui, &mut pick, None, "- none -");
                for t in &shared.textures {
                    crate::theme::kit::selectable_value(ui, &mut pick, Some(t.id), &t.name);
                }
            });
            if pick != now {
                scene.env.sky_panorama = pick.is_some();
                match pick {
                    Some(t) => {
                        scene.env.links.insert("PanoramaSkyMaterial.panorama".into(), t.to_string());
                    }
                    None => {
                        scene.env.links.remove("PanoramaSkyMaterial.panorama");
                    }
                }
                scene.touch();
                self.commit(scene, "world picture");
            }
            if crate::theme::btn_any(ui, "Load a 360° picture…")
                .on_hover_text("A .hdr, .png or .jpg that wraps all the way round. It lights the models and shows in reflections")
                .clicked()
            {
                crate::ui::files::pick("world_hdri", || {
                    crate::ui::files::Dialog::new().add_filter("360 pictures", &["hdr", "png", "jpg", "jpeg", "webp"])
                });
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/matmore/tests.rs"]
mod tests;
