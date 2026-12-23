use super::*;
use eframe::egui::{Pos2, Rect, Stroke, pos2, vec2};

pub const FIT_PROJECT: usize = 8;
pub const ASPECTS: [(&str, Option<(f32, f32)>, Option<(u32, u32)>); 9] = [
    ("Fill the pane", None, None),
    ("16:9", Some((16.0, 9.0)), None),
    ("4:3", Some((4.0, 3.0)), None),
    ("21:9", Some((21.0, 9.0)), None),
    ("1:1", Some((1.0, 1.0)), None),
    ("9:16 portrait", Some((9.0, 16.0)), None),
    ("1280 x 720", None, Some((1280, 720))),
    ("1920 x 1080", None, Some((1920, 1080))),
    ("Project shape, fit the pane", None, None),
];

pub const MODES: [(&str, &str); 5] = [
    ("Play", "Keyboard, mouse and gamepad input goes to the game"),
    ("Select", "Click a part of the running game to pick it"),
    ("Move", "Drag the picked node"),
    ("Rotate", "Drag sideways to turn the picked node"),
    ("Scale", "Drag sideways to resize the picked node"),
];

pub const SPEEDS: [(&str, f32); 6] = [("0.25x", 0.25), ("0.5x", 0.5), ("1x", 1.0), ("2x", 2.0), ("4x", 4.0), ("8x", 8.0)];

pub fn fit_size(aspect: usize, avail_px: (f32, f32)) -> (u32, u32) {
    let (ratio, fixed): (Option<(f32, f32)>, Option<(u32, u32)>) =
        (ASPECTS[aspect.min(ASPECTS.len() - 1)].1, ASPECTS[aspect.min(ASPECTS.len() - 1)].2);
    let (width, height): (f32, f32) = if let Some((fixed_w, fixed_h)) = fixed {
        (fixed_w as f32, fixed_h as f32)
    } else if let Some((rw, rh)) = ratio {
        let by_width: f32 = avail_px.0;
        let by_height: f32 = avail_px.1 * rw / rh;
        let wide: f32 = by_width.min(by_height);
        (wide, wide * rh / rw)
    } else {
        avail_px
    };
    (width.clamp(64.0, 4096.0) as u32, height.clamp(64.0, 2304.0) as u32)
}

#[cfg(test)]
thread_local! { pub static LAST_FRAME: std::cell::RefCell<(usize, usize, Vec<u8>)> = const { std::cell::RefCell::new((0, 0, Vec::new())) }; }

pub struct Game {
    pub dock: bool,
    pub popped: bool,
    pub on_top: bool,
    pub free_camera: bool,
    pub camera_sent: bool,
    pub select_kind: u8,
    pub maximized: bool,
    pub wm_seen: u32,
    pub focus_sent: Option<bool>,
    pub mouse_inside: bool,
    pub rts: Option<(u8, u8)>,
    pub cursor_tex: Option<(u32, egui::TextureHandle)>,
    pub aspect: usize,
    pub speed: usize,
    pub speed_sent: usize,
    pub mode: u8,
    pub tex: Option<super::frame_tex::FrameTexture>,
    pub frame: (usize, usize),
    pub want: (u32, u32),
    pub native: (u32, u32),
    pub host_used: bool,
    pub classes_changed: bool,
    pub native_at: Instant,
    pub want_since: Instant,
    pub size_sent_at: Option<Instant>,
    pub blank_since: Option<Instant>,
    pub sent: (u32, u32),
    pub dual_sent: bool,
    pub buttons: i32,
    pub deferred: i32,
    pub last_pos: Option<(f32, f32)>,
    pub focused_once: bool,
    pub drag: bool,
    pub acc: (f32, f32),
    pub down: Vec<i64>,
    pub mods_sent: i32,
    pub pane_seen: bool,
    pub pane_vp: Option<egui::ViewportId>,
    pub cursor_mode: u32,
    pub xbase: Option<super::runtime_xform::Base>,
    pub xundo: Vec<(String, &'static str, String)>,
}

impl Default for Game {
    fn default() -> Self {
        Game {
            dock: true,
            popped: false,
            on_top: false,
            free_camera: false,
            camera_sent: false,
            select_kind: 0,
            maximized: false,
            wm_seen: 0,
            focus_sent: None,
            mouse_inside: false,
            rts: None,
            cursor_tex: None,
            aspect: FIT_PROJECT,
            speed: 2,
            speed_sent: 2,
            mode: 0,
            tex: None,
            frame: (0, 0),
            want: (0, 0),
            native: (0, 0),
            host_used: false,
            classes_changed: false,
            native_at: Instant::now(),
            want_since: Instant::now(),
            size_sent_at: None,
            blank_since: None,
            sent: (0, 0),
            dual_sent: false,
            buttons: 0,
            deferred: 0,
            last_pos: None,
            focused_once: false,
            drag: false,
            acc: (0.0, 0.0),
            down: vec![],
            mods_sent: 0,
            pane_seen: false,
            pane_vp: None,
            cursor_mode: 0,
            xbase: None,
            xundo: vec![],
        }
    }
}

impl Engine {
    pub(super) fn game_active(&self) -> bool {
        self.playing && self.xf.x.game.dock
    }

