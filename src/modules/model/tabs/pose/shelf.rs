//! The shelf under the view: picture tiles for poses, figures, props and sets, and the pictures on them.
use super::*;
use crate::ui::list_view::picture_tile;
use std::collections::hash_map::Entry;
use std::hash::{Hash, Hasher};

/// A tile's picture in pixels: twice the size it is shown at.
const THUMB: (usize, usize) = (192, 160);
/// Lens of a tile's camera, in degrees.
const THUMB_FOV: f32 = 30.0;
/// Pictures drawn in one frame, so opening a tab never stalls.
const PER_FRAME: u8 = 2;

/// The camera that frames `p` from a little to one side.
fn framing(p: &Prop, meshes: &[Arc<Mesh>]) -> View {
    let mut tris = vec![];
    prop_tris(&mut tris, p, 0, meshes, 0);
    let (lo, hi) = tris.iter().flat_map(|t| t.v).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (centre, radius) = if tris.is_empty() { (Vec3::Y, 1.0) } else { ((lo + hi) * 0.5, (hi - lo).length() * 0.5) };
    let from = Vec3::new(0.45, 0.2, 1.0).normalize();
    // The whole of it, with a little room: nearer and a standing figure loses its head.
    let far = radius / (THUMB_FOV.to_radians() * 0.5).sin();
    let mut view = look(centre + from * far, centre);
    view.fov = THUMB_FOV;
    view
}

