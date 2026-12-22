use crate::gpu::Gpu;
use crate::modules::*;
use crate::texgen::{
    Family, Lab, LabTex,
    anim::QuickOpts,
    cube::{CubeOpts, CubePreview},
    defs::{self, Group},
    post::PostFx,
    ui::{self, AnimPanel, FlipSettings, PrevOpts, Preview, Thumbs, Vals},
};
pub(super) use crate::theme;
#[allow(unused_imports)]
use eframe::{egui, egui_wgpu};
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};

#[derive(Serialize, Deserialize, Default)]
struct State {
    gen_id: String,
    size: u32,
    seed: u32,
    vals: HashMap<String, Vals>,
    post: Option<PostFx>,
    tile: bool,
    name: String,
    linked: Option<u32>,
    auto_update: bool,
    quick: Option<QuickOpts>,
    flip: Option<FlipSettings>,
}

pub struct GenerateTab {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    lab: Arc<Lab>,
    sel: usize,
    size: u32,
    seed: u32,
    vals: Vec<Vals>,
    post: PostFx,
    tile: bool,
    cube: CubePreview,
    cube_on: bool,
    cube_o: CubeOpts,
    bufs: Option<[LabTex; 3]>,
    cur: usize,
    dirty: bool,
    preview: Preview,
    thumbs: Thumbs,
    name: String,
    auto_name: String,
    linked: Option<u32>,
    auto_update: bool,
    anim: AnimPanel,
    status: String,
    render_ms: f32,
    rng: u64,
    target: Option<u32>,
    show_post: bool,
}
pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(GenerateTab::new(gpu, rs))
}