    // A real second window: egui_kittest's embedded viewports do not behave like one, so this cannot be tested windowless.
    pub(super) fn game_window(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if !(self.game_active() && self.xf.x.game.popped) {
            return;
        }
        let id: egui::ViewportId = egui::ViewportId::from_hash_of("kiln_game_window");
        let level: egui::WindowLevel = if self.xf.x.game.on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        let builder: egui::ViewportBuilder =
            egui::ViewportBuilder::default().with_title("Kiln game").with_inner_size([960.0, 560.0]).with_window_level(level);
        ctx.show_viewport_immediate(id, builder, |ctx, _class| {
            egui::CentralPanel::default().show(ctx, |ui| self.game_pane_ui(ui, acts));
            if ctx.input(|input| input.viewport().close_requested()) {
                self.xf.x.game.popped = false;
                self.xf.x.game.focused_once = false;
                self.game_release_all();
            }
            if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
                acts.push(Act::Call("stop", Value::Null, Rk::Quiet));
                self.playing = false;
                self.remote = Value::Null;
            }
        });
    }

    fn game_toolbar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        ui.horizontal_wrapped(|ui| {
            for (index, (name, tip)) in MODES.iter().enumerate() {
                if crate::theme::kit::selectable_label(ui, self.xf.x.game.mode == index as u8, *name).on_hover_text(*tip).clicked() {
                    self.xf.x.game.mode = index as u8;
                }
            }
            ui.separator();
            if self.game_host.is_some() {
                if crate::theme::kit::selectable_label(ui, self.xf.x.game.free_camera, "Free camera").on_hover_text("Fly a separate camera in the running game without moving the game's own: middle drag, wheel, and right mouse with W A S D in 3D").clicked() {
                    self.xf.x.game.free_camera = !self.xf.x.game.free_camera;
                }
                if self.xf.x.game.free_camera && crate::theme::btn(ui, "Reset camera").clicked() {
                    if let Some(d) = &self.dbg {
                        d.send("scene:runtime_node_select_reset_camera_2d", vec![]);
                        d.send("scene:runtime_node_select_reset_camera_3d", vec![]);
                    }
                }
                if self.xf.x.game.mode >= 1 {
                    let names: [&str; 3] = ["Pick: match the scene", "Pick 2D", "Pick 3D"];
                    crate::theme::kit::ComboBox::from_id_salt("game_pick_kind").selected_text(names[(self.xf.x.game.select_kind as usize).min(2)]).show_ui(ui, |ui| {
                        for (index, name) in names.iter().enumerate() {
                            if crate::theme::kit::selectable_value(ui, &mut self.xf.x.game.select_kind, index as u8, *name).clicked() {
                                self.xf.x.game.rts = None;
                            }
                        }
                    });
                }
                ui.separator();
            }
            crate::theme::kit::ComboBox::from_id_salt("game_speed").selected_text(format!("Speed {}", SPEEDS[self.xf.x.game.speed.min(SPEEDS.len() - 1)].0)).show_ui(ui, |ui| {
                for (index, entry) in SPEEDS.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, &mut self.xf.x.game.speed, index, entry.0);
                }
            }).response.on_hover_text("Run the game slower or faster. Slow motion helps to watch a bug happen; 1x is normal");
            crate::theme::kit::ComboBox::from_id_salt("game_aspect").selected_text(ASPECTS[self.xf.x.game.aspect].0).show_ui(ui, |ui| {
                for (index, entry) in ASPECTS.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, &mut self.xf.x.game.aspect, index, entry.0);
                }
            });
            if theme::quiet_button(ui, "Undo edit", "Undo the last change made to the running game").clicked() {
                acts.push(Act::Call("play_undo", Value::Null, Rk::Quiet));
            }
            ui.separator();
            if crate::theme::kit::selectable_value(ui, &mut self.xf.x.game.maximized, true, "Maximise").on_hover_text("Give the game the whole window. Restore leaves, and so does Shift+Space while the game does not have the keyboard").clicked() {
                self.xf.x.game.focused_once = false;
            }
            if self.xf.x.game.popped {
                crate::theme::kit::checkbox(ui, &mut self.xf.x.game.on_top, "Always on top");
            }
            if crate::theme::kit::selectable_label(ui, self.xf.x.game.popped, "Pop out").on_hover_text("Show the game in its own window").clicked() {
                self.xf.x.game.popped = !self.xf.x.game.popped;
                self.xf.x.game.focused_once = false;
            }
            if self.xf.x.game.maximized && crate::theme::btn(ui, "Restore").clicked() {
                self.xf.x.game.maximized = false;
                self.xf.x.game.focused_once = false;
            }
            ui.label(egui::RichText::new("Esc stops the game").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
        });
    }

    fn sync_free_camera(&mut self) {
        let connected: bool = self.game_host.is_some() && self.dbg.as_ref().is_some_and(|d| d.is_connected());
        if !connected {
            self.xf.x.game.camera_sent = false;
            return;
        }
        if self.xf.x.game.camera_sent == self.xf.x.game.free_camera {
            return;
        }
        self.xf.x.game.camera_sent = self.xf.x.game.free_camera;
        let on: bool = self.xf.x.game.free_camera;
        if let Some(d) = &self.dbg {
            if on && self.xf.x.game.rts.is_none() {
                d.send(
                    "scene:runtime_node_select_setup",
                    vec![super::dbg::Var::Dict(vec![(
                        super::dbg::Var::Str("debugger/max_node_selection".into()),
                        super::dbg::Var::Int(1),
                    )])],
                );
            }
            d.send("scene:override_cameras", vec![super::dbg::Var::Bool(on), super::dbg::Var::Bool(false)]);
        }
    }

    pub(super) fn game_pane_ui(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        self.game_toolbar(ui, acts);
        self.sync_free_camera();
        let ctx: egui::Context = ui.ctx().clone();
        let ppp: f32 = ctx.pixels_per_point();
        let avail: Rect = ui.available_rect_before_wrap();
        if self.xf.x.game.native_at.elapsed().as_secs() >= 2 || self.xf.x.game.native.0 == 0 {
            self.xf.x.game.native_at = Instant::now();
            if let Some(project) = self.project() {
                self.xf.x.game.native = native_game_size(&project);
            }
        }
        if let Some(mode) = self.game_host.as_ref().map(|g| g.window_mode()) {
            if mode != self.xf.x.game.wm_seen {
                self.xf.x.game.wm_seen = mode;
                self.xf.x.game.maximized = mode == 3 || mode == 4;
            }
        }
        let native: (u32, u32) = self.xf.x.game.native;
        let pane_px: (f32, f32) = (avail.width() * ppp, avail.height() * ppp);
        let mut want: (u32, u32) = if self.xf.x.game.aspect == FIT_PROJECT {
            let (rw, rh): (f32, f32) = (native.0.max(1) as f32, native.1.max(1) as f32);
            let wide: f32 = pane_px.0.min(pane_px.1 * rw / rh);
            ((wide.clamp(64.0, 4096.0)) as u32, ((wide * rh / rw).clamp(64.0, 2304.0)) as u32)
        } else {
            fit_size(self.xf.x.game.aspect, pane_px)
        };
        if want.0 > 1920 || want.1 > 1080 {
            let k: f32 = (1920.0 / want.0 as f32).min(1080.0 / want.1 as f32);
            want = (((want.0 as f32 * k) as u32).max(64), ((want.1 as f32 * k) as u32).max(64));
        }
        if let Ok(px) = std::env::var("KILN_GAME_PX") {
            if let Some((w, h)) = px.split_once('x') {
                if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                    want = (w, h);
                }
            }
        }
        if want != self.xf.x.game.want {
            self.xf.x.game.want = want;
            self.xf.x.game.want_since = Instant::now();
        }
        if want != self.xf.x.game.sent
            && want.0 > 0
            && (self.xf.x.game.sent.0 == 0 || self.xf.x.game.size_sent_at.is_none_or(|at| at.elapsed().as_millis() > 90))
        {
            self.xf.x.game.size_sent_at = Some(Instant::now());
            self.xf.x.game.sent = want;
            if let Some(g) = &mut self.game_host {
                g.gsize(want.0, want.1);
            } else {
                self.call("game_size", json!([want.0, want.1]), Rk::Quiet);
            }
        }
        let gpu_state: Option<(crate::gfx::gpu::Gpu, egui_wgpu::RenderState)> =
            self.emb_host.as_ref().map(|embed| (embed.gpu.clone(), embed.rs.clone()));
        let host_for_frames: Option<&mut Host> = if self.game_host.is_some() { self.game_host.as_mut() } else { self.host.as_mut() };
        if let (Some(host), Some((gpu, rs))) = (host_for_frames, &gpu_state) {
            if let Some(mut frame) = host.game_frame() {
                self.xf.x.game.frame = (frame.w, frame.h);
                if let Ok(path) = std::env::var("KILN_DUMP_GAME") {
                    if let Ok(bytes) = crate::imgfmt::png(frame.w as u32, frame.h as u32, &frame.rgba, image::ExtendedColorType::Rgba8) {
                        let _ = std::fs::write(path, bytes);
                    }
                }
                #[cfg(test)]
                LAST_FRAME.with(|l| *l.borrow_mut() = (frame.w, frame.h, frame.rgba.clone()));
                // Pixel art must stay sharp when the game is enlarged; a shrunk frame is still smoothed.
                super::frame_tex::FrameTexture::show(&mut self.xf.x.game.tex, gpu, rs, &mut frame, true, true);
                host.recycle(frame);
                self.xf.x.game.blank_since = None;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(if self.game_host.is_some() {
            (1000 / super::host::display_hz().max(30)) as u64
        } else {
            16
        }));
        self.xf.x.game.pane_seen = true;
        let playing_mode: bool = self.xf.x.game.mode == 0;
        let sense: egui::Sense = if playing_mode { egui::Sense::DRAG | egui::Sense::FOCUSABLE } else { egui::Sense::click_and_drag() };
        let (rect, _): (Rect, egui::Response) = ui.allocate_exact_size(avail.size(), egui::Sense::hover());
        let response: egui::Response = ui.interact(rect, game_pane_id(), sense);
        let painter: egui::Painter = ui.painter_at(rect);
        crate::modules::raw_key_owner(response.id);
        painter.rect_filled(response.rect, 0.0, crate::theme::BACKGROUND);
        let Some(texture_id) = self.xf.x.game.tex.as_ref().map(|texture| texture.id()) else {
            let waited: Duration = self.xf.x.game.blank_since.get_or_insert_with(Instant::now).elapsed();
            let name: String = self.project().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
            if let Some(top) = self.paused.as_ref().and_then(|p| p.frames.first()) {
                painter.rect_filled(response.rect, 0.0, crate::theme::BACKGROUND);
                let c = response.rect.center();
                let place = format!("{}:{}", top.0.trim_start_matches("res://"), top.1);
                painter.text(
                    c + vec2(0.0, -14.0),
                    egui::Align2::CENTER_CENTER,
                    "Stopped at a breakpoint",
                    egui::FontId::new(crate::theme::text::TITLE, theme::semibold()),
                    theme::TEXT,
                );
                painter.text(
                    c + vec2(0.0, 14.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{place} - the game starts when you continue"),
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_SECONDARY,
                );
                return;
            }
            boot_screen(&painter, response.rect, ctx.input(|i| i.time), &name, waited.as_secs());
            ctx.request_repaint_after(Duration::from_millis(33));
            return;
        };
        let (frame_w, frame_h): (f32, f32) = (self.xf.x.game.frame.0 as f32 / ppp, self.xf.x.game.frame.1 as f32 / ppp);
        let scale: f32 = (response.rect.width() / frame_w.max(1.0)).min(response.rect.height() / frame_h.max(1.0)).max(0.01);
        let image: Rect = Rect::from_center_size(response.rect.center(), vec2(frame_w * scale, frame_h * scale));
        self.xf.x.view_rects = (response.rect, image);
        let k: f32 = scale / ppp;
        crate::wallpaper::exclude(response.rect);
        painter.image(texture_id, image, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        let to_view = |point: Pos2| -> (f32, f32) { ((point.x - image.left()) / k, (point.y - image.top()) / k) };
        let viewport: egui::ViewportId = ctx.viewport_id();
        if response.clicked()
            || response.drag_started()
            || (response.hovered() && ctx.input(|input| input.pointer.any_pressed()))
            || !self.xf.x.game.focused_once
            || self.xf.x.game.pane_vp != Some(viewport)
        {
            response.request_focus();
            self.xf.x.game.focused_once = true;
            self.xf.x.game.pane_vp = Some(viewport);
        }
        if response.has_focus() {
            ctx.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false },
                )
            });
        }
        let mut mode: u8 = self.xf.x.game.mode;
        if self.game_host.is_some() && mode >= 2 {
            mode = 1;
            self.xf.x.game.mode = 1;
        }
        if self.game_host.is_some() {
            self.sync_runtime_select(mode >= 1);
        }
        if mode == 0 || (mode == 1 && self.game_host.is_some()) {
            let (sent, frame): ((u32, u32), (usize, usize)) = (self.xf.x.game.sent, self.xf.x.game.frame);
            let margin: (f32, f32) = (0.0, 0.0);
            let _ = (sent, frame);
            self.game_forward_input(&response, image, &to_view, margin);
            return;
        }
        self.game_release_all();
        ui.output_mut(|output| output.cursor_icon = egui::CursorIcon::Crosshair);
        painter.text(
            response.rect.left_top() + vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            format!(
                "{}   {}",
                MODES[mode as usize].0,
                if self.remote_sel.is_empty() {
                    if self.game_host.is_some() && mode >= 2 {
                        "pick a node with Select first".to_string()
                    } else {
                        "click a node".to_string()
                    }
                } else {
                    self.remote_sel.clone()
                }
            ),
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::ACCENT,
        );
        if response.clicked() && self.game_host.is_none() {
            if let Some(point) = response.interact_pointer_pos() {
                let (vx, vy) = to_view(point);
                self.call("play_pick", json!([vx, vy]), Rk::GamePick);
            }
        }
        if mode >= 2 && !self.remote_sel.is_empty() {
            if response.drag_started() {
                self.xf.x.game.drag = true;
                self.xf.x.game.acc = (0.0, 0.0);
                let selected: String = self.remote_sel.clone();
                self.call("play_xbegin", json!([selected]), Rk::Quiet);
            }
            if response.dragged() && self.xf.x.game.drag {
                let delta: egui::Vec2 = response.drag_delta();
                self.xf.x.game.acc.0 += delta.x / k;
                self.xf.x.game.acc.1 += delta.y / k;
                let (ax, ay): (f32, f32) = self.xf.x.game.acc;
                let args: Value = match mode {
                    2 => json!(["move", ax, ay]),
                    3 => json!(["rotate", ax]),
                    _ => json!(["scale", ax]),
                };
                self.call("play_xdrag", args, Rk::Quiet);
            }
            if response.drag_stopped() && self.xf.x.game.drag {
                self.xf.x.game.drag = false;
                self.call("play_xend", Value::Null, Rk::Quiet);
            }
        }
    }

    fn game_forward_input(&mut self, response: &egui::Response, image: Rect, to_view: &dyn Fn(Pos2) -> (f32, f32), margin: (f32, f32)) {
        let ctx: egui::Context = response.ctx.clone();
        let focused: bool = response.has_focus();
        let window_lost: bool =
            ctx.input(|input| !input.focused || input.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(false))));
        if !focused || window_lost {
            self.game_release_all();
        }
        let game_focus: bool = focused && !window_lost;
        if self.xf.x.game.focus_sent != Some(game_focus) {
            self.xf.x.game.focus_sent = Some(game_focus);
            if let Some(g) = self.game_host.as_mut() {
                g.gfocus(game_focus);
            }
        }
        let cursor_mode: u32 = self.game_host.as_ref().or(self.host.as_ref()).map_or(0, |host| host.mouse_mode());
        if cursor_mode != self.xf.x.game.cursor_mode {
            self.xf.x.game.cursor_mode = cursor_mode;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(match cursor_mode {
                2 => egui::CursorGrab::Locked,
                3 | 4 => egui::CursorGrab::Confined,
                _ => egui::CursorGrab::None,
            }));
        }
        let captured: bool = cursor_mode == 2;
        if matches!(cursor_mode, 1 | 2 | 4) && response.hovered() {
            ctx.output_mut(|output| output.cursor_icon = egui::CursorIcon::None);
        } else if response.hovered() {
            let shape: u32 = self.game_host.as_ref().map_or(0, |host| host.cursor_shape());
            let custom: Option<(usize, usize, f32, f32, u32)> = self.game_host.as_ref().and_then(|host| host.cursor_image());
            if let (Some((w, h, hx, hy, rev)), Some(pointer)) = (custom, response.hover_pos()) {
                if self.xf.x.game.cursor_tex.as_ref().map(|t| t.0) != Some(rev) {
                    if let Some(pixels) = self.game_host.as_ref().and_then(|host| host.cursor_pixels()) {
                        let image: egui::ColorImage = egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels);
                        self.xf.x.game.cursor_tex =
                            Some((rev, ctx.load_texture("engine_game_cursor", image, egui::TextureOptions::NEAREST)));
                    }
                }
                if let Some((_, texture)) = &self.xf.x.game.cursor_tex {
                    ctx.output_mut(|output| output.cursor_icon = egui::CursorIcon::None);
                    let ppp: f32 = ctx.pixels_per_point();
                    let top_left: Pos2 = pointer - vec2(hx, hy) / ppp;
                    let rect: Rect = Rect::from_min_size(top_left, vec2(w as f32, h as f32) / ppp);
                    ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("game_cursor"))).image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        crate::theme::TEXT,
                    );
                    ctx.request_repaint();
                }
            } else {
                ctx.output_mut(|output| {
                    output.cursor_icon = match shape {
                        1 => egui::CursorIcon::Text,
                        2 => egui::CursorIcon::PointingHand,
                        3 => egui::CursorIcon::Crosshair,
                        4 | 5 => egui::CursorIcon::Wait,
                        6 => egui::CursorIcon::Grabbing,
                        7 => egui::CursorIcon::Grab,
                        8 => egui::CursorIcon::NotAllowed,
                        9 => egui::CursorIcon::ResizeVertical,
                        10 => egui::CursorIcon::ResizeHorizontal,
                        11 => egui::CursorIcon::ResizeNeSw,
                        12 => egui::CursorIcon::ResizeNwSe,
                        13 => egui::CursorIcon::Move,
                        14 => egui::CursorIcon::ResizeRow,
                        15 => egui::CursorIcon::ResizeColumn,
                        16 => egui::CursorIcon::Help,
                        _ => egui::CursorIcon::Default,
                    }
                });
            }
        }
        {
            let over: bool = response.hover_pos().or(response.interact_pointer_pos()).is_some();
            if over != self.xf.x.game.mouse_inside {
                self.xf.x.game.mouse_inside = over;
                if !over {
                    if let Some(g) = self.game_host.as_mut() {
                        g.mexit();
                    }
                }
            }
        }
        let pause_key: i64 = keymap::KEYS.key("pause").and_then(super::view::godot_key).unwrap_or(-1);
        let step_key: i64 = keymap::KEYS.key("step").and_then(super::view::godot_key).unwrap_or(-1);
        let Some(host) = (if self.game_host.is_some() { self.game_host.as_mut() } else { self.host.as_mut() }) else { return };
        let game: &mut Game = &mut self.xf.x.game;
        if game.deferred != 0 {
            let (lx, ly): (f32, f32) = game.last_pos.unwrap_or((0.0, 0.0));
            for code in 1..=3i32 {
                let bit: i32 = 1 << (code - 1);
                if game.deferred & bit != 0 && game.buttons & bit != 0 {
                    game.buttons &= !bit;
                    host.mouse_rel(lx, ly, game.buttons, code, false, 0.0, 0.0, 0.0);
                }
            }
            game.deferred = 0;
        }
        let events: Vec<egui::Event> = ctx.input(|input| input.events.clone());
        let mut pressed_now: i32 = 0;
        let located: Option<(f32, f32)> = response
            .hover_pos()
            .or(response.interact_pointer_pos())
            .map(|point| {
                let (vx, vy): (f32, f32) = to_view(point);
                (vx + margin.0, vy + margin.1)
            })
            // egui has no hover position on some frames; a captured mouse must still deliver its relative motion.
            .or(game.last_pos.filter(|_| captured));
        if let Some((x, y)) = located {
            let (rx, ry): (f32, f32) = if captured {
                let origin: (f32, f32) = to_view(Pos2::ZERO);
                events.iter().fold((0.0, 0.0), |acc, event| {
                    if let egui::Event::MouseMoved(delta) = event {
                        let moved: (f32, f32) = to_view(Pos2::new(delta.x, delta.y));
                        (acc.0 + moved.0 - origin.0, acc.1 + moved.1 - origin.1)
                    } else {
                        acc
                    }
                })
            } else {
                game.last_pos.map_or((0.0, 0.0), |last| (x - last.0, y - last.1))
            };
            let moved: bool = game.last_pos.is_none_or(|last| (last.0 - x).abs() + (last.1 - y).abs() > 0.5) || rx != 0.0 || ry != 0.0;
            let mut sent: bool = false;
            for event in &events {
                match event {
                    egui::Event::PointerButton { button, pressed, pos, .. } => {
                        let code: i32 = match button {
                            egui::PointerButton::Primary => 1,
                            egui::PointerButton::Secondary => 2,
                            egui::PointerButton::Middle => 3,
                            _ => 0,
                        };
                        let inside: bool = image.contains(*pos) || captured;
                        let bit_now: i32 = if code > 0 { 1 << (code - 1) } else { 0 };
                        if code > 0 && ((*pressed && response.hovered() && inside) || (!*pressed && game.buttons & bit_now != 0)) {
                            let bit: i32 = 1 << (code - 1);
                            if !*pressed && pressed_now & bit != 0 {
                                game.deferred |= bit;
                                ctx.request_repaint();
                                continue;
                            }
                            if *pressed {
                                game.buttons |= bit;
                                pressed_now |= bit;
                            } else {
                                game.buttons &= !bit;
                            }
                            host.mouse_rel(x, y, game.buttons, code, *pressed, 0.0, rx, ry);
                            sent = true;
                        }
                    }
                    egui::Event::MouseWheel { unit, delta, .. } if response.hovered() => {
                        let code: i32 = if delta.y > 0.0 {
                            4
                        } else if delta.y < 0.0 {
                            5
                        } else if delta.x > 0.0 {
                            6
                        } else {
                            7
                        };
                        let ticks: f32 = wheel_ticks(*unit, if delta.y != 0.0 { delta.y } else { delta.x });
                        host.mouse_rel(x, y, game.buttons, code, true, ticks, 0.0, 0.0);
                        host.mouse_rel(x, y, game.buttons, code, false, 0.0, 0.0, 0.0);
                    }
                    _ => {}
                }
            }
            if moved && !sent {
                host.mouse_rel(x, y, game.buttons, 0, false, 0.0, rx, ry);
            }
            game.last_pos = Some((x, y));
        }
        if !focused {
            return;
        }
        let now: i32 =
            ctx.input(|input| (input.modifiers.shift as i32) | ((input.modifiers.ctrl as i32) << 1) | ((input.modifiers.alt as i32) << 2));
        let newly_down: i32 = now & !game.mods_sent;
        let newly_up: i32 = game.mods_sent & !now;
        for (code, bit) in MODIFIER_KEYS {
            if newly_down & bit != 0 {
                host.key_full(code, code, 0, true, now);
            }
        }
        for out in translate_keys(&events) {
            if out.code != 0 && (out.code == pause_key || out.code == step_key) {
                continue;
            }
            if out.code != 0 {
                if out.pressed {
                    if !game.down.contains(&out.code) {
                        game.down.push(out.code);
                    }
                } else {
                    game.down.retain(|code| *code != out.code);
                }
            }
            if let Some(text) = &out.clipboard {
                host.set_clipboard(text);
            }
            host.key_full(out.code, out.phys, out.unicode, out.pressed, out.mods);
        }
        if let Some(text) = host.take_clipboard() {
            ctx.copy_text(text);
        }
        ctx.output_mut(|output| {
            output.ime = Some(egui::output::IMEOutput {
                rect: response.rect,
                cursor_rect: response.rect,
                should_interrupt_composition: false,
                purpose: egui::IMEPurpose::Normal,
            });
        });
        for (code, bit) in MODIFIER_KEYS {
            if newly_up & bit != 0 {
                host.key_full(code, code, 0, false, now);
            }
        }
        game.mods_sent = now;
        let _ = Stroke::NONE;
    }

    pub(super) fn game_release_all(&mut self) {
        let game: &mut Game = &mut self.xf.x.game;
        let down: Vec<i64> = std::mem::take(&mut game.down);
        let mods: i32 = std::mem::take(&mut game.mods_sent);
        let buttons: i32 = std::mem::take(&mut game.buttons);
        let (lx, ly): (f32, f32) = game.last_pos.unwrap_or((0.0, 0.0));
        let Some(host) = (if self.game_host.is_some() { self.game_host.as_mut() } else { self.host.as_mut() }) else { return };
        for code in down {
            host.key_full(code, code, 0, false, 0);
        }
        for (code, bit) in MODIFIER_KEYS {
            if mods & bit != 0 {
                host.key_full(code, code, 0, false, 0);
            }
        }
        let mut left: i32 = buttons;
        for index in 0..3 {
            let bit: i32 = 1 << index;
            if buttons & bit != 0 {
                left &= !bit;
                host.mouse_rel(lx, ly, left, index + 1, false, 0.0, 0.0, 0.0);
            }
        }
    }

    pub(super) fn game_input_guard(&mut self, ctx: &egui::Context) {
        let seen: bool = std::mem::take(&mut self.xf.x.game.pane_seen);
        if seen && self.playing {
            return;
        }
        if !seen {
            self.xf.x.game.focused_once = false;
        }
        let game: &Game = &self.xf.x.game;
        if !game.down.is_empty() || game.mods_sent != 0 || game.buttons != 0 {
            self.game_release_all();
        }
        if self.xf.x.game.cursor_mode != 0 {
            self.xf.x.game.cursor_mode = 0;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
        }
    }
}

