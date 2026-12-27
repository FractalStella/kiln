use crate::gfx::rig2d::{
    mesh_carry::{MeshData, carry_mesh},
    tree::Spot,
};
use crate::modules::rig::key_lists::RIG;
use crate::modules::{Tab, TabCtx};
use crate::theme;
use crate::{export, gfx::rig2d::doc::*, gfx::rig2d::model::*, gfx::rig2d::rig::*, gpu::*, import, texgen::animenc::Format};
use eframe::{egui, egui_wgpu, wgpu};
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
};
mod assets;
mod attach;
mod bend_inspector;
use crate::gfx::rig2d::bend;
mod bonesui;
mod camera;
mod canvas;
use canvas::{turn_from, wrap_deg};
mod chain;
mod chrome;
mod curves;
mod docks;
mod dope;
mod drive_detail;
mod drive_ui;
mod events;
mod exportui;
use crate::gfx::rig2d::ext;
pub mod fx_layers;
mod fx_tracks;
mod history;
mod holes;
mod images;
mod inspector;
mod keyops;
use crate::gfx::rig2d::liquid;
use crate::gfx::rig2d::liquid2;
mod liquid2ui;
mod lists;
mod mask_ui;
use crate::gfx::rig2d::masks;
mod meshui;
mod minipv;
mod multi;
mod opacity;
mod playback;
mod qa;
mod qol;
pub mod save;
mod scenario;
mod scene_tracks;
pub mod scene_ui;
mod selection;
mod smartsel;
mod snap;
use snap::RigSnap;
mod switch;
mod sync;
pub mod text;
mod timeline;
mod tool_cards;
mod tools;
mod visib;
mod x2;
mod x2ui;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Bone,
    Mesh,
    Weights,
    Pivot,
    Liquid,
    Mask,
    Hole,
    Text,
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Setup,
    Animate,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Node(Id),
    Bone(u32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel {
    None,
    Node(Id),
    Bone(u32),
}
enum Drag {
    Pan,
    Move { t: Target, w0: V2, x0: f32, y0: f32, pw: Aff },
    Rot { t: Target, rot0: f32, a0: f32 },
    Scale { t: Target, sx0: f32, sy0: f32, d0: f32 },
    BoneHead { id: u32 },
    BoneTail { id: u32, rot0: f32, a0: f32 },
    BoneSpin { id: u32, rot0: f32, a0: f32 },
    Ik { id: u32 },
    BoneDraw { head: V2, tail: V2, parent: Option<u32> },
    Mesh(meshui::MDrag),
    Paint,
    Ext,
    Group(selection::GroupDrag),
    Band,
    Pivot { id: Id, w: V2 },
}

pub struct Rig2d {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    comp: Compositor,
    tex_id: Option<egui::TextureId>,
    clean: bool,
    mini: minipv::Mini,
    pick_rx: Option<mpsc::Receiver<Option<PathBuf>>>,
    ectx: Option<egui::Context>,
    text_edit: Option<Id>,
    text_drag: bool,
    text_focus: bool,
    text_preset: String,
    font_query: String,
    doc: Option<Doc>,
    dirty: bool,
    view: crate::ui::canvas2d::View2D,
    sel: Sel,
    tool: Tool,
    mode: Mode,
    anim: Option<u32>,
    t: f32,
    playing: bool,
    fx_on: bool,
    show_bones: bool,
    show_mesh: bool,
    opts: ImportOpts,
    status: String,
    loading: Option<(PathBuf, mpsc::Receiver<anyhow::Result<ImpDoc>>)>,
    drag: Option<Drag>,
    pose: Option<Pose>,
    layer_world: Vec<(Id, Vec<V2>)>,
    x: timeline::Ext,
    soft: f32,
    sharp: f32,
    undo: Vec<String>,
    redo: Vec<String>,
    ppu: f32,
    cutout: bool,
    sheet_scale: f32,
    last_frame: std::time::Instant,
    space: bool,
    /// Space went down and nothing was dragged since: letting go of it plays or pauses.
    space_tap: bool,
    /// Tells this tab from the other Rig tabs.
    serial: u64,
    /// The frame it was last drawn in.
    drawn: u64,
    onion: bool,
    onion_n: u32,
    onion_a: f32,
    wp_bone: Option<u32>,
    wp_mode: u8,
    wp_radius: f32,
    wp_strength: f32,
    snap_cache: std::cell::RefCell<Option<(u64, Arc<RigSnap>)>>,
    /// (history step, when, revision): the last answer of `revision`.
    rev_cache: std::cell::Cell<Option<(u64, std::time::Instant, u64)>>,
    ext_ui: tools::ExtUi,
    multi: selection::Multi,
    dr: drive_ui::DriveUi,
    panels: docks::State,
    sc: scene_ui::State,
    /// The pictures of the Look panel, drawn when it first opens.
    looks: Option<crate::screenfx::filter::Previews>,
    qa: qa::Qa,
    ex: exportui::ExportUi,
    /// The name of the rig's own file, once it has one (`note_file`).
    file: Option<String>,
}

/// What shows where the picture is see-through: the panel's own colour, as the compositor takes it.
fn backdrop() -> [f32; 3] {
    let c = theme::BACKGROUND;
    [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0)
}
fn accent() -> Color32 {
    theme::ACCENT
}

impl Rig2d {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let (gpu, rs) = (gpu.clone(), rs.clone());
        let comp = Compositor::new(&gpu);
        procs::init(&gpu);
        Self {
            gpu,
            rs,
            comp,
            tex_id: None,
            clean: false,
            mini: Default::default(),
            pick_rx: None,
            ectx: None,
            text_edit: None,
            text_drag: false,
            text_focus: false,
            text_preset: "Speech".into(),
            font_query: String::new(),
            doc: None,
            dirty: false,
            view: crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::TopLeft, 0.25, 0.01, 64.0).rate(0.0015),
            sel: Sel::None,
            tool: Tool::Select,
            mode: Mode::Setup,
            anim: None,
            t: 0.0,
            playing: false,
            fx_on: true,
            show_bones: true,
            show_mesh: false,
            opts: ImportOpts::default(),
            status: "Open a .clip, .psd or image (Ctrl+O) or drop it on the window".into(),
            loading: None,
            drag: None,
            pose: None,
            layer_world: vec![],
            x: Default::default(),
            soft: 90.0,
            sharp: 2.0,
            undo: vec![],
            redo: vec![],
            ppu: 100.0,
            cutout: false,
            sheet_scale: 1.0,
            last_frame: std::time::Instant::now(),
            space: false,
            space_tap: false,
            serial: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            drawn: 0,
            onion: false,
            onion_n: 1,
            onion_a: 0.35,
            wp_bone: None,
            wp_mode: 0,
            wp_radius: 40.0,
            wp_strength: 0.35,
            snap_cache: Default::default(),
            rev_cache: Default::default(),
            ext_ui: Default::default(),
            multi: Default::default(),
            dr: Default::default(),
            panels: Default::default(),
            sc: Default::default(),
            looks: None,
            qa: Default::default(),
            ex: Default::default(),
            file: None,
        }
    }
    fn start_open(&mut self, path: PathBuf) {
        let (tx, rx) = mpsc::channel();
        let p = path.clone();
        let o = self.opts;
        std::thread::spawn(move || {
            let _ = tx.send(import::open(&p, &o));
        });
        self.status = format!("Loading {}…", path.display());
        self.loading = Some((path, rx));
    }
    fn poll_loading(&mut self) {
        self.record_export();
        if let Some(rx) = &self.pick_rx {
            match rx.try_recv() {
                Ok(Some(p)) => {
                    self.pick_rx = None;
                    if self.doc.is_some() {
                        self.ask_open(p);
                    } else {
                        self.start_open(p);
                    }
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => self.pick_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some((path, rx)) = &self.loading else { return };
        let res = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("the importer stopped unexpectedly (the file may be corrupt)")),
        };
        let path = path.clone();
        self.loading = None;
        match res {
            Ok(imp) => {
                let mut doc = Doc::from_import(&self.gpu, imp);
                doc.follow_file(&path, self.opts);
                let (mut l, mut g) = (0, 0);
                for n in &doc.nodes {
                    match n.kind {
                        Kind::Layer(_) => l += 1,
                        Kind::Group { .. } => g += 1,
                    }
                }
                self.status = crate::util::text::pl(format!(
                    "{}: {} × {} px, {} layer(s), {} group(s){}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    doc.width,
                    doc.height,
                    l,
                    g,
                    if doc.notes.is_empty() { String::new() } else { crate::pl(format!(" · {} note(s)", doc.notes.len())) }
                ));
                self.take_doc(doc);
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }
    /// Puts another rig in the tab: nothing of the one before (history, selection, pose, time) stays.
    fn take_doc(&mut self, doc: Doc) {
        self.cancel_drag();
        // Whatever was still being read for the rig before must not land in this one.
        self.loading = None;
        (self.pick_rx, self.multi.img_rx, self.multi.img_load) = (None, None, None);
        self.multi.undo_rev += 1;
        self.undo.clear();
        self.redo.clear();
        self.undo.push(doc.snapshot());
        self.anim = doc.anims.first().map(|a| a.id);
        self.doc = Some(doc);
        self.sel = Sel::None;
        self.wp_bone = None;
        self.text_edit = None;
        self.ext_ui.sel_mask = None;
        self.ex.new_rig();
        self.unpick_all();
        self.dr.on_restore();
        self.prune_multi();
        self.dirty = true;
        self.view.request_fit();
        self.t = 0.0;
        self.mode = Mode::Setup;
        self.playing = false;
        bump_rev();
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        self.ectx = Some(ctx.clone());
        fx_tracks::owned_by(self.serial);
        // The pose caches are shared by all rigs: after time out of sight, another rig's may be in them.
        let frame = ctx.cumulative_frame_nr();
        if frame > self.drawn + 1 {
            bump_rev();
        }
        self.drawn = frame;
        self.poll_loading();
        let now = std::time::Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        if self.loading.is_some() {
            ctx.request_repaint();
        }
        if self.playing {
            self.advance(dt);
            ctx.request_repaint();
            self.dirty = true;
        }
        if let Some(doc) = self.doc.as_mut() {
            let want = if self.ext_ui.liq_preview && !(self.mode == Mode::Animate || self.playing) && !doc.ext.liquids.is_empty() {
                if self.ext_ui.liq_play {
                    self.ext_ui.liq_t += dt;
                    ctx.request_repaint();
                }
                Some(self.ext_ui.liq_t)
            } else {
                None
            };
            if doc.ext.preview_t != want {
                doc.ext.preview_t = want;
                self.dirty = true;
            } else if want.is_some() && self.ext_ui.liq_play {
                self.dirty = true;
            }
        }
        self.poll_images();
        let typing = crate::theme::keys_taken(ctx);
        let modal = self.multi.confirm || self.qa.import_open || !self.qa.open_ask.is_empty();
        self.multi.mods = ctx.input(|i| i.modifiers);
        if !typing && !modal {
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) && !self.multi.tl_hover {
                self.select_all_layers();
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
                self.duplicate_selection();
            }
            if ctx.input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::I)) {
                self.import_images_dialog(ctx);
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::G)) {
                self.group_selection();
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
                if ctx.input(|i| i.modifiers.shift) { self.do_redo() } else { self.do_undo() }
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y)) {
                self.do_redo();
            }
            let k = |key| ctx.input(|i| i.key_pressed(key) && !i.modifiers.command);
            if k(egui::Key::Q) {
                self.tool = Tool::Select
            }
            if k(egui::Key::B) {
                self.set_tool(Tool::Bone)
            }
            if k(egui::Key::M) {
                self.tool = Tool::Mesh
            }
            if k(egui::Key::O) {
                self.tool = Tool::Pivot
            }
            if !self.qa.simple {
                if k(egui::Key::W) {
                    self.set_tool(Tool::Weights)
                }
                if k(egui::Key::L) {
                    self.set_tool(Tool::Liquid)
                }
                if k(egui::Key::K) {
                    self.set_tool(Tool::Mask)
                }
                if k(egui::Key::J) {
                    self.set_tool(Tool::Hole)
                }
                if k(egui::Key::T) {
                    self.set_tool(Tool::Text)
                }
            }
            if k(egui::Key::H) && !self.multi.tl_hover {
                self.clean = !self.clean;
            }
            if k(egui::Key::P) {
                self.panels.flip = Some(docks::PREVIEW);
            }
            if k(egui::Key::Enter) && self.is_ext_tool() {
                self.ext_enter();
            }
            if ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, repeat: false, modifiers, .. } if !modifiers.command && !modifiers.alt))) { self.set_mode(if self.mode == Mode::Setup { Mode::Animate } else { Mode::Setup }); }
            for (n, key) in [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ]
            .into_iter()
            .enumerate()
            {
                if k(key) && self.quick_switch(n + 1) {
                    break;
                }
            }
            // Space also pans while dragging, so it plays only when let go without a drag.
            if k(egui::Key::Space) && !self.space {
                self.space_tap = true;
            }
            if k(egui::Key::F) {
                self.view.request_fit();
            }
            if k(egui::Key::I) {
                if ctx.input(|i| i.modifiers.shift) {
                    self.key_all();
                } else {
                    self.key_selected();
                }
            }
            if k(egui::Key::Delete) || k(egui::Key::Backspace) {
                if self.xkey_delete() {
                } else {
                    self.delete_pressed();
                }
            }
            if k(egui::Key::R) && !ctx.input(|i| i.modifiers.shift) {
                self.begin_reparent();
            }
            self.qol_keys(ctx);
            if crate::theme::esc_heard(ctx) {
                if self.qa.reparent.take().is_some() {
                    self.status = "Re-parent cancelled".into();
                } else if self.sc.cam_view {
                    self.sc.cam_view = false;
                    self.dirty = true;
                } else if self.ext_cancel() {
                } else if self.tool == Tool::Bone && matches!(self.sel, Sel::Bone(_)) {
                    self.sel_only(Sel::None);
                    self.status = "Chain ended: the next bone you draw starts a new root (Esc again leaves the Bone tool)".into();
                } else if self.tool != Tool::Select {
                    self.tool = Tool::Select
                } else {
                    self.sel = Sel::None
                }
            }
        }
        let (space, pointer) = ctx.input(|i| (i.key_down(egui::Key::Space), i.pointer.any_down()));
        self.space = space;
        if pointer {
            self.space_tap = false;
        }
        if self.space_tap && !space {
            self.space_tap = false;
            self.toggle_play();
        }
        fx_layers::tick(self, ctx);
        {
            let posing = matches!(
                self.drag,
                Some(
                    Drag::BoneHead { .. }
                        | Drag::BoneTail { .. }
                        | Drag::BoneSpin { .. }
                        | Drag::Ik { .. }
                        | Drag::Move { t: Target::Bone(_), .. }
                        | Drag::Rot { t: Target::Bone(_), .. }
                )
            );
            let want = self.x.phys_on && !posing;
            if crate::gfx::rig2d::rig::phys::enabled() != want {
                crate::gfx::rig2d::rig::phys::set_enabled(want);
                self.dirty = true;
            }
            crate::gfx::rig2d::rig::phys::set_pose_test(if self.pose_t() < 0.0 { self.wp_bone.map(|b| (b, self.x.wp_bend)) } else { None });
        }
        if let Some(b) = Some(self.sel_items().1).filter(|b| !b.is_empty()) {
            self.qa.last_bones = b;
        } else if self.sel == Sel::None {
            self.qa.last_bones.clear();
        }
        self.sync_tick(ctx);
        self.weights_prepare();
        self.drive_tick();
        if self.pose.is_none() || self.dirty {
            if self.dirty {
                self.recompose();
            } else {
                self.refresh_pose();
            }
        }

        self.multi.tl_hover = false;
        self.multi.scene_hover = false;
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::BACKGROUND);
        crate::ui::open_items::files(ui, "bone");
        self.toolbar(ui);
        self.options_row(ui);
        self.status_bar(ui);
        egui::Panel::left("rig_tool_column")
            .exact_size(theme::rail_width(ctx, chrome::RAIL))
            .resizable(false)
            .frame(theme::flush_dock())
            .show(ui, |ui| self.tool_rail(ui));
        self.docks_ui(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BACKGROUND).inner_margin(egui::Margin::same(5)))
            .show(ui, |ui| self.canvas(ui));
        self.confirm_dialog(ctx);
        self.open_ask_dialog(ctx);
        self.import_dialog(ctx);
        self.poll_export();
        if self.dirty {
            ctx.request_repaint();
        }
    }

    /// The project's file is that of the module on screen, and Assets asks for this rig from others too, so its name is
    /// kept here.
    fn note_file(&mut self) {
        self.file = crate::modules::project_path().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()));
    }
    /// What the rig is called: like its file, before that like the picture it was made from.
    fn rig_name(&self) -> String {
        self.file.clone().or_else(|| self.doc.as_ref()?.title()).unwrap_or_else(|| "rig".into())
    }
    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.pick_rx.is_none() {
            self.pick_rx = Some(crate::modules::dialog_thread(ctx, || {
                crate::ui::files::Dialog::new()
                    .add_filter("Layered images and rigs", &["clip", "psd", "psb", "png", "jpg", "glb", "gltf"])
                    .pick_file()
            }));
        }
    }
    fn set_tool(&mut self, t: Tool) {
        if t == Tool::Bone && self.mode == Mode::Animate {
            self.set_mode(Mode::Setup);
            self.nudge("Switched to Setup: bones are drawn in Setup (Tab goes back to Animate)");
        }
        self.tool = t;
    }
}

