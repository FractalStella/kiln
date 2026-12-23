use super::emesh::{EMesh, Face};
use super::*;

pub fn quad(w: u32, h: u32, ps: f32, mat: Option<MatId>, flip: bool) -> EMesh {
    let (x, y) = (w.max(1) as f32 * ps / 2.0, h.max(1) as f32 * ps / 2.0);
    let (u0, u1) = if flip { (1.0, 0.0) } else { (0.0, 1.0) };
    let mut f = Face::new(vec![0, 1, 2, 3], mat);
    f.uv = vec![[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 0.0]];
    f.tx.auto = false;
    EMesh { verts: vec![[-x, -y, 0.0], [x, -y, 0.0], [x, y, 0.0], [-x, y, 0.0]], faces: vec![f], ..Default::default() }
}
fn auto_ps(h: u32) -> f32 {
    let p = 2.0 / h.max(1) as f32;
    [0.001f32, 0.002, 0.0025, 0.005, 0.01, 0.02, 0.025, 0.05]
        .into_iter()
        .min_by(|a, b| (a - p).abs().total_cmp(&(b - p).abs()))
        .unwrap_or(0.01)
}

pub fn add_sprite(
    scene: &mut BuildScene,
    sel: &mut Sel,
    shared: &mut Shared,
    name: &str,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    rig: Option<(String, String)>,
    at: &ops::Place,
) -> ObjId {
    let tex = shared.add_texture(&format!("sprite_{name}"), w, h, rgba);
    let mat = scene.new_material(&format!("sprite_{name}"), Some(tex));
    if let Some(m) = scene.mat_mut(mat) {
        m.unlit = true;
        m.alpha = AlphaMode::Cutout;
        m.cutoff = 0.5;
        m.double_sided = true;
    }
    let ps = auto_ps(h);
    let id = scene.add_mesh_object(name, quad(w, h, ps, Some(mat), false));
    if let Some(o) = scene.obj_mut(id) {
        let (r, clip) = rig.map_or((None, String::new()), |(a, c)| (Some(a), c));
        o.sprite = Some(Sprite { rig: r, clip, w, h, pixel_size: ps, ..Default::default() });
        o.pos = [at.x, at.y + h as f32 * ps / 2.0, at.z];
        o.rot = [0.0, at.rot_y, 0.0];
    }
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    scene.touch();
    id
}
fn reshape(o: &mut Object) {
    let Some(s) = o.sprite.clone() else { return };
    let m = o.mesh.faces.first().and_then(|f| f.m);
    *o.mesh_mut() = quad(s.w, s.h, s.pixel_size, m, s.flip_h);
}