pub fn game_pane_id() -> egui::Id {
    egui::Id::unique("kiln_game_pane")
}

const MODIFIER_KEYS: [(i64, i32); 3] = [(4194325, 1), (4194326, 2), (4194328, 4)];

pub struct KeyOut {
    pub code: i64,
    pub phys: i64,
    pub unicode: u32,
    pub pressed: bool,
    pub mods: i32,
    pub clipboard: Option<String>,
}

fn control_chord(out: &mut Vec<KeyOut>, code: i64, clipboard: Option<String>) {
    out.push(KeyOut { code, phys: code, unicode: 0, pressed: true, mods: 2, clipboard });
    out.push(KeyOut { code, phys: code, unicode: 0, pressed: false, mods: 2, clipboard: None });
}

pub fn wheel_ticks(unit: egui::MouseWheelUnit, amount: f32) -> f32 {
    let magnitude: f32 = amount.abs();
    match unit {
        egui::MouseWheelUnit::Line => magnitude.max(0.05),
        egui::MouseWheelUnit::Page => magnitude * 10.0,
        egui::MouseWheelUnit::Point => (magnitude / 40.0).max(0.05),
    }
}

/// A real keyboard sends a Key event and then a Text event for the same press; the text is folded into the key press here.
pub fn translate_keys(events: &[egui::Event]) -> Vec<KeyOut> {
    let mut out: Vec<KeyOut> = vec![];
    let mut index: usize = 0;
    while index < events.len() {
        match &events[index] {
            egui::Event::Key { key, physical_key, pressed, repeat, modifiers } => {
                if *key != egui::Key::Escape {
                    if let Some(typed) = super::view::godot_key(*key) {
                        let phys: i64 = physical_key.and_then(super::view::godot_key).unwrap_or(typed);
                        let shifted: bool = matches!(
                            *key,
                            egui::Key::Exclamationmark
                                | egui::Key::Colon
                                | egui::Key::Questionmark
                                | egui::Key::Pipe
                                | egui::Key::OpenCurlyBracket
                                | egui::Key::CloseCurlyBracket
                                | egui::Key::Plus
                        );
                        let code: i64 = if shifted && physical_key.is_some() { phys } else { typed };
                        let mut unicode: u32 = 0;
                        if *pressed {
                            if let Some(egui::Event::Text(text)) = events.get(index + 1) {
                                let mut chars = text.chars();
                                if let (Some(letter), None) = (chars.next(), chars.next()) {
                                    unicode = letter as u32;
                                    index += 1;
                                }
                            }
                        }
                        let mods: i32 = (modifiers.shift as i32)
                            | ((modifiers.ctrl as i32) << 1)
                            | ((modifiers.alt as i32) << 2)
                            | if *repeat && *pressed { 8 } else { 0 };
                        out.push(KeyOut { code, phys, unicode, pressed: *pressed, mods, clipboard: None });
                    }
                }
            }
            egui::Event::Text(text) | egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
                for letter in text.chars().filter(|letter| !letter.is_control()) {
                    out.push(KeyOut { code: 0, phys: 0, unicode: letter as u32, pressed: true, mods: 0, clipboard: None });
                    out.push(KeyOut { code: 0, phys: 0, unicode: letter as u32, pressed: false, mods: 0, clipboard: None });
                }
            }
            egui::Event::Copy => control_chord(&mut out, 67, None),
            egui::Event::Cut => control_chord(&mut out, 88, None),
            egui::Event::Paste(text) => control_chord(&mut out, 86, Some(text.clone())),
            _ => {}
        }
        index += 1;
    }
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/game_view/tests.rs"]
mod tests;