impl GenerateTab {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let sel = 0;
        Self {
            gpu: gpu.clone(),
            rs: rs.clone(),
            lab: Lab::global(gpu),
            sel,
            size: 512,
            seed: 1,
            vals: defs::GENS.iter().map(|d| Vals::new(d.params, d.colors)).collect(),
            post: PostFx::default(),
            tile: true,
            cube: CubePreview::default(),
            cube_on: false,
            cube_o: CubeOpts::default(),
            bufs: None,
            cur: 0,
            dirty: true,
            preview: Preview::default(),
            thumbs: Thumbs::default(),
            name: ui::slug(defs::GENS[sel].name),
            auto_name: ui::slug(defs::GENS[sel].name),
            linked: None,
            auto_update: true,
            anim: AnimPanel::default(),
            status: String::new(),
            render_ms: 0.0,
            rng: ui::seed_from_time(),
            target: None,
            show_post: false,
        }
    }
    fn def(&self) -> &'static defs::Def {
        &defs::GENS[self.sel]
    }

    fn render(&mut self) {
        let t0 = std::time::Instant::now();
        if self.bufs.as_ref().map_or(true, |b| b[0].w != self.size) {
            self.bufs = Some([
                LabTex::new(&self.gpu, self.size, self.size),
                LabTex::new(&self.gpu, self.size, self.size),
                LabTex::new(&self.gpu, self.size, self.size),
            ]);
        }
        let b = self.bufs.as_ref().unwrap();
        let v = &self.vals[self.sel];
        self.lab.render_gen(Family::Gen, self.sel as u32, self.seed, &v.p, &v.c, &b[0]);
        self.cur = self.post.apply(&self.lab, [&b[0], &b[1], &b[2]]);
        self.lab.sync();
        self.render_ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.dirty = false;
    }
    fn render_cpu(&self, w: u32, h: u32) -> Vec<u8> {
        let b = [LabTex::new(&self.gpu, w, h), LabTex::new(&self.gpu, w, h), LabTex::new(&self.gpu, w, h)];
        let v = &self.vals[self.sel];
        self.lab.render_gen(Family::Gen, self.sel as u32, self.seed, &v.p, &v.c, &b[0]);
        let c = self.post.apply(&self.lab, [&b[0], &b[1], &b[2]]);
        b[c].read(&self.gpu)
    }
    fn result(&self) -> Option<&LabTex> {
        self.bufs.as_ref().map(|b| &b[self.cur])
    }
    fn publish(&mut self, cx: &mut TabCtx, create: bool) {
        let Some(t) = self.result() else { return };
        let (w, h) = (t.w, t.h);
        let rgba = t.read(&self.gpu);
        match (create, self.linked.filter(|id| cx.shared.texture(*id).is_some())) {
            (false, Some(id)) => {
                cx.shared.update_texture(id, w, h, rgba);
                self.status = format!("Updated the shared texture ({w}x{h})");
            }
            _ => {
                let nm = if self.name.trim().is_empty() { ui::slug(self.def().name) } else { self.name.trim().to_string() };
                let id = cx.shared.add_texture(&nm, w, h, rgba);
                self.linked = Some(id);
                self.anim.apply_to(id);
                self.status = format!("Created \"{}\" ({w}x{h})", cx.shared.texture(id).map_or("", |t| t.name.as_str()));
            }
        }
    }
    fn apply_target(&mut self, cx: &mut TabCtx, overlay: bool) {
        let Some(tid) = self.target else {
            self.status = "Choose a target texture first".into();
            return;
        };
        let Some((w, h, base)) = cx.shared.texture(tid).map(|t| (t.w, t.h, (*t.rgba).clone())) else { return };
        let px = self.render_cpu(w, h);
        let out = if overlay {
            let mut d = base;
            ui::alpha_over(&mut d, &px);
            d
        } else {
            px
        };
        cx.shared.update_texture(tid, w, h, out);
        self.status = format!(
            "{} \"{}\"",
            if overlay { "Overlaid onto" } else { "Replaced" },
            cx.shared.texture(tid).map_or("", |t| t.name.as_str())
        );
    }
    fn select(&mut self, i: usize) {
        self.sel = i;
        let n = ui::slug(defs::GENS[i].name);
        if self.name == self.auto_name {
            self.name = n.clone();
        }
        self.auto_name = n;
        self.dirty = true;
    }

    fn export_menu(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.dirty {
            self.render();
        }
        theme::section(ui, "Image");
        let s = self.size;
        if crate::theme::btn_any(ui, format!("PNG image…   {s} × {s}")).on_hover_text("Save the texture as a picture").clicked() {
            if let Some(t) = self.result() {
                let px = t.read(&self.gpu);
                ui::save_png(t.w, t.h, &px, &ui::slug(&self.name));
            }
            ui.close();
        }
        let linked = self.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        let (c, u) = project_items(ui, linked.as_deref(), Some(&mut self.auto_update));
        if c {
            self.publish(cx, true);
            ui.close();
        }
        if u {
            self.publish(cx, false);
            ui.close();
        }
        theme::section(ui, "Apply to a texture");
        let names: Vec<(u32, String)> = cx.shared.textures.iter().map(|t| (t.id, format!("{} ({}px)", t.name, t.w))).collect();
        let ov = self.def().overlay;
        let mut go: Option<(u32, bool)> = None;
        crate::theme::enabled_group(ui, !names.is_empty(), "There is nothing to pick yet", |ui| {
            for (overlay, label, tip) in [
                (false, "Replace…", "Render at that texture's size and replace its pixels"),
                (true, "Overlay onto…", "Lay this (it has transparent parts) over that texture"),
            ] {
                if overlay && !ov {
                    continue;
                }
                crate::theme::kit::menu_button(ui, label, |ui| {
                    for (id, n) in &names {
                        let mark = if self.target == Some(*id) { "● " } else { "" };
                        if crate::theme::btn_any(ui, format!("{mark}{n}")).clicked() {
                            go = Some((*id, overlay));
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(tip);
            }
        })
        .response
        .on_disabled_hover_text("No textures in the project yet");
        if let Some((id, overlay)) = go {
            self.target = Some(id);
            self.apply_target(cx, overlay);
            ui.close();
        }
        let name = self.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone())).unwrap_or_else(|| self.name.clone());
        let src = self.bufs.as_ref().map(|b| &b[self.cur]);
        anim_export(ui, &mut self.anim, cx, &self.lab, src, &name);
    }
    fn draw(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        for (kind, payload) in mailbox::take("generate") {
            if kind != "texture" {
                continue;
            }
            if let Some(id) = payload.trim().parse::<u32>().ok().filter(|id| cx.shared.texture(*id).is_some()) {
                self.target = Some(id);
                self.status = format!(
                    "\"{}\" is the target: pick a generator, then Export > Replace (or Overlay)",
                    cx.shared.texture(id).map_or("", |t| t.name.as_str())
                );
            }
        }
        self.thumbs.new_frame();
        if self.linked.is_some_and(|id| cx.shared.texture(id).is_none()) {
            self.linked = None;
            self.anim.target = None;
        }
        let mut released = false;
        let w = ui.available_width();
        let linked = self.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        let mut exp = None;
        theme::top_bar(
            ui,
            "generate",
            |ui| {
                name_field(ui, &mut self.name);
                linked_chip(ui, linked.as_deref(), self.auto_update);
            },
            |ui| {
                exp = Some(theme::primary_button(
                    ui,
                    "export",
                    "Export",
                    "Save a PNG, add it to the project's textures, apply it to a texture, or export the animation",
                ));
            },
        );
        if let Some(r) = exp {
            crate::theme::export_window(&r, |ui| {
                self.export_menu(ui, cx);
            });
        }
        egui::Panel::left("gen_list").default_size((w * 0.17).clamp(180.0, 250.0)).size_range(160.0..=320.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (g, title) in [(Group::Noise, "Noise"), (Group::Foliage, "Foliage cards"), (Group::Surfaces, "Surfaces")] {
                            theme::section(ui, title);
                            for (i, d) in defs::GENS.iter().enumerate().filter(|(_, d)| d.group == g) {
                                let vals = Vals::new(d.params, d.colors);
                                let tex = self
                                    .thumbs
                                    .get(&self.rs, &self.lab, d.id, |t| self.lab.render_gen(Family::Gen, i as u32, 1, &vals.p, &vals.c, t));
                                if ui::thumb_row(ui, tex, d.name, i == self.sel).clicked() {
                                    self.select(i);
                                }
                            }
                        }
                    });
                })
            },
        );
        egui::Panel::right("gen_right").default_size((w * 0.24).clamp(250.0, 330.0)).size_range(230.0..=400.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let d = self.def();
                        inspector_title(ui, d.name);
                        ui.horizontal_wrapped(|ui| {
                            if theme::quiet_button(ui, "New seed", "Same settings, another random variation").clicked() {
                                self.seed = 1 + (ui::rand01(&mut self.rng) * 9998.0) as u32;
                                self.dirty = true;
                                released = true;
                            }
                            if theme::quiet_button(ui, "Randomize", "Random settings").clicked() {
                                let sel = self.sel;
                                let mut rng = self.rng;
                                self.vals[sel].randomize(d.params, &[], &mut rng);
                                self.rng = rng;
                                self.dirty = true;
                                released = true;
                            }
                            if theme::quiet_button(ui, "Reset", "Back to the generator's defaults").clicked() {
                                self.vals[self.sel] = Vals::new(d.params, d.colors);
                                self.dirty = true;
                                released = true;
                            }
                        });
                        theme::section(ui, "Output");
                        ui.horizontal(|ui| {
                            ui.label("Size");
                            if ui::size_combo(ui, &self.gpu.device, "gen_size", &mut self.size, |s| format!("{s} × {s}")) {
                                self.dirty = true;
                            }
                            ui.label("Seed");
                            if ui.add(theme::drag_value(&mut self.seed).range(1..=99999)).changed() {
                                self.dirty = true;
                                released = true;
                            }
                        });
                        theme::section(ui, "Parameters");
                        let ch = ui::params_ui(ui, d.params, d.colors, &mut self.vals[self.sel]);
                        self.dirty |= ch.changed;
                        released |= ch.released;
                        if d.alpha {
                            ui::hint(ui, "Has transparent areas (cutout card): previewed over a checker.");
                        }
                        if d.overlay {
                            ui::hint(ui, "Overlay: Export > Overlay onto… lays it over a texture instead of replacing it.");
                        }
                        ui.add_space(6.0);
                        theme::kit::Fold::new("Post effects").default_open(self.show_post).show(ui, |ui| {
                            let ch = self.post.ui(ui);
                            self.dirty |= ch.changed;
                            released |= ch.released;
                        });
                        theme::kit::Fold::new("Animation").default_open(false).show(ui, |ui| {
                            anim_ui(ui, &mut self.anim);
                        });
                    });
                })
            },
        );
        if self.dirty {
            self.render();
        }
        anim_tick(ui, &mut self.anim);
        let s = self.size;
        let info = if theme::dev() {
            format!("{s} × {s} · seed {} · {:.1} ms GPU", self.seed, self.render_ms)
        } else {
            format!("{s} × {s} · seed {}", self.seed)
        };
        egui::CentralPanel::default().frame(stage_frame()).show(ui, |ui| {
            view_bar(
                ui,
                |ui| {
                    toggle(ui, &mut self.tile, "Tiled 3 × 3", "Repeat the texture to check that it tiles");
                    toggle(ui, &mut self.cube_on, "3D cube", "Show it on a cube (drag to turn)");
                },
                &info,
            );
            let (rs, lab, graph, at) = (&self.rs, &self.lab, self.anim.graph.as_ref(), self.anim.t);
            let reps = if self.tile { 3 } else { 1 };
            let (pv, cube, o) = (&mut self.preview, &mut self.cube, &mut self.cube_o);
            if let Some(b) = &self.bufs {
                let t = &b[self.cur];
                stage(
                    ui,
                    self.cube_on,
                    |ui, side| {
                        pv.show(ui, rs, lab, t, &PrevOpts { reps, t: at, ..Default::default() }, graph, side);
                    },
                    |ui, cw| cube.column(ui, rs, lab, t, graph, at, o, cw),
                );
            }
        });
        if released && self.auto_update && self.linked.is_some() {
            if self.dirty {
                self.render();
            }
            self.publish(cx, false);
            self.status.clear();
        }
        flush_status(&mut self.status);
    }
}