impl BuildTab {
    pub(super) fn sprite_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        if crate::ui::menu::item(ui, "portrait", "Sprite from image…")
            .on_hover_text("A flat picture standing in the level (Godot Sprite3D): signs, grass cards, posters")
            .clicked()
        {
            crate::ui::files::pick("sprite_img", || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS));
            ui.close();
        }
        crate::ui::menu::sub(ui, "bones", "Rig sprite", |ui| {
            let list = crate::rigasset::list();
            if list.is_empty() {
                crate::theme::empty_note(
                    ui,
                    "star",
                    "No Rig assets yet",
                    "In Rig: Export > Kiln asset saves one (every clip, ready to place here)",
                );
            }
            for a in list {
                crate::ui::menu::sub(ui, "", &a.name, |ui| {
                    for c in &a.clips {
                        if crate::ui::menu::item(ui, "", &c.name)
                            .on_hover_text(format!("{} frames at {:.0} fps{}", c.frames, c.fps, if c.looping { ", loops" } else { "" }))
                            .clicked()
                        {
                            if let Some((w, h, px)) = crate::rigasset::frame(&a, c, 0) {
                                let pl = self.place(self.view_center(), 0.0);
                                self.set_tool(Tool::Select);
                                add_sprite(scene, &mut self.sel, cx.shared, &a.name, w, h, px, Some((a.name.clone(), c.name.clone())), &pl);
                                self.commit(scene, "add rig sprite");
                            } else {
                                crate::modules::notify_brief("Could not read that Rig asset's sheet: save it again from Rig");
                            }
                            ui.close();
                        }
                    }
                });
            }
        })
        .response
        .on_hover_text("A Rig 2D character or prop playing one of its clips (Godot AnimatedSprite3D): moving trees, flags, NPCs");
    }
    pub(super) fn poll_sprites(&mut self, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some(p) = crate::ui::files::take("sprite_img") else { return };
        match std::fs::read(&p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) {
            Some((w, h, px)) => {
                let n = p.file_stem().map_or("Sprite".to_string(), |s| s.to_string_lossy().to_string());
                let pl = self.place(self.view_center(), 0.0);
                add_sprite(scene, &mut self.sel, cx.shared, &n, w, h, px, None, &pl);
                self.commit(scene, "add sprite");
            }
            None => crate::modules::notify_brief("That file is not an image Kiln can read"),
        }
    }
    pub(super) fn sprite_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some(id) = self.sel.active() else { return };
        let Some(mut s) = scene.obj(id).and_then(|o| o.sprite.clone()) else { return };
        ui.separator();
        ui.label(egui::RichText::new(if s.rig.is_some() { "Rig sprite (AnimatedSprite3D)" } else { "Sprite (Sprite3D)" }).strong());
        let before = s.clone();
        let mut shape = false;
        let mut reload = false;
        egui::Grid::new("sprite_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            if let Some(name) = s.rig.clone() {
                let asset = crate::rigasset::load(&name);
                ui.label("Clip");
                crate::theme::kit::ComboBox::from_id_salt("sp_clip").width(150.0).selected_text(&s.clip).show_ui(ui, |ui| {
                    for c in asset.iter().flat_map(|a| a.clips.iter()) {
                        crate::theme::kit::selectable_value(ui, &mut s.clip, c.name.clone(), &c.name);
                    }
                });
                ui.end_row();
                ui.label("Play");
                ui.horizontal(|ui| {
                    crate::forge_ui::toggle(ui, &mut s.autoplay, "on start", "Autoplay the clip when the level loads");
                    ui.add(crate::theme::drag_value(&mut s.speed).speed(0.05).range(0.0..=10.0).prefix("speed ").suffix("x"));
                });
                ui.end_row();
                if asset.is_none() {
                    ui.label("");
                    ui.label(egui::RichText::new("This Rig asset is missing: save it again from Rig").small().color(crate::theme::WARNING));
                    ui.end_row();
                }
            }
            ui.label("Pixel size").on_hover_text("Metres per image pixel (Godot pixel_size)");
            if ui.add(crate::theme::drag_value(&mut s.pixel_size).speed(0.0002).range(0.0001..=1.0).max_decimals(4)).changed() {
                shape = true;
            }
            ui.end_row();
            ui.label("");
            ui.label(
                egui::RichText::new(format!("{:.2} x {:.2} m", s.w as f32 * s.pixel_size, s.h as f32 * s.pixel_size))
                    .small()
                    .color(crate::theme::TEXT_MUTED),
            );
            ui.end_row();
            ui.label("Face camera");
            crate::theme::kit::ComboBox::from_id_salt("sp_bb")
                .width(150.0)
                .selected_text(["No (fixed)", "Always", "Turn round Y"][s.billboard.min(2) as usize])
                .show_ui(ui, |ui| {
                    for (i, t) in ["No (fixed)", "Always", "Turn round Y"].iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, &mut s.billboard, i as u8, *t);
                    }
                })
                .response
                .on_hover_text("Billboard: the view shows it fixed; Godot turns it to the camera");
            ui.end_row();
            ui.label("Edges");
            crate::theme::kit::ComboBox::from_id_salt("sp_alpha")
                .width(150.0)
                .selected_text(["Soft (blend)", "Hard (cutout)", "Dithered"][s.alpha.min(2) as usize])
                .show_ui(ui, |ui| {
                    for (i, t) in ["Soft (blend)", "Hard (cutout)", "Dithered"].iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, &mut s.alpha, i as u8, *t);
                    }
                })
                .response
                .on_hover_text("Hard edges sort correctly and cast shadows; soft edges blend");
            ui.end_row();
            ui.label("Tint");
            {
                let mut c = egui::Rgba::from_rgba_unmultiplied(s.tint[0], s.tint[1], s.tint[2], s.tint[3]);
                if egui::color_picker::color_edit_button_rgba(ui, &mut c, egui::color_picker::Alpha::OnlyBlend).changed() {
                    s.tint = [c.r(), c.g(), c.b(), c.a()];
                }
            }
            ui.end_row();
        });
        ui.horizontal_wrapped(|ui| {
            crate::forge_ui::toggle(ui, &mut s.shaded, "Lit by lights", "");
            crate::forge_ui::toggle(ui, &mut s.double_sided, "Both sides", "");
            if crate::forge_ui::toggle(ui, &mut s.flip_h, "Flip", "") {
                shape = true;
            }
        });
        if s.rig.is_some()
            && crate::theme::btn(ui, "Reload from Rig asset")
                .on_hover_text("After saving the asset again in Rig: new size and still")
                .clicked()
        {
            reload = true;
        }
        if reload {
            if let Some((a, c)) = s.rig.as_ref().and_then(|n| crate::rigasset::load(n)).and_then(|a| {
                let c = a.clip(&s.clip).or(a.clips.first())?.clone();
                Some((a, c))
            }) {
                if let Some((w, h, px)) = crate::rigasset::frame(&a, &c, 0) {
                    if let Some(t) =
                        scene.obj(id).and_then(|o| o.mesh.faces.first()).and_then(|f| f.m).and_then(|m| scene.mat(m)).and_then(|m| m.tex)
                    {
                        cx.shared.update_texture(t, w, h, px);
                        cx.shared.sync_events();
                    }
                    s.w = w;
                    s.h = h;
                    shape = true;
                }
            }
        }
        if s != before {
            if let Some(o) = scene.obj_mut(id) {
                o.sprite = Some(s.clone());
                if shape {
                    reshape(o);
                }
            }
            if let Some(m) = scene.obj(id).and_then(|o| o.mesh.faces.first()).and_then(|f| f.m) {
                if let Some(m) = scene.mat_mut(m) {
                    m.unlit = !s.shaded;
                    m.double_sided = s.double_sided;
                    m.alpha = if s.alpha == 0 { AlphaMode::Blend } else { AlphaMode::Cutout };
                }
            }
            scene.touch();
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("sprite_pending"), true));
        }
        if !ui.input(|i| i.pointer.any_down())
            && ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("sprite_pending"))).unwrap_or(false)
        {
            self.commit(scene, "sprite");
        }
    }
}