pub(super) fn native_game_size(project: &Path) -> (u32, u32) {
    let text: String = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).unwrap_or_default();
    let read = |key: &str| -> Option<u32> {
        text.lines().find_map(|line| {
            line.trim().strip_prefix(key).and_then(|rest| rest.strip_prefix('=')).and_then(|value| value.trim().parse::<u32>().ok())
        })
    };
    let width: u32 =
        read("window/size/window_width_override").filter(|v| *v > 0).or_else(|| read("window/size/viewport_width")).unwrap_or(1152);
    let height: u32 =
        read("window/size/window_height_override").filter(|v| *v > 0).or_else(|| read("window/size/viewport_height")).unwrap_or(648);
    (width.clamp(64, 3840), height.clamp(64, 2160))
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/game_view/native_size_tests.rs"]
mod native_size_tests;

pub(super) fn boot_screen(painter: &egui::Painter, rect: Rect, time: f64, project: &str, waited: u64) {
    painter.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
    crate::wallpaper::draw_on(painter, &painter.ctx().clone(), rect, "loading");
    let c = rect.center();
    theme::kiln_mark(painter, c + vec2(0.0, -58.0), 1.5, ((time as f32 * 4.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0));
    painter.text(
        c + vec2(0.0, -6.0),
        egui::Align2::CENTER_CENTER,
        "KILN",
        egui::FontId::new(crate::theme::text::DISPLAY, theme::logo_font()),
        theme::TEXT,
    );
    let text: String = if waited >= 45 {
        "The game is taking very long to start. Look at the Output panel for a script or asset error.".to_string()
    } else if project.is_empty() {
        "Loading the game".to_string()
    } else {
        format!("Loading {project}")
    };
    painter.text(
        c + vec2(0.0, 28.0),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(crate::theme::text::BODY),
        theme::TEXT_SECONDARY,
    );
    let bar = Rect::from_center_size(c + vec2(0.0, 56.0), vec2(260.0, 6.0));
    painter.rect_filled(bar, 3.0, theme::DOCK);
    let t: f32 = ((time * 0.8).fract()) as f32;
    let w: f32 = 90.0;
    let x: f32 = bar.left() - w + t * (bar.width() + w * 2.0);
    painter.with_clip_rect(bar).rect_filled(Rect::from_min_size(pos2(x, bar.top()), vec2(w, bar.height())), 3.0, theme::ACCENT);
}

impl Engine {
    pub(super) fn sync_runtime_select(&mut self, on: bool) {
        let Some(d) = &self.dbg else { return };
        if !d.is_connected() {
            return;
        }
        let kind: u8 = match self.xf.x.game.select_kind {
            1 => 1,
            2 => 2,
            _ => {
                if self.scene.as_ref().is_some_and(|s| s.is3d) {
                    2
                } else {
                    1
                }
            }
        };
        let want: Option<(u8, u8)> = if on { Some((1, kind)) } else { Some((0, 0)) };
        if self.xf.x.game.rts == want {
            return;
        }
        let first: bool = self.xf.x.game.rts.is_none();
        self.xf.x.game.rts = want;
        if first {
            d.send(
                "scene:runtime_node_select_setup",
                vec![super::dbg::Var::Dict(vec![(super::dbg::Var::Str("debugger/max_node_selection".into()), super::dbg::Var::Int(1))])],
            );
        }
        d.send("scene:runtime_node_select_set_node_type", vec![super::dbg::Var::Int(if on { kind as i64 } else { 0 })]);
        d.send("scene:runtime_node_select_set_selection_visible", vec![super::dbg::Var::Bool(on)]);
        if on {
            d.send("scene:request_scene_tree", vec![]);
        }
    }
}
