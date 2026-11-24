use super::*;
use eframe::egui::{pos2, vec2, Color32, Pos2, Rect, Stroke};

pub const ASPECTS: [(&str, Option<(f32, f32)>, Option<(u32, u32)>); 8] = [
    ("Fill the pane", None, None),
    ("16:9", Some((16.0, 9.0)), None),
    ("4:3", Some((4.0, 3.0)), None),
    ("21:9", Some((21.0, 9.0)), None),
    ("1:1", Some((1.0, 1.0)), None),
    ("9:16 portrait", Some((9.0, 16.0)), None),
    ("1280 x 720", None, Some((1280, 720))),
    ("1920 x 1080", None, Some((1920, 1080))),
];

pub const MODES: [(&str, &str); 5] = [
    ("Play", "Keyboard, mouse and gamepad input goes to the game"),
    ("Select", "Click a part of the running game to pick it"),
    ("Move", "Drag the picked part"),
    ("Rotate", "Drag sideways to turn the picked part"),
    ("Scale", "Drag sideways to resize the picked part"),
];

pub fn fit_size(aspect: usize, avail_px: (f32, f32)) -> (u32, u32) {
    let (ratio, fixed): (Option<(f32, f32)>, Option<(u32, u32)>) = (ASPECTS[aspect.min(ASPECTS.len() - 1)].1, ASPECTS[aspect.min(ASPECTS.len() - 1)].2);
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

pub struct Game {
    pub dock: bool,
    pub popped: bool,
    pub maximized: bool,
    pub aspect: usize,
    pub mode: u8,
    pub tex: Option<egui::TextureHandle>,
    pub frame: (usize, usize),
    pub want: (u32, u32),
    pub want_since: Instant,
    pub blank_since: Option<Instant>,
    pub sent: (u32, u32),
    pub dual_sent: bool,
    pub buttons: i32,
    pub last_pos: Option<(f32, f32)>,
    pub focused_once: bool,
    pub drag: bool,
    pub acc: (f32, f32),
}

impl Default for Game {
    fn default() -> Self {
        Game { dock: true, popped: false, maximized: false, aspect: 0, mode: 0, tex: None, frame: (0, 0), want: (0, 0), want_since: Instant::now(), blank_since: None, sent: (0, 0), dual_sent: false, buttons: 0, last_pos: None, focused_once: false, drag: false, acc: (0.0, 0.0) }
    }
}

/// Pixel art must stay sharp when the game is enlarged; a shrunk frame is still smoothed.
const GAME_FILTER: egui::TextureOptions = egui::TextureOptions { magnification: egui::TextureFilter::Nearest, minification: egui::TextureFilter::Linear, wrap_mode: egui::TextureWrapMode::ClampToEdge, mipmap_mode: None };

impl Engine {
    pub(super) fn game_active(&self) -> bool {
        self.playing && self.xf.x.game.dock
    }

    pub(super) fn draw_game_pane(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let half: f32 = (ui.available_width() * 0.5).max(320.0);
        egui::Panel::right("eng_game").default_size(half).size_range(280.0..=3000.0).frame(theme::card()).show(ui, |ui| {
            self.game_pane_ui(ui, acts);
        });
    }

    pub(super) fn game_window(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if !(self.game_active() && self.xf.x.game.popped) {
            return;
        }
        let id: egui::ViewportId = egui::ViewportId::from_hash_of("kiln_game_window");
        let builder: egui::ViewportBuilder = egui::ViewportBuilder::default().with_title("Kiln game").with_inner_size([960.0, 560.0]);
        ctx.show_viewport_immediate(id, builder, |ctx, _class| {
            egui::CentralPanel::default().show(ctx, |ui| self.game_pane_ui(ui, acts));
            if ctx.input(|input| input.viewport().close_requested()) {
                self.xf.x.game.popped = false;
            }
        });
    }

    fn game_toolbar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        ui.horizontal_wrapped(|ui| {
            for (index, (name, tip)) in MODES.iter().enumerate() {
                if ui.selectable_label(self.xf.x.game.mode == index as u8, *name).on_hover_text(*tip).clicked() {
                    self.xf.x.game.mode = index as u8;
                }
            }
            ui.separator();
            egui::ComboBox::from_id_salt("game_aspect").selected_text(ASPECTS[self.xf.x.game.aspect].0).show_ui(ui, |ui| {
                for (index, entry) in ASPECTS.iter().enumerate() {
                    ui.selectable_value(&mut self.xf.x.game.aspect, index, entry.0);
                }
            });
            if theme::quiet_button(ui, "Undo edit", "Undo the last change made to the running game").clicked() {
                acts.push(Act::Call("play_undo", Value::Null, Rk::Quiet));
            }
            ui.separator();
            ui.selectable_value(&mut self.xf.x.game.maximized, true, "Maximise").on_hover_text("Give the game the whole window  Shift+Space leaves");
            if ui.selectable_label(self.xf.x.game.popped, "Pop out").on_hover_text("Show the game in its own window").clicked() {
                self.xf.x.game.popped = !self.xf.x.game.popped;
            }
            if self.xf.x.game.maximized && ui.button("Restore").clicked() {
                self.xf.x.game.maximized = false;
            }
            ui.label(egui::RichText::new("Esc stops the game").size(11.0).color(theme::BONE3));
        });
    }

    pub(super) fn game_pane_ui(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        self.game_toolbar(ui, acts);
        let ctx: egui::Context = ui.ctx().clone();
        let ppp: f32 = ctx.pixels_per_point();
        let avail: Rect = ui.available_rect_before_wrap();
        let want: (u32, u32) = fit_size(self.xf.x.game.aspect, (avail.width() * ppp, avail.height() * ppp));
        if want != self.xf.x.game.want {
            self.xf.x.game.want = want;
            self.xf.x.game.want_since = Instant::now();
        }
        if want != self.xf.x.game.sent && self.xf.x.game.want_since.elapsed().as_millis() > 250 {
            self.xf.x.game.sent = want;
            self.call("game_size", json!([want.0, want.1]), Rk::Quiet);
        }
        if let Some(host) = &mut self.host {
            if let Some(frame) = host.frame_game() {
                self.xf.x.game.frame = (frame.w, frame.h);
                let image: egui::ColorImage = egui::ColorImage::from_rgba_unmultiplied([frame.w, frame.h], &frame.rgba);
                self.xf.x.game.blank_since = None;
                match &mut self.xf.x.game.tex {
                    Some(texture) => texture.set(image, GAME_FILTER),
                    None => self.xf.x.game.tex = Some(ctx.load_texture("engine_game", image, GAME_FILTER)),
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(16));
        let playing_mode: bool = self.xf.x.game.mode == 0;
        let sense: egui::Sense = if playing_mode { egui::Sense::DRAG | egui::Sense::FOCUSABLE } else { egui::Sense::click_and_drag() };
        let (response, painter): (egui::Response, egui::Painter) = ui.allocate_painter(avail.size(), sense);
        crate::tabs::keyboard_owner(response.id);
        painter.rect_filled(response.rect, 0.0, Color32::from_rgb(14, 11, 10));
        let Some(texture) = self.xf.x.game.tex.clone() else {
            let waited: Duration = self.xf.x.game.blank_since.get_or_insert_with(Instant::now).elapsed();
            let text: &str = if waited.as_secs() >= 8 { "No picture from the game yet.\nIf this stays, the engine program is out of date (run ./install.sh) or the scene failed: see Output." } else { "Starting the game..." };
            painter.text(response.rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(14.0), theme::BONE3);
            return;
        };
        let (frame_w, frame_h): (f32, f32) = (self.xf.x.game.frame.0 as f32 / ppp, self.xf.x.game.frame.1 as f32 / ppp);
        let scale: f32 = (response.rect.width() / frame_w.max(1.0)).min(response.rect.height() / frame_h.max(1.0)).max(0.01);
        let image: Rect = Rect::from_center_size(response.rect.center(), vec2(frame_w * scale, frame_h * scale));
        let k: f32 = scale / ppp;
        painter.image(texture.id(), image, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let to_view = |point: Pos2| -> (f32, f32) { ((point.x - image.left()) / k, (point.y - image.top()) / k) };
        if response.clicked() || response.drag_started() || (response.hovered() && ctx.input(|input| input.pointer.any_pressed())) || !self.xf.x.game.focused_once {
            response.request_focus();
            self.xf.x.game.focused_once = true;
        }
        if response.has_focus() {
            ctx.memory_mut(|memory| memory.set_focus_lock_filter(response.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false }));
        }
        let mode: u8 = self.xf.x.game.mode;
        if mode == 0 {
            self.game_forward_input(&response, &to_view);
            return;
        }
        ui.output_mut(|output| output.cursor_icon = egui::CursorIcon::Crosshair);
        painter.text(response.rect.left_top() + vec2(8.0, 6.0), egui::Align2::LEFT_TOP, format!("{}   {}", MODES[mode as usize].0, if self.remote_sel.is_empty() { "click a part".to_string() } else { self.remote_sel.clone() }), egui::FontId::proportional(11.5), theme::EMBER_HI);
        if response.clicked() {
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

    fn game_forward_input(&mut self, response: &egui::Response, to_view: &dyn Fn(Pos2) -> (f32, f32)) {
        let ctx: egui::Context = response.ctx.clone();
        let Some(host) = &mut self.host else { return };
        if let Some(point) = response.hover_pos().or(response.interact_pointer_pos()) {
            let (x, y): (f32, f32) = to_view(point);
            let moved: bool = self.xf.x.game.last_pos.is_none_or(|last| (last.0 - x).abs() + (last.1 - y).abs() > 0.5);
            let events: Vec<egui::Event> = ctx.input(|input| input.events.clone());
            let mut sent: bool = false;
            for event in &events {
                match event {
                    egui::Event::PointerButton { button, pressed, .. } => {
                        let code: i32 = match button {
                            egui::PointerButton::Primary => 1,
                            egui::PointerButton::Secondary => 2,
                            egui::PointerButton::Middle => 3,
                            _ => 0,
                        };
                        if code > 0 && (response.hovered() || response.dragged() || !*pressed) {
                            let bit: i32 = 1 << (code - 1);
                            if *pressed {
                                self.xf.x.game.buttons |= bit;
                            } else {
                                self.xf.x.game.buttons &= !bit;
                            }
                            host.mouse(x, y, self.xf.x.game.buttons, code, *pressed, 0.0);
                            sent = true;
                        }
                    }
                    egui::Event::MouseWheel { delta, .. } if response.hovered() => {
                        let code: i32 = if delta.y > 0.0 { 4 } else if delta.y < 0.0 { 5 } else if delta.x > 0.0 { 6 } else { 7 };
                        host.mouse(x, y, self.xf.x.game.buttons, code, true, 1.0);
                        host.mouse(x, y, self.xf.x.game.buttons, code, false, 0.0);
                    }
                    _ => {}
                }
            }
            if moved && !sent {
                host.mouse(x, y, self.xf.x.game.buttons, 0, false, 0.0);
            }
            self.xf.x.game.last_pos = Some((x, y));
        }
        if response.has_focus() {
            let events: Vec<egui::Event> = ctx.input(|input| input.events.clone());
            for event in &events {
                match event {
                    egui::Event::Key { key, pressed, modifiers, repeat, .. } if (!*repeat || *pressed) && *key != egui::Key::Escape => {
                        if let Some(code) = super::view::godot_key_pub(*key) {
                            let mods: i32 = (modifiers.shift as i32) | ((modifiers.ctrl as i32) << 1) | ((modifiers.alt as i32) << 2);
                            host.key(code, 0, *pressed, mods);
                        }
                    }
                    egui::Event::Text(text) => {
                        for letter in text.chars() {
                            host.key(letter as i64, letter as u32, true, 0);
                            host.key(letter as i64, letter as u32, false, 0);
                        }
                    }
                    _ => {}
                }
            }
        }
        let _ = Stroke::NONE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_uses_the_whole_pane() {
        assert_eq!(fit_size(0, (800.0, 600.0)), (800, 600));
    }

    #[test]
    fn ratios_fit_inside_the_pane() {
        assert_eq!(fit_size(1, (1600.0, 900.0)), (1600, 900));
        let (w, h): (u32, u32) = fit_size(1, (1000.0, 1000.0));
        assert_eq!(w, 1000);
        assert!((h as f32 - 562.5).abs() < 1.0);
        let (pw, ph): (u32, u32) = fit_size(5, (1000.0, 1000.0));
        assert!(ph > pw);
    }

    #[test]
    fn fixed_sizes_ignore_the_pane() {
        assert_eq!(fit_size(6, (300.0, 200.0)), (1280, 720));
        assert_eq!(fit_size(7, (300.0, 200.0)), (1920, 1080));
    }

    #[test]
    fn sizes_are_clamped_for_the_frame_buffer() {
        assert_eq!(fit_size(0, (10.0, 10.0)), (64, 64));
        assert_eq!(fit_size(0, (9000.0, 9000.0)), (4096, 2304));
    }
}