pub fn godot_nodes(scene: &BuildScene, shared: &Shared, res: &str, files: &mut Vec<(String, Vec<u8>)>, ext: &mut Vec<String>) -> String {
    let (world, vis) = (scene.world_matrices(), scene.effective_visible());
    let mut used: HashSet<String> = ["Level", "Sun", "WorldEnvironment"].map(String::from).into();
    let mut rigs: HashMap<String, String> = HashMap::new();
    let mut out = String::new();
    let num = |v: f32| format!("{}", (v * 100000.0).round() / 100000.0);
    for (i, o) in scene.objects.iter().enumerate() {
        let Some(s) = &o.sprite else { continue };
        if !vis[i] {
            continue;
        }
        let (sc, r, t) = world[i].to_scale_rotation_translation();
        let b = glam::Mat3::from_quat(r);
        let (x, y, z) = (b.x_axis * sc.x, b.y_axis * sc.y, b.z_axis * sc.z);
        let xf = format!(
            "Transform3D({}, {}, {}, {})",
            [x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z].map(num).join(", "),
            num(t.x),
            num(t.y),
            num(t.z)
        );
        let base = glb::slug(&o.name);
        let (mut n, mut c) = (base.clone(), 1);
        while !used.insert(n.clone()) {
            c += 1;
            n = format!("{base}_{c}");
        }
        let common = format!(
            "pixel_size = {}\nbillboard = {}\nshaded = {}\ndouble_sided = {}\nalpha_cut = {}\nflip_h = {}\nmodulate = Color({}, {}, {}, {})\n",
            num(s.pixel_size),
            s.billboard.min(2),
            s.shaded,
            s.double_sided,
            [0, 1, 3][s.alpha.min(2) as usize],
            s.flip_h,
            num(s.tint[0]),
            num(s.tint[1]),
            num(s.tint[2]),
            num(s.tint[3])
        );
        if let Some(rig) = &s.rig {
            let rid = match rigs.get(rig) {
                Some(id) => id.clone(),
                None => {
                    let Some(a) = crate::rigasset::load(rig) else { continue };
                    let d = format!("rigs/{}", crate::export::slug(&a.name));
                    let Ok((fs, path)) = crate::rigasset::sprite_frames(&a, &d, &format!("{res}/{d}")) else { continue };
                    files.extend(fs);
                    let id = format!("rf{}", rigs.len());
                    ext.push(format!("[ext_resource type=\"SpriteFrames\" path=\"{path}\" id=\"{id}\"]"));
                    rigs.insert(rig.clone(), id.clone());
                    id
                }
            };
            out += &format!(
                "\n[node name=\"{n}\" type=\"AnimatedSprite3D\" parent=\".\"]\ntransform = {xf}\n{common}sprite_frames = ExtResource(\"{rid}\")\nanimation = &\"{}\"\n{}speed_scale = {}\n",
                s.clip,
                if s.autoplay { format!("autoplay = \"{}\"\n", s.clip) } else { String::new() },
                num(s.speed)
            );
        } else {
            let Some(tex) =
                o.mesh.faces.first().and_then(|f| f.m).and_then(|m| scene.mat(m)).and_then(|m| m.tex).and_then(|t| shared.texture(t))
            else {
                continue;
            };
            let rel = format!("sprites/{n}.png");
            let Ok(png) = crate::imgfmt::png(tex.w, tex.h, &tex.rgba, image::ExtendedColorType::Rgba8) else { continue };
            files.push((rel.clone(), png));
            let id = format!("sp{i}");
            ext.push(format!("[ext_resource type=\"Texture2D\" path=\"{res}/{rel}\" id=\"{id}\"]"));
            out += &format!(
                "\n[node name=\"{n}\" type=\"Sprite3D\" parent=\".\"]\ntransform = {xf}\n{common}texture = ExtResource(\"{id}\")\n"
            );
        }
    }
    out
}