impl Tab for Rig2d {
    fn undo_step(&mut self, redo: bool) -> bool {
        if redo {
            self.do_redo()
        } else {
            self.do_undo()
        }
        true
    }
    fn id(&self) -> &'static str {
        "rig2d"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        fx_tracks::owned_by(self.serial);
        self.shell_menus(ui);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.note_file();
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "rig_name");
        }
        self.ext_ui.shared = cx.shared.textures.clone();
        if let Some(d) = &self.doc {
            crate::gpu::liq2::sync_overlays(&self.gpu, &self.ext_ui.shared, d.ext.liquids.values().filter_map(|l| l.v2.look.tex));
        }
        self.draw(ui);
    }
    fn open_path_active(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        if self.doc.is_some() && crate::sfx::ui::is_audio(p) {
            let (ids, msg) = crate::sfx::ui::import(&[p.to_path_buf()]);
            let t = self.t;
            if !ids.is_empty() {
                if self.anim.is_none() {
                    self.ensure_anim();
                }
                if let Some(a) = self.anim_mut() {
                    for id in ids {
                        let e = crate::sfx::SfxEvent { id: crate::sfx::next_id(&a.sfx), t, sound: id, vol: 1.0, pitch: 0.0, rand: 0.0 };
                        a.sfx.push(e);
                    }
                }
                self.commit();
                self.dirty = true;
            }
            self.status = format!("{msg} - placed at {t:.2} s on the Sounds lane");
            return true;
        }
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf")) {
            if self.doc.is_some() {
                self.ask_open(p.to_path_buf());
            } else {
                self.start_open(p.to_path_buf());
            }
            return true;
        }
        self.open_path(p, cx)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ok = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ["clip", "psd", "psb", "png", "jpg", "jpeg", "webp", "glb", "gltf"].contains(&e.to_lowercase().as_str()));
        if ok && self.doc.is_some() {
            self.ask_open(p.to_path_buf());
            return true;
        }
        if ok {
            self.start_open(p.to_path_buf());
        }
        ok
    }
    fn suggested_name(&self) -> Option<String> {
        self.doc.as_ref()?.title()
    }
    fn after_save(&mut self, _cx: &mut TabCtx) {
        self.note_file();
        self.reexport_after_save();
    }
    fn exports_itself_on_save(&self) -> bool {
        self.doc.as_ref().and_then(|d| d.ext.export_to.as_ref()).is_some_and(|t| t.on_save)
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        self.doc.as_ref().map(|d| save::entries(cx.gpu, d)).unwrap_or_default()
    }
    fn load_entries(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        if !e.contains_key("doc.json") {
            return;
        }
        match save::from_entries(cx.gpu, e) {
            Ok(doc) => {
                self.take_doc(doc);
                self.status = "Rig loaded".into();
            }
            Err(er) => {
                // Saving must not write an empty tab over the rig that could not be read.
                crate::project::note_damage(format!("The rig could not be read: {er}"));
                self.status = format!("Could not load rig: {er}");
            }
        }
    }
    /// Without this the shell reads every layer back from the graphics card to see whether the rig changed.
    fn revision(&self) -> Option<u64> {
        let doc = self.doc.as_ref()?;
        let step = self.multi.undo_rev;
        // A drag changes the rig before it is committed, so an answer is only kept for a moment.
        if let Some((s, at, r)) = self.rev_cache.get() {
            if s == step && at.elapsed() < std::time::Duration::from_millis(500) {
                return Some(r);
            }
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // Not `Doc::saved`: it builds a fresh map each time, so its order (and the hash) would change on its own.
        doc.snapshot().hash(&mut h);
        (doc.width, doc.height, &doc.notes).hash(&mut h);
        for (i, n) in doc.nodes.iter().enumerate() {
            if let Kind::Layer(l) = &n.kind {
                (i, l.src.map(f32::to_bits)).hash(&mut h);
                l.color.tex.hash(&mut h);
                l.masks.iter().for_each(|m| Arc::as_ptr(m).hash(&mut h));
            }
        }
        // Zero means "no revision" to the shell.
        let r = h.finish().max(1);
        self.rev_cache.set(Some((step, std::time::Instant::now(), r)));
        Some(r)
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        self.provided_assets()
    }
    fn loaded(&self) -> bool {
        self.doc.is_some() && self.loading.is_none()
    }
    fn load_example(&mut self, _cx: &mut TabCtx) {
        let layer = |name: &str, x: i32, y: i32, w: u32, h: u32, colour: [u8; 3], round: bool| {
            let mut rgba = vec![0u8; (w * h * 4) as usize];
            for j in 0..h {
                for i in 0..w {
                    let (u, v) = ((i as f32 + 0.5) / w as f32 * 2.0 - 1.0, (j as f32 + 0.5) / h as f32 * 2.0 - 1.0);
                    let reach = if round { u * u + v * v } else { u.abs().powi(6) + v.abs().powi(6) };
                    if reach <= 1.0 {
                        let k = if reach > 0.82 { 0.55 } else { 1.0 - v * 0.12 };
                        let o = ((j * w + i) * 4) as usize;
                        for c in 0..3 {
                            rgba[o + c] = (colour[c] as f32 * k).clamp(0.0, 255.0) as u8;
                        }
                        rgba[o + 3] = 255;
                    }
                }
            }
            crate::gfx::rig2d::model::ImpNode::Layer {
                name: name.into(),
                opacity: 1.0,
                hidden: false,
                blend: crate::gfx::rig2d::model::Blend::Normal,
                x,
                y,
                w,
                h,
                rgba,
                masks: vec![],
                clip_base: None,
            }
        };
        let nodes = vec![
            layer("Legs", 190, 470, 130, 210, [74, 86, 120], false),
            layer("Body", 156, 270, 200, 240, [214, 106, 52], false),
            layer("Arm", 100, 290, 70, 190, [190, 90, 44], false),
            layer("Head", 166, 90, 180, 190, [238, 196, 160], true),
        ];
        let imp = crate::gfx::rig2d::model::ImpDoc { rig: None, width: 512, height: 720, nodes, notes: vec![] };
        let doc = Doc::from_import(&self.gpu, imp);
        self.take_doc(doc);
        self.scenario();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        if crate::dev_env("KILN_EXT").is_ok() {
            let px: Vec<u8> = (0..64 * 64)
                .flat_map(|i| {
                    let on = ((i % 64) / 16 + (i / 64) / 16) % 2 == 0;
                    if on { [230, 80, 60, 255] } else { [250, 220, 90, 255] }
                })
                .collect();
            cx.shared.add_texture("scenario_checker", 64, 64, px);
            self.ext_ui.shared = cx.shared.textures.clone();
        }
        if let Ok(f) = crate::dev_env("KILN_SHOT_FILE") {
            self.shot_steps(std::path::Path::new(&f));
            return;
        }
        self.scenario();
    }
}