pub(super) fn stage_frame() -> egui::Frame {
    egui::Frame::NONE.fill(theme::BACKGROUND).inner_margin(egui::Margin::symmetric(12, 6))
}
pub(super) fn name_field(ui: &mut egui::Ui, name: &mut String) {
    ui.add(
        crate::theme::kit::TextEdit::singleline(name)
            .desired_width(170.0)
            .hint_text("name")
            .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())),
    )
    .on_hover_text("Name of the texture: used for exported files and in the project");
}
pub(super) fn linked_chip(ui: &mut egui::Ui, linked: Option<&str>, live: bool) {
    let Some(l) = linked else { return };
    ui.label(egui::RichText::new(format!("●  In project as \"{l}\"")).size(crate::theme::text::BODY).color(if live {
        theme::SUCCESS
    } else {
        theme::TEXT_MUTED
    }))
    .on_hover_text(if live {
        "Changes update this project texture when you let go of a slider"
    } else {
        "Linked to this project texture. Export > Update sends changes"
    });
}
pub(super) fn inspector_title(ui: &mut egui::Ui, t: &str) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(t).size(crate::theme::text::HEADING).color(theme::TEXT).family(theme::semibold()));
}
pub(super) fn toggle(ui: &mut egui::Ui, on: &mut bool, text: &str, tip: &str) -> egui::Response {
    let r = ui.add(crate::theme::kit::Button::selectable(*on, text).min_size(egui::vec2(0.0, 24.0))).on_hover_text(tip);
    if r.clicked() {
        *on = !*on;
    }
    r
}
pub(super) fn view_bar(ui: &mut egui::Ui, left: impl FnOnce(&mut egui::Ui), info: &str) {
    // Several views can be on screen: each keeps its own widths.
    let id = format!("view_bar {:?}", ui.scope_id());
    theme::bar(
        ui,
        &id,
        theme::size::CONTROL,
        theme::Slots {
            left: Some(Box::new(|ui| {
                ui.set_height(28.0);
                ui.spacing_mut().item_spacing.x = 4.0;
                left(ui);
            })),
            centre: None,
            right: Some(Box::new(|ui| {
                ui.label(egui::RichText::new(info).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            })),
        },
    );
    ui.add_space(4.0);
}
pub(super) fn stage(ui: &mut egui::Ui, cube: bool, flat: impl FnOnce(&mut egui::Ui, f32), col: impl FnOnce(&mut egui::Ui, f32)) {
    let av = ui.available_size();
    let cw = if cube { (av.x * 0.32).clamp(180.0, 340.0) } else { 0.0 };
    let gap = if cube { 16.0 } else { 0.0 };
    let side = ((av.x - cw - gap).min(av.y) - 8.0).max(48.0);
    crate::wallpaper::exclude(egui::Rect::from_center_size(
        ui.available_rect_before_wrap().center() - egui::vec2((cw + gap) * 0.5, 0.0),
        egui::vec2(side, side),
    ));
    ui.horizontal_top(|ui| {
        ui.add_space(((av.x - side - cw - gap) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.add_space(((av.y - side) / 2.0 - 4.0).max(0.0));
            flat(ui, side);
        });
        if cube {
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.add_space(((av.y - cw - 60.0) / 2.0).max(0.0));
                col(ui, cw);
            });
        }
    });
}
pub(super) fn project_items(ui: &mut egui::Ui, linked: Option<&str>, auto: Option<&mut bool>) -> (bool, bool) {
    theme::section(ui, "Project texture");
    let c =
        crate::theme::btn(ui, "Add as a new texture").on_hover_text("Paint, Model, Nodes and the other modules can then use it").clicked();
    let mut u = false;
    if let Some(l) = linked {
        u = crate::theme::btn_any(ui, format!("Update \"{l}\""))
            .on_hover_text("Send the current result into the texture added before")
            .clicked();
        if let Some(a) = auto {
            crate::theme::kit::checkbox(ui, a, "Keep it updated while I tweak");
        }
    }
    (c, u)
}
pub(super) fn anim_ui(ui: &mut egui::Ui, a: &mut AnimPanel) {
    use crate::texgen::anim;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for (k, label, desc) in anim::EFFECTS {
            if crate::theme::kit::selectable_label(ui, a.o.kind == *k, *label).on_hover_text(*desc).clicked() {
                a.o.kind = (*k).into();
                changed = true;
            }
        }
    });
    ui::hint(ui, anim::EFFECTS.iter().find(|e| e.0 == a.o.kind).map_or("", |e| e.2));
    let k = a.o.kind.clone();
    if k != "none" {
        if k != "flipbook" {
            changed |= ui::simple_slider(ui, "speed", &mut a.o.speed, 0.1, 4.0, 0.05).changed;
        }
        if ["water", "pulse", "flicker", "blink", "breathe"].contains(&k.as_str()) {
            changed |= ui::simple_slider(ui, "strength", &mut a.o.strength, 0.05, 1.0, 0.05).changed;
        }
        if k == "scroll" {
            ui.label(egui::RichText::new("direction").small());
            egui::Grid::new("qa_dir").spacing([2.0, 2.0]).show(ui, |ui| {
                for (i, (dx, dy, ch)) in [
                    (-1, -1, "NW"),
                    (0, -1, "N"),
                    (1, -1, "NE"),
                    (-1, 0, "W"),
                    (0, 0, "·"),
                    (1, 0, "E"),
                    (-1, 1, "SW"),
                    (0, 1, "S"),
                    (1, 1, "SE"),
                ]
                .iter()
                .enumerate()
                {
                    if ui
                        .add_sized([30.0, 22.0], crate::theme::kit::Button::new(*ch).selected(a.o.dir_x == *dx && a.o.dir_y == *dy))
                        .clicked()
                        && (*dx != 0 || *dy != 0)
                    {
                        a.o.dir_x = *dx;
                        a.o.dir_y = *dy;
                        changed = true;
                    }
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
        }
        if k == "spin" {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::kit::selectable_label(ui, a.o.spin >= 0.0, "clockwise").clicked() {
                    a.o.spin = 1.0;
                    changed = true;
                }
                if crate::theme::kit::selectable_label(ui, a.o.spin < 0.0, "counter").clicked() {
                    a.o.spin = -1.0;
                    changed = true;
                }
            });
        }
        if k == "flipbook" {
            ui.horizontal_wrapped(|ui| {
                ui.label("cols");
                changed |= ui.add(theme::drag_value(&mut a.o.cols).range(1..=16)).changed();
                ui.label("rows");
                changed |= ui.add(theme::drag_value(&mut a.o.rows).range(1..=16)).changed();
                ui.label("fps");
                changed |= ui.add(theme::drag_value(&mut a.o.fps).range(0.5..=60.0)).changed();
            });
            ui::hint(ui, "Frames are read left-to-right, top-to-bottom from the texture (a sprite sheet).");
        }
    }
    if changed {
        a.rebuild();
    }
    if a.graph.is_some() {
        ui.horizontal(|ui| {
            if crate::theme::btn_any(ui, if a.playing { "Pause" } else { "Play" }).clicked() {
                a.playing = !a.playing;
            }
            if crate::theme::btn(ui, "Restart").clicked() {
                a.t = 0.0;
            }
            ui.label(egui::RichText::new(format!("{:.1} s", a.t)).color(theme::TEXT_MUTED));
        });
        if a.target.is_none() {
            ui::hint(ui, "Attached to the texture when you add it to the project (Export).");
        } else if crate::theme::kit::link(ui, "Fine-tune it in Nodes").on_hover_text("Edit this animation as a node graph").clicked() {
            crate::modules::request_tab("nodes");
        }
    }
}
pub(super) fn anim_tick(ui: &egui::Ui, a: &mut AnimPanel) {
    if a.graph.is_some() && a.playing {
        a.t += ui.input(|i| i.stable_dt).min(0.1);
        ui.ctx().request_repaint();
    }
}
pub(super) fn anim_export(ui: &mut egui::Ui, a: &mut AnimPanel, cx: &mut TabCtx, lab: &Lab, src: Option<&LabTex>, name: &str) {
    use crate::texgen::animenc::{self, Format};
    let (Some(g), Some(s)) = (a.graph.clone(), src) else { return };
    theme::section(ui, "Animation");
    let n = if name.is_empty() { "anim" } else { name };
    flip_settings(ui, &mut a.flip, &mut a.out_fps);
    if crate::theme::btn(ui, "Sprite sheet PNG…").on_hover_text("Every frame of one loop in a grid").clicked() {
        let sh = lab.bake_flipbook(s, &g, a.flip.cols, a.flip.rows, a.flip.frame_px, a.flip.duration);
        let px = sh.read(&lab.gpu);
        ui::save_png(sh.w, sh.h, &px, &format!("{}_sheet", ui::slug(n)));
        ui.close();
    }
    if crate::theme::btn(ui, "Add sprite sheet to the project").on_hover_text("As a new project texture").clicked() {
        let sh = lab.bake_flipbook(s, &g, a.flip.cols, a.flip.rows, a.flip.frame_px, a.flip.duration);
        let px = sh.read(&lab.gpu);
        cx.shared.add_texture(&format!("{n}_flipbook"), sh.w, sh.h, px);
        notify(Level::Success, format!("Added {n}_flipbook ({}×{})", sh.w, sh.h));
        ui.close();
    }
    for f in Format::ALL.into_iter().filter(|f| animenc::video_available(*f)) {
        if crate::theme::btn_any(ui, format!("{}…", f.label()))
            .on_hover_text("One loop as an animated image or video, transparent where the format allows")
            .clicked()
        {
            if let Some(m) = animenc::save_texture_anim(&lab.gpu, s, &g, &ui::slug(n), a.flip.frame_px, a.out_fps, a.flip.duration, f) {
                notify(Level::guess(&m), m);
            }
            ui.close();
        }
    }
}
pub(super) fn flip_settings(ui: &mut egui::Ui, f: &mut FlipSettings, fps: &mut f32) {
    ui.horizontal(|ui| {
        ui.label("Frames");
        ui.add(theme::drag_value(&mut f.cols).range(1..=16));
        ui.label("×");
        ui.add(theme::drag_value(&mut f.rows).range(1..=16));
        ui.label("Loop");
        ui.add(theme::drag_value(&mut f.duration).range(0.1..=30.0).speed(0.05).suffix(" s"));
    });
    ui.horizontal(|ui| {
        ui.label("Frame px");
        for n in [64u32, 128, 256, 512] {
            if crate::theme::kit::selectable_label(ui, f.frame_px == n, n.to_string()).clicked() {
                f.frame_px = n;
            }
        }
        ui.label("fps");
        ui.add(theme::drag_value(fps).range(1.0..=60.0));
    });
}
impl Tab for GenerateTab {
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        crate::auto_export::picture(cx.shared, self.linked, stem).into_iter().collect()
    }
    fn id(&self) -> &'static str {
        "generate"
    }
    fn shell_undo(&self) -> bool {
        true
    }
    fn help(&self) -> &'static str {
        "Click a generator - pick it\nDrag a slider - live re-render (release updates the linked texture)\nDouble-click a slider value - type a number\nDrag inside the 3D cube - rotate it"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.draw(ui, cx);
    }
    fn loaded(&self) -> bool {
        self.bufs.is_some()
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let st = State {
            gen_id: self.def().id.into(),
            size: self.size,
            seed: self.seed,
            vals: defs::GENS.iter().enumerate().map(|(i, d)| (d.id.to_string(), self.vals[i].clone())).collect(),
            post: Some(self.post.clone()),
            tile: self.tile,
            name: self.name.clone(),
            linked: self.linked,
            auto_update: self.auto_update,
            quick: Some(self.anim.o.clone()),
            flip: Some(self.anim.flip.clone()),
        };
        serde_json::to_vec_pretty(&st).map(|b| vec![("state.json".to_string(), b)]).unwrap_or_default()
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let Some(st) = entries.get("state.json").and_then(|b| crate::project::parse::<State>(b)) else { return };
        if let Some(i) = defs::GENS.iter().position(|d| d.id == st.gen_id) {
            self.sel = i;
        }
        self.size = if st.size >= 16 { ui::fit_size(&self.gpu.device, st.size) } else { 512 };
        self.seed = st.seed.max(1);
        self.tile = st.tile;
        self.name = st.name;
        self.linked = st.linked;
        self.auto_update = st.auto_update;
        for (i, d) in defs::GENS.iter().enumerate() {
            if let Some(v) = st.vals.get(d.id) {
                let mut v = v.clone();
                v.fit(d.params, d.colors);
                self.vals[i] = v;
            }
        }
        if let Some(mut p) = st.post {
            p.fix();
            self.post = p;
        }
        if let Some(q) = st.quick {
            self.anim.o = q;
        }
        if let Some(f) = st.flip {
            self.anim.flip = f;
        }
        self.anim.set_target(self.linked);
        self.auto_name = String::new();
        self.dirty = true;
        self.bufs = None;
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        let bench = LabTex::new(&self.gpu, 2048, 2048);
        let mut worst = (0.0f32, "");
        for (i, d) in defs::GENS.iter().enumerate() {
            let v = Vals::new(d.params, d.colors);
            let t0 = std::time::Instant::now();
            for _ in 0..3 {
                self.lab.render_gen(Family::Gen, i as u32, 1, &v.p, &v.c, &bench);
                self.lab.sync();
            }
            let ms = t0.elapsed().as_secs_f32() * 1000.0 / 3.0;
            if ms > worst.0 {
                worst = (ms, d.name);
            }
            println!("bench 2048x2048 {:<28} {:>7.2} ms", d.name, ms);
        }
        println!("bench worst: {} {:.2} ms", worst.1, worst.0);
        self.size = 1024;
        self.sel = defs::GENS.iter().position(|d| d.id == "n_marble").unwrap();
        self.seed = 7;
        self.vals[self.sel].p[1] = 4.0;
        self.post.steps.iter_mut().find(|s| s.id == "hsb").unwrap().on = true;
        self.post.steps.iter_mut().find(|s| s.id == "hsb").unwrap().vals.p[1] = 25.0;
        self.render();
        self.publish(cx, true);
        self.o_quick("water");
        self.sel = defs::GENS.iter().position(|d| d.id == "brick").unwrap();
        self.name = "brick".into();
        self.dirty = true;
        self.render();
        self.publish(cx, true);
        self.o_quick("scroll");
        let g = self.anim.graph.clone().unwrap();
        let src = self.result().unwrap();
        let t0 = std::time::Instant::now();
        let sheet = self.lab.bake_flipbook(src, &g, 4, 4, 256, 2.0);
        let px = sheet.read(&self.gpu);
        if let Ok(dir) = crate::dev_env("KILN_OUT") {
            for f in [crate::texgen::animenc::Format::Gif, crate::texgen::animenc::Format::Apng] {
                let t0 = std::time::Instant::now();
                match crate::texgen::animenc::texture_anim_tex(&self.gpu, src, &g, 128, 12.0, 2.0, f) {
                    Ok(b) => {
                        let _ = std::fs::write(format!("{dir}/brick_scroll.{}", f.ext().replace("png", "apng.png")), &b);
                        println!("{} export: {} bytes in {:.0} ms", f.label(), b.len(), t0.elapsed().as_secs_f32() * 1000.0);
                    }
                    Err(e) => println!("{} export failed: {e}", f.label()),
                }
            }
        }
        println!("flipbook 1024x1024 sheet baked + read in {:.1} ms ({} bytes)", t0.elapsed().as_secs_f32() * 1000.0, px.len());
        let id = cx.shared.add_texture("brick_scroll_flipbook", sheet.w, sheet.h, px);
        println!("flipbook shared id {id}");
        self.sel = defs::GENS.iter().position(|d| d.id == "f_leaves").unwrap();
        self.size = 512;
        self.dirty = true;
        self.tile = true;
        self.post.steps.iter_mut().find(|s| s.id == "hsb").unwrap().on = false;
        self.render();
        self.sel = defs::GENS.iter().position(|d| d.id == "n_lava").unwrap();
        self.dirty = true;
        self.cube_on = !cfg!(test);
        self.cube.yaw = 0.9;
        println!("scenario: shared textures = {}", cx.shared.textures.len());
    }
}
impl GenerateTab {
    fn o_quick(&mut self, kind: &str) {
        self.anim.o.kind = kind.into();
        self.anim.rebuild();
        if let Some(id) = self.linked {
            self.anim.apply_to(id);
        }
    }
}