/// A picture of `p` alone, with nothing behind it.
fn prop_picture(p: Prop, meshes: &[Arc<Mesh>]) -> egui::ColorImage {
    let mut sc = Scene { set: 2, grid: false, ..Scene::new(2) };
    sc.view = framing(&p, meshes);
    sc.props = vec![p];
    let (mut px, ids) = render(&sc, meshes, THUMB.0, THUMB.1, None, 0);
    for (pixel, id) in px.chunks_mut(4).zip(ids) {
        if id == 0 {
            pixel.fill(0);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([THUMB.0, THUMB.1], &px)
}

fn set_picture(set: u8) -> egui::ColorImage {
    let mut sc = Scene::new(set);
    sc.props.clear();
    let (px, _) = render(&sc, &[], THUMB.0, THUMB.1, None, 0);
    egui::ColorImage::from_rgba_unmultiplied([THUMB.0, THUMB.1], &px)
}

/// A tile with no picture that does something: import, or bring from Model.
fn action_tile(ui: &mut egui::Ui, label: &str, tip: &str) -> bool {
    picture_tile(ui, label, None, false).on_hover_text(tip).clicked()
}

impl Pose {
    /// The picture named `key`, drawn now if this frame still has time for one.
    fn thumb(
        &mut self,
        ctx: &egui::Context,
        key: String,
        draw: impl FnOnce(&[Arc<Mesh>]) -> egui::ColorImage,
    ) -> Option<egui::TextureHandle> {
        match self.thumbs.entry(key) {
            Entry::Occupied(e) => Some(e.get().clone()),
            Entry::Vacant(e) => {
                if self.drawn >= PER_FRAME {
                    ctx.request_repaint();
                    return None;
                }
                self.drawn += 1;
                let picture = draw(&self.meshes);
                let tex = ctx.load_texture(format!("pose_thumb_{}", e.key()), picture, egui::TextureOptions::LINEAR);
                Some(e.insert(tex).clone())
            }
        }
    }

    /// A tile of something that can be added: click to add it, or drag it into the view.
    fn carry_tile(&mut self, ui: &mut egui::Ui, name: &str, key: String, c: Carry, make: impl FnOnce() -> Prop) {
        let tex = self.thumb(ui.ctx(), key, |meshes| prop_picture(make(), meshes));
        let resp = picture_tile(ui, name, tex.as_ref(), self.carry == Some(c))
            .on_hover_text("Click to add it, or drag it into the view")
            .on_hover_cursor(egui::CursorIcon::Grab);
        if resp.drag_started() {
            self.carry = Some(c);
        }
        if resp.clicked() {
            let at = self.spot();
            self.add(c, at);
        }
    }

    pub(super) fn poses_shelf(&mut self, ui: &mut egui::Ui) {
        let target = self.figure_picked();
        let mut st_name = animation::with_clips(|st| std::mem::take(&mut st.name));
        let saved = animation::with_clips(|st| st.poses.clone());
        let copied = animation::with_clips(|st| st.copied.clone());
        let now = target.map(|k| {
            let mut v = self.sc().props[k].pose.clone();
            v.resize(17, [0.0; 3]);
            v
        });
        let mut apply: Option<Vec<[f32; 3]>> = None;
        let mut preset_i = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut st_name).hint_text("Name this pose").desired_width(160.0));
            theme::enabled_group(ui, now.is_some(), "Pick a figure first", |ui| {
                if crate::theme::btn(ui, "Save pose").on_hover_text("Keep this pose for any figure").clicked()
                    && let Some(v) = &now
                    && !st_name.trim().is_empty()
                {
                    animation::with_clips(|st| {
                        st.poses.insert(st_name.trim().to_string(), v.clone());
                        animation::save_library(st, format!("Saved pose {}", st_name.trim()));
                    });
                }
                if crate::theme::btn(ui, "Copy pose").on_hover_text("Take this figure's pose to paste on another").clicked() {
                    animation::with_clips(|st| st.copied = now.clone());
                }
                // The same kind of button as the two beside it, so all three line up.
                if crate::theme::btn_if(ui, copied.is_some(), "Paste pose").on_disabled_hover_text("Copy a pose first").clicked() {
                    apply = copied.clone();
                }
            });
            if target.is_none() {
                crate::theme::hint(ui, "Pick a figure to pose it");
            }
        });
        animation::with_clips(|st| st.name = st_name);
        let message = animation::with_clips(|st| st.msg.clone());
        if !message.is_empty() {
            crate::theme::hint(ui, &message);
        }
        let mut del = None;
        theme::enabled_group(ui, target.is_some(), "Pick a figure first", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in PRESETS.iter().enumerate() {
                    let tex = self.thumb(ui.ctx(), format!("preset{i}"), |meshes| {
                        let mut p = mannequin(0.0, 0.0);
                        apply_preset(&mut p, i);
                        prop_picture(p, meshes)
                    });
                    if picture_tile(ui, name, tex.as_ref(), false).clicked() {
                        preset_i = Some(i);
                    }
                }
                for (name, pose) in &saved {
                    let mut hash = std::hash::DefaultHasher::new();
                    for v in pose.iter().flatten() {
                        v.to_bits().hash(&mut hash);
                    }
                    let tex = self.thumb(ui.ctx(), format!("saved{}", hash.finish()), |meshes| {
                        let mut p = mannequin(0.0, 0.0);
                        p.pose = pose.clone();
                        p.pos[1] -= lowest(&p);
                        prop_picture(p, meshes)
                    });
                    let resp = picture_tile(ui, name, tex.as_ref(), false);
                    if resp.clicked() {
                        apply = Some(pose.clone());
                    }
                    // In the tile's corner; a child of its own, so the row of tiles does not move.
                    let side = egui::Vec2::splat(crate::theme::size::CONTROL);
                    let corner = Rect::from_min_size(resp.rect.right_top() - vec2(side.x, 0.0), side);
                    let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(corner));
                    if crate::theme::icon_btn(&mut corner, "delete", "Delete this pose").clicked() {
                        del = Some(name.clone());
                    }
                }
            });
        });
        if let Some(name) = del {
            animation::with_clips(|st| {
                st.poses.remove(&name);
                animation::save_library(st, format!("Deleted pose {name}"));
            });
        }
        if let Some(k) = target {
            let p = &mut self.sc_mut().props[k];
            if let Some(v) = apply {
                p.pose = v;
            }
            if let Some(i) = preset_i {
                apply_preset(p, i);
            }
        }
    }

    pub(super) fn figures_shelf(&mut self, ui: &mut egui::Ui) {
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                crate::theme::hint(ui, "Reading the figure…");
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (f, name) in FIGS.iter().enumerate() {
                let f = f as u8;
                self.carry_tile(ui, name, format!("figure{f}"), Carry::Figure(f), || figure_prop(f, 0.0, 0.0));
            }
            for k in 0..self.figures.len() {
                let (key, name) = (self.figures[k].0, self.figures[k].1.name.clone());
                self.carry_tile(ui, &name, format!("custom{key}"), Carry::Custom(k), || {
                    let mut p = mannequin(0.0, 0.0);
                    p.figure = 9;
                    p.custom = key;
                    p.color = [255, 255, 255];
                    p.height = natural(&p);
                    apply_preset(&mut p, 0);
                    p
                });
            }
            let tip = "Your own character to pose: .glb, .gltf, .obj, or .fbx / .blend (.blend is read through Blender). \
                       It should stand in a T- or A-pose";
            if action_tile(ui, "Import figure…", tip) {
                crate::ui::files::pick("pose_fig", || {
                    crate::ui::files::Dialog::new()
                        .for_module(Some("pose"))
                        .set_title("A character to pose (standing in a T- or A-pose)")
                        .add_filter("Characters", &["glb", "gltf", "vrm", "obj", "fbx", "blend"])
                });
            }
        });
    }

    pub(super) fn props_shelf(&mut self, ui: &mut egui::Ui, shared: &crate::modules::Shared) {
        ui.horizontal_wrapped(|ui| {
            for (k, name) in PROPS.iter().enumerate().skip(1) {
                let k = k as u8;
                self.carry_tile(ui, name, format!("prop{k}"), Carry::Prop(k), || Prop { kind: k, ..Prop::default() });
            }
            for m in 0..self.meshes.len() {
                let name = self.meshes[m].name.clone();
                self.carry_tile(ui, &name, format!("mesh{m}"), Carry::Mesh(m), || Prop {
                    kind: 1,
                    mesh: Some(m),
                    color: [255, 255, 255],
                    ..Prop::default()
                });
            }
            if action_tile(ui, "Import mesh…", "A .glb, .gltf or .obj file") {
                crate::ui::files::pick("pose_mesh", || {
                    crate::ui::files::Dialog::new()
                        .for_module(Some("pose"))
                        .set_title("A mesh for the scene")
                        .add_filter("Meshes", &["glb", "gltf", "obj"])
                });
            }
            if picture_tile(ui, "From Model", None, self.from_model).on_hover_text("Bring in what's in the Model tab").clicked() {
                self.from_model = !self.from_model;
            }
        });
        if !self.from_model {
            return;
        }
        let handle = crate::gfx::scene3d::scene_handle();
        let Ok(sc) = handle.read() else { return };
        let roots: Vec<(u32, String)> = sc
            .objects
            .iter()
            .filter(|o| o.parent.is_none() && (o.is_mesh() || sc.objects.iter().any(|c| c.parent == Some(o.id))))
            .map(|o| (o.id, o.name.clone()))
            .collect();
        if roots.is_empty() {
            crate::theme::hint(ui, "The Model tab is empty");
            return;
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            if crate::theme::small(ui, "Everything as one").clicked() {
                pick = Some(None);
            }
            for (id, n) in &roots {
                if crate::theme::small(ui, n).clicked() {
                    pick = Some(Some((*id, n.clone())));
                }
            }
        });
        if let Some(pick) = pick {
            let m = match &pick {
                None => rooms::mesh_from_scene(&sc, shared, None, "Model scene"),
                Some((id, n)) => rooms::mesh_from_scene(&sc, shared, Some(&[*id]), n),
            };
            drop(sc);
            self.add_mesh(m);
            self.from_model = false;
        }
    }

    pub(super) fn sets_shelf(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in SETS.iter().enumerate() {
                let i = i as u8;
                let tex = self.thumb(ui.ctx(), format!("set{i}"), |_| set_picture(i));
                if picture_tile(ui, name, tex.as_ref(), self.sc().set == i).clicked() {
                    self.sc_mut().set = i;
                }
            }
        });
    }
}
