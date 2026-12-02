use super::*;
use eframe::egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Drag {
    Paint,
    Box,
    Pan,
    Orbit,
    PanScene,
    Move2d,
    Rotate2d,
    Scale2d(u8),
    Move3d(usize),
    Rotate3d(usize, f32),
    Scale3d(usize),
    Look,
    ZoomDrag,
    Guide(bool),
    Rect2d(u8),
    Poly,
    Ruler,
    Plane3d(usize),
    Handle,
    GmBox,
}

pub(super) fn godot_key_pub(k: egui::Key) -> Option<i64> {
    godot_key(k)
}
fn godot_key(k: egui::Key) -> Option<i64> {
    use egui::Key::*;
    let s = |n: i64| 4194304 + n;
    Some(match k {
        Escape => s(1),
        Tab => s(2),
        Backspace => s(4),
        Enter => s(5),
        Insert => s(7),
        Delete => s(8),
        Home => s(13),
        End => s(14),
        ArrowLeft => s(15),
        ArrowUp => s(16),
        ArrowRight => s(17),
        ArrowDown => s(18),
        PageUp => s(19),
        PageDown => s(20),
        Space => 32,
        F1 => s(28),
        F2 => s(29),
        F3 => s(30),
        F4 => s(31),
        F5 => s(32),
        F6 => s(33),
        F7 => s(34),
        F8 => s(35),
        F9 => s(36),
        F10 => s(37),
        F11 => s(38),
        F12 => s(39),
        Num0 => 48,
        Num1 => 49,
        Num2 => 50,
        Num3 => 51,
        Num4 => 52,
        Num5 => 53,
        Num6 => 54,
        Num7 => 55,
        Num8 => 56,
        Num9 => 57,
        Colon => 58,
        Comma => 44,
        Backslash => 92,
        Slash => 47,
        Pipe => 124,
        Questionmark => 63,
        Exclamationmark => 33,
        OpenBracket => 91,
        CloseBracket => 93,
        OpenCurlyBracket => 123,
        CloseCurlyBracket => 125,
        Backtick => 96,
        Minus => 45,
        Period => 46,
        Plus => 43,
        Equals => 61,
        Semicolon => 59,
        Quote => 39,
        A => 65,
        B => 66,
        C => 67,
        D => 68,
        E => 69,
        F => 70,
        G => 71,
        H => 72,
        I => 73,
        J => 74,
        K => 75,
        L => 76,
        M => 77,
        N => 78,
        O => 79,
        P => 80,
        Q => 81,
        R => 82,
        S => 83,
        T => 84,
        U => 85,
        V => 86,
        W => 87,
        X => 88,
        Y => 89,
        Z => 90,
        _ => return None,
    })
}

use crate::util::shared::seg_dist;

impl Engine {
    pub(super) fn draw_center(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        egui::CentralPanel::default()
            .frame(theme::card().inner_margin(egui::Margin::same(6)))
            .show_inside(ui, |ui| self.draw_center_inner(ui, acts));
    }

    pub(super) fn center_after_close(&mut self, closed: usize) {
        self.center = if self.xf.station == forge::Station::Code && !self.open_files.is_empty() {
            closed.min(self.open_files.len() - 1) + 1
        } else {
            0
        };
    }
    pub(super) fn scene_tabs(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, dirty: bool) {
        let _ = &acts;
        let cur = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default();
        let mut close_tab: Option<usize> = None;
        let mut close_others: Option<usize> = None;
        let mut close_right: Option<usize> = None;
        let mut go: Option<String> = None;
        let mut reorder: Option<(usize, usize)> = None;
        ui.spacing_mut().item_spacing.x = 3.0;
        let seen_id = egui::Id::new("scene_tabs_seen");
        let switched: bool = ui.ctx().data_mut(|d| d.get_temp::<String>(seen_id).as_deref() != Some(cur.as_str()));
        if switched {
            ui.ctx().data_mut(|d| d.insert_temp(seen_id, cur.clone()));
        }
        for (i, t) in self.xf.tabs.clone().iter().enumerate() {
            let n = t.rsplit('/').next().unwrap_or(t);
            let (clicked, closed, tab_resp) = tab_chip(ui, *t == cur, n, "Close this scene");
            let tab_resp = tab_resp.interact(egui::Sense::click_and_drag()).on_hover_text(t);
            if *t == cur && switched {
                tab_resp.scroll_to_me(None);
            }
            if tab_resp.drag_started() {
                tab_resp.dnd_set_drag_payload(SceneTab(i));
            }
            if let Some(from) = tab_resp.dnd_release_payload::<SceneTab>() {
                reorder = Some((from.0, i));
            }
            if clicked && *t != cur {
                go = Some(t.clone());
            }
            if closed {
                close_tab = Some(i);
            }
            tab_resp.context_menu(|ui| {
                if *t == cur {
                    if crate::theme::btn(ui, "Save").clicked() {
                        self.call("save", json!([]), Rk::Saved(false));
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Save as…").clicked() {
                        self.ops_cmd(super::scene_ops::Cmd::Ask(super::scene_ops::Ask::Text {
                            title: "Save scene as".into(),
                            text: t.clone(),
                            kind: super::scene_ops::Tk::SaveAs,
                        }));
                        ui.close();
                    }
                }
                if crate::theme::btn(ui, "Run this scene").clicked() {
                    if *t == cur && dirty {
                        self.call("save", json!([]), Rk::Saved(true));
                    } else {
                        self.play(Some(t.clone()));
                    }
                    ui.close();
                }
                if crate::theme::btn(ui, "Show in the Library").clicked() {
                    self.reveal_in_library(t);
                    ui.close();
                }
                ui.separator();
                if crate::theme::btn(ui, "Close").clicked() {
                    close_tab = Some(i);
                    ui.close();
                }
                if crate::theme::btn(ui, "Close the others").clicked() {
                    close_others = Some(i);
                    ui.close();
                }
                if crate::theme::btn(ui, "Close the ones to the right").clicked() {
                    close_right = Some(i);
                    ui.close();
                }
                ui.separator();
                if crate::theme::btn(ui, "Copy the res:// path").clicked() {
                    ui.ctx().copy_text(t.clone());
                    ui.close();
                }
            });
        }
        if let Some((from, to)) = reorder {
            if from != to && from < self.xf.tabs.len() && to < self.xf.tabs.len() {
                let moved: String = self.xf.tabs.remove(from);
                self.xf.tabs.insert(to, moved);
            }
        }
        if let Some(i) = close_others {
            let keep: String = self.xf.tabs[i].clone();
            let gone: Vec<String> = self.xf.tabs.iter().filter(|x| **x != keep).cloned().collect();
            self.xf.x.closed_scenes.extend(gone);
            self.xf.tabs = vec![keep.clone()];
            if keep != cur {
                go = Some(keep);
            }
        }
        if let Some(i) = close_right {
            let gone: Vec<String> = self.xf.tabs.split_off(i + 1);
            self.xf.x.closed_scenes.extend(gone);
            if !self.xf.tabs.contains(&cur) {
                go = self.xf.tabs.last().cloned();
            }
        }
        if close_tab.is_some_and(|i| self.xf.tabs.get(i) == Some(&cur)) && dirty && self.xf.x.ep.prefs.confirm_discard {
            self.ops_cmd(scene_ops::Cmd::Close);
        } else if let Some(i) = close_tab {
            let t = self.xf.tabs.remove(i);
            self.xf.x.closed_scenes.push(t.clone());
            if t == cur {
                go = self.xf.tabs.last().cloned();
            }
        }
        if let Some(t) = go {
            acts.push(Act::OpenScene(t));
        }
        ui.separator();
    }
    fn play_cluster(&mut self, ui: &mut egui::Ui) {
        if self.host.is_none() || self.xf.x.start_open || self.proj.is_none() {
            return;
        }
        let ready: bool = self.host.as_ref().is_some_and(|h| h.is_ready());
        let playing: bool = self.playing;
        let paused: bool = self.xf.paused_game;
        let mut cmds: super::menubar::Transport = Default::default();
        theme::enabled_group(ui, ready, "The engine is still starting", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let white: Color32 = Color32::WHITE;
            if playing {
                if play_chip(ui, "stop", "Stop", "Stop the game (Esc)", theme::STOP_FILL, white).clicked() {
                    cmds.stop = true;
                }
                let (glyph, label, tip) = if paused { ("play", "Resume", "Carry on (F7)") } else { ("pause", "Pause", "Freeze the game (F7)") };
                if play_chip(ui, glyph, label, tip, theme::INK3, if paused { theme::MOSS } else { theme::WARN }).clicked() {
                    cmds.pause = true;
                }
                if play_chip(ui, "step_frame", "Step", "Run one frame (F8)", theme::INK3, theme::BONE).clicked() {
                    cmds.step = true;
                }
            } else {
                if play_chip(ui, "play", "Play", "Play the game: the project's main scene (F5)", theme::PLAY_FILL, white).clicked() {
                    cmds.play = true;
                }
                if play_chip(ui, "play_scene", "Play scene", "Play only the scene that is open (F6)", theme::PLAY_FILL.gamma_multiply(0.45), Color32::from_rgb(170, 220, 150))
                    .clicked()
                {
                    cmds.play_scene = true;
                }
            }
        });
        let t = &mut self.xf.x.tr_cmd;
        t.stop |= cmds.stop;
        t.pause |= cmds.pause;
        t.step |= cmds.step;
        t.play |= cmds.play;
        t.play_scene |= cmds.play_scene;
        ui.separator();
    }

    fn draw_center_inner(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let docs_here = self.xf.x.ep.doc_open && self.xf.station == forge::Station::Code;
        if self.xf.station == forge::Station::Code && self.open_files.is_empty() && !docs_here {
            self.code_welcome(ui, acts);
            return;
        }
        let mut close: Option<usize> = None;
        let center = self.center;
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
            self.play_cluster(ui);
            egui::ScrollArea::horizontal()
                .id_salt("engine_center_tabs")
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let dirty = self.scene.as_ref().is_some_and(|s| s.dirty);
                        if self.xf.station != forge::Station::Code {
                            self.main_screen_switcher(ui, dirty);
                            if !self.open_files.is_empty() || !self.emb.is_empty() {
                                ui.separator();
                            }
                        }
                        if self.xf.station != forge::Station::Code {
                            self.scene_tabs(ui, acts, dirty);
                            let scene_dir: PathBuf = self.project().unwrap_or_default();
                            theme::icon_menu(ui, "plus", "Create a scene: flat, 3D, screen or empty  Ctrl+N", |ui| {
                                super::library::new_scene_menu(ui, &scene_dir, acts);
                            });
                        }
                        for (i, f) in self.open_files.iter().enumerate() {
                            let n = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            let (clicked, closed, _) =
                                tab_chip(ui, center == i + 1, &format!("{}{}", n, if f.text != f.saved { " •" } else { "" }), "Close");
                            if clicked {
                                self.center = i + 1;
                                self.xf.x.ep.doc_front = false;
                            }
                            if closed {
                                close = Some(i);
                            }
                        }
                        if docs_here {
                            let (clicked, closed, _) = tab_chip(ui, self.xf.x.ep.doc_front, "Reference", "Close the Reference");
                            if clicked {
                                self.xf.x.ep.doc_front = true;
                            }
                            if closed {
                                self.xf.x.ep.doc_open = false;
                            }
                        }
                        let n_files: usize = self.open_files.len();
                        let mut close_emb: Option<usize> = None;
                        for (k, e) in self.emb.iter().enumerate() {
                            let nm = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            let (clicked, closed, _) =
                                tab_chip(ui, center == n_files + 1 + k, &format!("✎ {nm}"), "Close this editor (saves first)");
                            if clicked {
                                self.center = n_files + 1 + k;
                            }
                            if closed {
                                close_emb = Some(k);
                            }
                        }
                        if let Some(k) = close_emb {
                            self.close_embedded(k);
                        }
                    });
                });
            });
        });
        if let Some(i) = close.filter(|i| *i < self.open_files.len()) {
            let mut f = self.open_files.remove(i);
            if f.text != f.saved {
                self.save_open_file(&mut f);
            }
            if f.text != f.saved {
                self.open_files.insert(i, f);
                return;
            }
            self.center_after_close(i);
            if self.xf.station == forge::Station::Code && self.open_files.is_empty() {
                self.code_welcome(ui, acts);
                return;
            }
        }
        let n_files = self.open_files.len();
        if self.center > n_files + self.emb.len() {
            self.center = 0;
        }
        if docs_here && self.xf.x.ep.doc_open && (self.xf.x.ep.doc_front || self.open_files.is_empty()) {
            self.docs_page(ui);
            return;
        }
        if self.xf.station == forge::Station::Code && self.open_files.is_empty() {
            self.code_welcome(ui, acts);
            return;
        }
        if self.center == 0 {
            if self.scene.is_none() {
                self.welcome(ui, acts);
            } else {
                self.draw_view(ui, acts);
            }
        } else if self.center > n_files {
            self.draw_embedded(ui, self.center - n_files - 1);
        } else {
            self.draw_file(ui, acts);
        }
    }

    pub(super) fn draw_view(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let temp_flip = ui.ctx().input(|i| i.modifiers.command);
        let snap_on = self.xf.snap != temp_flip;
        let vertex_now: bool = ui.ctx().input(|i| i.key_down(egui::Key::V));
        if vertex_now != self.xf.x.vertex_sent {
            self.xf.x.vertex_sent = vertex_now;
            self.call("snap", json!([{"vertex": vertex_now}]), Rk::Quiet);
        }
        let want_snap = (
            snap_on,
            self.xf.local,
            (self.xf.step * 100.0) as i32
                + (self.xf.x.arrange.rot_step * 10.0) as i32 * 1_000_000
                + (self.xf.x.arrange.scale_step * 100.0) as i32 * 100_000,
        );
        if want_snap != self.xf.sent {
            self.xf.sent = want_snap;
            let st = self.xf.step;
            self.call("snap", json!([{"on": snap_on, "local": self.xf.local, "move": st, "rot": self.xf.x.arrange.rot_step, "scale": self.xf.x.arrange.scale_step}]), Rk::Quiet);
        }
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let scene3 = self.scene.as_ref().is_some_and(|s| s.is3d);
        let is3d = (scene3 || self.xf.force3d) && !self.xf.mode2d;
        let avail = ui.available_rect_before_wrap();
        let want = {
            let (w, h) = ((avail.width() * ppp).clamp(320.0, 2560.0), (avail.height() * ppp).clamp(240.0, 1600.0));
            let budget: f32 = match crate::wallpaper::config().view_quality {
                0 => 600_000.0,
                1 => 3_200_000.0,
                _ => f32::MAX,
            };
            let k: f32 = if w * h > budget { (budget / (w * h)).sqrt() } else { 1.0 };
            (((w * k) as u32).max(320), ((h * k) as u32).max(240))
        };
        if want != self.want {
            self.want = want;
            self.want_since = Instant::now();
        }
        if want != self.sent_size {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(95));
        }
        if want != self.sent_size && self.xf.x.size_sent_at.is_none_or(|at| at.elapsed().as_millis() > 90) {
            self.xf.x.size_sent_at = Some(Instant::now());
            self.sent_size = want;
            let sent: (u32, u32) = if self.xf.nav.quad { ((want.0 * 3 + 1) / 2, want.1) } else { want };
            self.call("size", json!([sent.0, sent.1]), Rk::Quiet);
        }
        let mut got_frame: bool = false;
        if let Some(h) = &mut self.host {
            if let Some(f) = h.frame() {
                got_frame = true;
                self.frame_size = if self.xf.nav.quad {
                    (f.w * 2 / 3, f.h)
                } else if self.xf.nav.two && scene3 {
                    (f.w / 2, f.h)
                } else {
                    (f.w, f.h)
                };
                self.fps.1 += 1;
                if let Some(sent) = self.xf.x.cam_sent.take() {
                    self.xf.x.latency_ms = sent.elapsed().as_secs_f32() * 1000.0;
                }
                {
                    let mid = (f.h / 2 * f.w + f.w / 2) * 4;
                    if f.rgba.len() >= mid + 4 {
                        self.xf.x.view_px = [f.rgba[mid], f.rgba[mid + 1], f.rgba[mid + 2], f.rgba[mid + 3]];
                    }
                }
                let img = crate::tabs::engine::host::frame_image(&f, scene3);
                h.recycle(f);
                match &mut self.tex {
                    Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                    None => self.tex = Some(ctx.load_texture("engine_view", img, egui::TextureOptions::LINEAR)),
                }
            }
        }
        let open_path: String = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default();
        if got_frame {
            self.xf.x.view_frame_for = open_path.clone();
            self.xf.x.view_kicks = 0;
        } else if self.xf.x.view_frame_for != open_path
            && !self.playing
            && self.xf.x.view_open_at.is_some_and(|t| t.elapsed() > Duration::from_millis(500 * (self.xf.x.view_kicks as u64 + 1)))
            && self.xf.x.view_kicks < 8
        {
            self.xf.x.view_kicks += 1;
            self.sent_size = (want.0, want.1 + 1);
            self.want_since = Instant::now() - Duration::from_secs(1);
            let kick: (u32, u32) = if self.xf.nav.quad { ((want.0 * 3 + 1) / 2, want.1 + 1) } else { (want.0, want.1 + 1) };
            self.call("size", json!([kick.0, kick.1]), Rk::Quiet);
            self.send_cams();
        }
        if self.fps.0.elapsed().as_secs_f32() >= 1.0 {
            self.fps = (Instant::now(), 0, self.fps.1);
        }
        let waiting: bool = self.xf.x.view_frame_for != open_path;
        let busy = self.playing || self.view_drag.is_some() || self.xf.nav.is_busy();
        ctx.request_repaint_after(Duration::from_millis(if busy {
            (1000 / super::host::display_hz().max(30)) as u64
        } else if waiting {
            60
        } else {
            120
        }));
        let (resp, painter) = ui.allocate_painter(avail.size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(resp.rect);
        painter.rect_filled(resp.rect, 8.0, Color32::from_rgb(20, 18, 17));
        let Some(t) = self.tex.clone() else {
            crate::loader::paint(ui, resp.rect, "Drawing your scene…", "Waiting for the first picture");
            return;
        };
        let (fw, fh) = (self.frame_size.0 as f32 / ppp, self.frame_size.1 as f32 / ppp);
        let split: bool = self.xf.nav.two && !self.xf.nav.quad && scene3 && !self.playing;
        let main_area: Rect =
            if split { Rect::from_min_size(resp.rect.min, vec2(resp.rect.width() * 0.5, resp.rect.height())) } else { resp.rect };
        let sc = (main_area.width() / fw).min(main_area.height() / fh).max(0.01);
        let img = Rect::from_center_size(main_area.center(), vec2(fw * sc, fh * sc));
        let k = sc / ppp;
        self.xf.x.view_rects = (resp.rect, img);
        let quad: bool = self.xf.nav.quad && scene3;
        painter.image(
            t.id(),
            img,
            Rect::from_min_max(
                pos2(0.0, 0.0),
                pos2(
                    if quad {
                        2.0 / 3.0
                    } else if split {
                        0.5
                    } else {
                        1.0
                    },
                    1.0,
                ),
            ),
            Color32::WHITE,
        );
        let mut quad_pick: Option<u8> = None;
        if split {
            let shown: u8 =
                if self.xf.nav.two_view != self.xf.nav.quad_view { self.xf.nav.two_view.min(3) } else { (self.xf.nav.quad_view + 1) % 4 };
            let pane: Rect = img.translate(vec2(resp.rect.width() * 0.5, 0.0));
            painter.image(t.id(), pane, Rect::from_min_max(pos2(0.5, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            painter.line_segment([resp.rect.center_top(), resp.rect.center_bottom()], egui::Stroke::new(2.0, theme::INK3));
            let title: Rect = Rect::from_min_size(pane.left_bottom() + vec2(8.0, -30.0), vec2(150.0, 22.0));
            let hit = ui
                .interact(title, resp.id.with("two_title"), egui::Sense::click())
                .on_hover_text("Click to work in this view. Right-click for its options.")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            painter.rect_filled(title, 3.0, theme::INK0.gamma_multiply(0.85));
            painter.text(
                title.center(),
                egui::Align2::CENTER_CENTER,
                SIDE_NAMES[shown as usize],
                egui::FontId::proportional(12.0),
                if hit.hovered() { theme::EMBER_HI } else { theme::BONE2 },
            );
            if hit.clicked() {
                quad_pick = Some(shown);
            }
            hit.context_menu(|ui| {
                self.side_menu(ui, shown, true);
            });
        }
        if quad {
            let active: u8 = self.xf.nav.quad_view.min(3);
            let sides: Vec<u8> = (0..4u8).filter(|v| *v != active).collect();
            let pane_w: f32 = (resp.rect.width() * 0.26).clamp(120.0, 300.0);
            let pane_h: f32 = pane_w * 0.62;
            for (k, view_id) in sides.iter().enumerate() {
                let pane: Rect = Rect::from_min_size(
                    pos2(resp.rect.right() - pane_w - 8.0, resp.rect.top() + 8.0 + k as f32 * (pane_h + 8.0)),
                    vec2(pane_w, pane_h),
                );
                let hit = ui
                    .interact(pane, resp.id.with(("quad_pane", k)), egui::Sense::click())
                    .on_hover_text("Click to work in this view. Right-click for its options.")
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                painter.image(
                    t.id(),
                    pane,
                    Rect::from_min_max(pos2(2.0 / 3.0, k as f32 / 3.0), pos2(1.0, (k as f32 + 1.0) / 3.0)),
                    Color32::WHITE,
                );
                painter.rect_stroke(
                    pane,
                    2.0,
                    egui::Stroke::new(if hit.hovered() { 2.0 } else { 1.0 }, if hit.hovered() { theme::EMBER_HI } else { theme::LINE }),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    pane.left_top() + vec2(6.0, 4.0),
                    egui::Align2::LEFT_TOP,
                    SIDE_NAMES[*view_id as usize],
                    egui::FontId::proportional(12.0),
                    theme::BONE2,
                );
                if hit.clicked() {
                    quad_pick = Some(*view_id);
                }
                let view_id: u8 = *view_id;
                hit.context_menu(|ui| {
                    self.side_menu(ui, view_id, false);
                });
            }
        }
        if let Some(target) = quad_pick {
            self.pick_quad_view(target);
        }
        if self.playing {
            painter.text(
                resp.rect.right_top() + vec2(-8.0, 6.0),
                egui::Align2::RIGHT_TOP,
                format!("{} fps", self.fps.2),
                egui::FontId::monospace(11.0),
                theme::BONE3,
            );
        }
        if resp.clicked() || resp.drag_started() {
            resp.request_focus();
        }
        let to_view = |p: Pos2| ((p.x - img.left()) / k, (p.y - img.top()) / k);
        let to_screen = |x: f32, y: f32| pos2(img.left() + x * k, img.top() + y * k);
        let mapper = nav::Mapper {
            origin_x: img.left(),
            origin_y: img.top(),
            k,
            zoom: self.cam2[0],
            offset_x: self.cam2[1],
            offset_y: self.cam2[2],
        };

        if self.playing && !self.game_active() {
            let Some(h) = &mut self.host else { return };
            if let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos()) {
                let (x, y) = to_view(p);
                let moved = self.last_pos.is_none_or(|l| (l.0 - x).abs() + (l.1 - y).abs() > 0.5);
                let evs = ui.input(|i| i.events.clone());
                let mut sent = false;
                for e in &evs {
                    match e {
                        egui::Event::PointerButton { button, pressed, .. } => {
                            let b = match button {
                                egui::PointerButton::Primary => 1,
                                egui::PointerButton::Secondary => 2,
                                egui::PointerButton::Middle => 3,
                                _ => 0,
                            };
                            if b > 0 && (resp.hovered() || resp.dragged() || !*pressed) {
                                let bit = 1 << (b - 1);
                                if *pressed {
                                    self.buttons |= bit;
                                } else {
                                    self.buttons &= !bit;
                                }
                                h.mouse(x, y, self.buttons, b, *pressed, 0.0);
                                sent = true;
                            }
                        }
                        egui::Event::MouseWheel { delta, .. } if resp.hovered() => {
                            let b = if delta.y > 0.0 {
                                4
                            } else if delta.y < 0.0 {
                                5
                            } else if delta.x > 0.0 {
                                6
                            } else {
                                7
                            };
                            h.mouse(x, y, self.buttons, b, true, 1.0);
                            h.mouse(x, y, self.buttons, b, false, 0.0);
                        }
                        _ => {}
                    }
                }
                if moved && !sent {
                    h.mouse(x, y, self.buttons, 0, false, 0.0);
                }
                self.last_pos = Some((x, y));
            }
            if resp.has_focus() {
                let evs = ui.input(|i| i.events.clone());
                let mods = |m: &egui::Modifiers| (m.shift as i32) | ((m.ctrl as i32) << 1) | ((m.alt as i32) << 2);
                for e in &evs {
                    match e {
                        egui::Event::Key { key, pressed, modifiers, repeat, .. } if (!*repeat || *pressed) && *key != egui::Key::Escape => {
                            if let Some(kc) = godot_key(*key) {
                                h.key(kc, 0, *pressed, mods(modifiers));
                            }
                        }
                        egui::Event::Text(t) => {
                            for c in t.chars() {
                                h.key(c as i64, c as u32, true, 0);
                                h.key(c as i64, c as u32, false, 0);
                            }
                        }
                        _ => {}
                    }
                }
            }
            painter.text(
                resp.rect.left_top() + vec2(8.0, 6.0),
                egui::Align2::LEFT_TOP,
                "Playing: click the view to give it the keyboard, Esc stops",
                egui::FontId::proportional(12.0),
                theme::BONE3,
            );
            return;
        }

        if !is3d && self.xf.nav.grid {
            grid2d::draw_grid(&painter, resp.rect, &mapper);
        }
        if !is3d {
            self.draw_screen_frame(&painter, &mapper);
            if self.xf.nav.show_origin {
                let (ox, oy) = mapper.to_screen(0.0, 0.0);
                let cross = painter.with_clip_rect(resp.rect);
                cross.line_segment([pos2(ox - 14.0, oy), pos2(ox + 14.0, oy)], Stroke::new(2.0, Color32::from_rgb(230, 80, 80)));
                cross.line_segment([pos2(ox, oy - 14.0), pos2(ox, oy + 14.0)], Stroke::new(2.0, Color32::from_rgb(90, 200, 90)));
            }
        }
        if self.xf.x.play_heat.show {
            if let Some(scene) = self.scene.as_ref().map(|s| s.path.clone()) {
                let size = (self.frame_size.0 as f32, self.frame_size.1 as f32);
                let (camera, ortho) = (self.cam3, self.xf.nav.ortho);
                let scene = if scene.starts_with("res://") { scene } else { format!("res://{scene}") };
                self.xf.x.play_heat.draw(&painter.with_clip_rect(resp.rect), &scene, if is3d { 3 } else { 2 }, |at| {
                    if is3d {
                        gizmo_live::project(&camera, ortho, size, glam::Vec3::from_array(at)).map(|p| to_screen(p[0], p[1]))
                    } else {
                        let (x, y) = mapper.to_screen(at[0], at[1]);
                        Some(pos2(x, y))
                    }
                });
            }
        }
        if !is3d && self.xf.nav.rulers && resp.hovered() && self.view_drag.is_none() {
            if let Some(i) = ctx
                .input(|input| input.pointer.hover_pos())
                .filter(|pt| grid2d::ruler_under(resp.rect, *pt).is_none())
                .and_then(|pt| grid2d::guide_hit(&mapper, &self.xf.nav.guides, pt, 5.0))
            {
                ctx.set_cursor_icon(if self.xf.nav.guides[i].vertical {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
            }
        }
        if !is3d && self.xf.nav.rulers {
            let mut shown = self.xf.nav.guides.clone();
            if let Some(g) = self.xf.nav.drawing_guide {
                shown.push(g);
            }
            grid2d::draw_guides(&painter, resp.rect, &mapper, &shown);
            grid2d::draw_rulers(&painter, resp.rect, &mapper);
        }
        let live_info: Option<Value> =
            gizmo_live::live(&self.info, &self.cam3, &self.cam2, self.xf.nav.ortho, (self.frame_size.0 as f32, self.frame_size.1 as f32));
        let info: Value = live_info.clone().unwrap_or_else(|| self.info.clone());
        let k_info = info["k"].as_str().unwrap_or("").to_string();
        let stale_gizmos: bool = ((live_info.is_none() && self.xf.nav.is_busy()) || want != self.sent_size) && self.view_drag.is_none();
        let wrong_view: bool = k_info == (if is3d { "2d" } else { "3d" }) && (scene3 || is3d);
        let k_info = if stale_gizmos || wrong_view { String::new() } else { k_info };
        let f32s =
            |v: &Value| v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<f32>>()).unwrap_or_default();
        let (gt, rr) = (f32s(&info["gt"]), f32s(&info["r"]));
        let o3 = f32s(&info["o"]);
        let units = f32s(&info["u"]);
        let ax3: Vec<Vec<f32>> = info["ax"].as_array().map(|a| a.iter().map(f32s).collect()).unwrap_or_default();
        let ember = Stroke::new(1.5, theme::EMBER);
        if k_info == "2d" && gt.len() == 6 && rr.len() == 4 {
            let map = |px: f32, py: f32| to_screen(gt[0] * px + gt[2] * py + gt[4], gt[1] * px + gt[3] * py + gt[5]);
            if rr[2] > 0.0 || rr[3] > 0.0 {
                let c = [map(rr[0], rr[1]), map(rr[0] + rr[2], rr[1]), map(rr[0] + rr[2], rr[1] + rr[3]), map(rr[0], rr[1] + rr[3])];
                for i in 0..4 {
                    painter.line_segment([c[i], c[(i + 1) % 4]], ember);
                }
            }
            let o = to_screen(gt[4], gt[5]);
            let (red, green) = (Color32::from_rgb(230, 80, 80), Color32::from_rgb(90, 200, 90));
            match self.xf.tool {
                1 => {
                    painter.arrow(o, vec2(46.0, 0.0), Stroke::new(2.0, red));
                    painter.arrow(o, vec2(0.0, 46.0), Stroke::new(2.0, green));
                }
                2 => {
                    painter.circle_stroke(o, 46.0, Stroke::new(2.0, Color32::from_rgb(90, 140, 240)));
                }
                3 => {
                    for (d, c) in [(vec2(46.0, 0.0), red), (vec2(0.0, 46.0), green)] {
                        painter.line_segment([o, o + d], Stroke::new(2.0, c));
                        painter.rect_filled(Rect::from_center_size(o + d, vec2(9.0, 9.0)), 1.0, c);
                    }
                    painter.rect_filled(Rect::from_center_size(o + vec2(14.0, 14.0), vec2(9.0, 9.0)), 1.0, theme::EMBER_HI);
                }
                4 => {
                    let local = Rect::from_min_size(pos2(rr[0], rr[1]), vec2(rr[2], rr[3]));
                    for p in [
                        local.left_top(),
                        local.center_top(),
                        local.right_top(),
                        local.right_center(),
                        local.right_bottom(),
                        local.center_bottom(),
                        local.left_bottom(),
                        local.left_center(),
                    ] {
                        painter.rect_filled(Rect::from_center_size(map(p.x, p.y), vec2(9.0, 9.0)), 1.5, theme::EMBER_HI);
                    }
                }
                _ => {}
            }
            painter.circle_filled(o, 4.0, theme::EMBER);
        } else if k_info == "3d" && o3.len() == 2 && ax3.len() == 3 && units.len() == 3 {
            let o = to_screen(o3[0], o3[1]);
            let cols = [Color32::from_rgb(230, 80, 80), Color32::from_rgb(90, 200, 90), Color32::from_rgb(90, 140, 240)];
            let rings: Vec<Vec<Option<Pos2>>> = info["rg"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|r| {
                            r.as_array()
                                .map(|pts| {
                                    pts.iter()
                                        .map(|q| {
                                            q.as_array().filter(|v| v.len() == 2).map(|v| {
                                                to_screen(v[0].as_f64().unwrap_or(0.0) as f32, v[1].as_f64().unwrap_or(0.0) as f32)
                                            })
                                        })
                                        .collect()
                                })
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();
            for i in 0..3 {
                match self.xf.tool {
                    1 => {
                        if ax3[i].len() == 2 {
                            let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]);
                            if d.length() > 0.5 {
                                let e = o + d.normalized() * 60.0;
                                painter.arrow(o, e - o, Stroke::new(2.5, cols[i]));
                            }
                        }
                    }
                    2 => {
                        if let Some(r) = rings.get(i) {
                            for w in r.windows(2) {
                                if let (Some(a), Some(b)) = (w[0], w[1]) {
                                    painter.line_segment([a, b], Stroke::new(2.0, cols[i]));
                                }
                            }
                        }
                    }
                    3 => {
                        if ax3[i].len() == 2 {
                            let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]);
                            if d.length() > 0.5 {
                                let e = o + d.normalized() * 60.0;
                                painter.line_segment([o, e], Stroke::new(2.5, cols[i]));
                                painter.rect_filled(Rect::from_center_size(e, vec2(10.0, 10.0)), 1.0, cols[i]);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if self.xf.tool == 1 {
                for (normal, handle) in Engine::plane_handles(o, &ax3, &o3, 1.0).iter().enumerate() {
                    if let Some(corners) = handle {
                        painter.add(egui::Shape::convex_polygon(
                            corners.to_vec(),
                            cols[normal].gamma_multiply(if self.view_drag == Some(Drag::Plane3d(normal)) { 0.85 } else { 0.4 }),
                            Stroke::new(1.0, cols[normal]),
                        ));
                    }
                }
            }
            painter.circle_filled(o, 4.0, theme::EMBER);
        }

        self.poly_draw(&painter, &to_screen);
        let hov = resp.hovered();
        let (alt, shift_k) = ctx.input(|i| (i.modifiers.alt, i.modifiers.shift));
        let scroll = if hov { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if scroll != 0.0 {
            if is3d {
                if self.view_drag == Some(Drag::Look) {
                    self.xf.nav.change_speed(scroll);
                } else {
                    nav::dolly(&mut self.cam3, scroll);
                }
            } else if let Some(p) = resp.hover_pos() {
                let (mx, my) = to_view(p);
                let z0 = self.cam2[0];
                let z1 = (z0 * (1.0 + scroll * 0.002)).clamp(0.02, 64.0);
                self.cam2[1] = mx - (mx - self.cam2[1]) * z1 / z0;
                self.cam2[2] = my - (my - self.cam2[2]) * z1 / z0;
                self.cam2[0] = z1;
            }
            self.send_cams();
        }
        let tool = self.xf.tool;
        let poly_on: bool = self.poly_active();
        if let (Some(a), Some(Drag::Box)) = (self.xf.box_a, self.view_drag) {
            let b = self.xf.box_b;
            let r = Rect::from_two_pos(to_screen(a.0, a.1), to_screen(b.0, b.1));
            painter.rect_filled(r, 0.0, theme::EMBER.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::EMBER), egui::StrokeKind::Inside);
        }
        if resp.drag_started() {
            let Some(p) = resp.interact_pointer_pos() else { return };
            let (vx, vy) = to_view(p);
            let (prim, sec, mid) = ctx.input(|i| {
                (
                    i.pointer.button_down(egui::PointerButton::Primary),
                    i.pointer.button_down(egui::PointerButton::Secondary),
                    i.pointer.button_down(egui::PointerButton::Middle),
                )
            });
            self.xf.acc = (0.0, 0.0);
            self.xf.ang_acc = 0.0;
            let guide_origin: Option<bool> = if !is3d && self.xf.nav.rulers {
                resp.interact_pointer_pos().and_then(|pt| grid2d::ruler_under(resp.rect, pt))
            } else {
                None
            };
            let poly_claim: bool = prim && !alt && self.poly_press(vx, vy, k);
            let painting = self.xf.paint && prim && !alt && !is3d && self.sel_class() == "TileMapLayer" && self.bottom == Bottom::Tiles;
            let gm_painting: bool = gm_paint::painting() && prim && !alt && is3d && self.sel_class() == "GridMap";
            let mut guide_origin: Option<bool> = guide_origin;
            if guide_origin.is_none() && !painting && !poly_claim && prim && !alt && !is3d && self.xf.nav.rulers {
                if let Some(i) = resp.interact_pointer_pos().and_then(|pt| grid2d::guide_hit(&mapper, &self.xf.nav.guides, pt, 5.0)) {
                    let grabbed = self.xf.nav.guides.remove(i);
                    self.xf.nav.drawing_guide = Some(grabbed);
                    guide_origin = Some(grabbed.vertical);
                }
            }
            let ruling: bool = self.xf.x.arrange.ruler_on && prim && !alt;
            if ruling {
                self.xf.x.arrange.ruler = Some(((vx, vy), (vx, vy)));
            }
            let grabbed_handle: Option<String> = if is3d && prim && !alt && !ruling { self.handle_under(vx, vy, 9.0 / k) } else { None };
            let boxing: bool = gm_painting && gm_paint::get().boxed;
            if boxing {
                self.xf.x.tiles.from = Some((vx, vy));
                self.xf.x.tiles.to = (vx, vy);
            }
            self.view_drag = if ruling {
                Some(Drag::Ruler)
            } else if let Some(handle) = grabbed_handle {
                let s = self.sel.clone();
                self.call("handle_begin", json!([s, handle]), Rk::Quiet);
                self.xf.x.handles.active = Some(handle);
                Some(Drag::Handle)
            } else if boxing {
                Some(Drag::GmBox)
            } else if gm_painting {
                let s = self.sel.clone();
                let g = gm_paint::get();
                let sh = ctx.input(|i| i.modifiers.shift);
                self.call("gm_paint", json!([s, vx, vy, g.item, sh, g.floor, g.turns]), Rk::Quiet);
                Some(Drag::Paint)
            } else if painting {
                let sh = ctx.input(|i| i.modifiers.shift);
                self.tile_press((vx, vy), sh);
                Some(Drag::Paint)
            } else if poly_claim {
                Some(Drag::Poly)
            } else if let Some(vertical) = guide_origin {
                Some(Drag::Guide(vertical))
            } else if self.xf.x.arrange.pan_mode && prim && !alt {
                Some(if is3d { Drag::PanScene } else { Drag::Pan })
            } else if let Some(nav_drag) = nav::drag_for(
                self.xf.x.settings.style,
                prim,
                sec,
                mid,
                alt,
                ctx.input(|i| i.modifiers.shift),
                ctx.input(|i| i.modifiers.command),
                is3d,
            ) {
                Some(nav_drag)
            } else if prim {
                if k_info == "2d" && gt.len() == 6 && rr.len() == 4 {
                    let (det, ox, oy) = (gt[0] * gt[3] - gt[1] * gt[2], vx - gt[4], vy - gt[5]);
                    let dist = (ox * ox + oy * oy).sqrt();
                    let inside = if det.abs() > 1e-6 {
                        let lx = (gt[3] * ox - gt[2] * oy) / det;
                        let ly = (-gt[1] * ox + gt[0] * oy) / det;
                        Rect::from_min_size(pos2(rr[0], rr[1]), vec2(rr[2], rr[3])).contains(pos2(lx, ly))
                    } else {
                        false
                    };
                    match tool {
                        2 => {
                            if (dist - 46.0 / k).abs() < 9.0 / k {
                                self.xf.ang_last = oy.atan2(ox);
                                Some(Drag::Rotate2d)
                            } else {
                                None
                            }
                        }
                        3 => {
                            let (px, py) = (pos2(vx, vy), pos2(gt[4], gt[5]));
                            if (px - (py + vec2(46.0 / k, 0.0))).length() < 9.0 / k {
                                Some(Drag::Scale2d(0))
                            } else if (px - (py + vec2(0.0, 46.0 / k))).length() < 9.0 / k {
                                Some(Drag::Scale2d(1))
                            } else if (px - (py + vec2(14.0 / k, 14.0 / k))).length() < 8.0 / k {
                                Some(Drag::Scale2d(2))
                            } else {
                                None
                            }
                        }
                        4 => {
                            let local = Rect::from_min_size(pos2(rr[0], rr[1]), vec2(rr[2], rr[3]));
                            let mut hit: Option<Drag> = None;
                            for (i, p) in [
                                local.left_top(),
                                local.center_top(),
                                local.right_top(),
                                local.right_center(),
                                local.right_bottom(),
                                local.center_bottom(),
                                local.left_bottom(),
                                local.left_center(),
                            ]
                            .iter()
                            .enumerate()
                            {
                                let sx = gt[0] * p.x + gt[2] * p.y + gt[4];
                                let sy = gt[1] * p.x + gt[3] * p.y + gt[5];
                                if (pos2(vx, vy) - pos2(sx, sy)).length() < 9.0 / k {
                                    hit = Some(Drag::Rect2d(i as u8));
                                    break;
                                }
                            }
                            if hit.is_some() {
                                hit
                            } else if inside {
                                Some(Drag::Move2d)
                            } else {
                                None
                            }
                        }
                        _ => {
                            if inside || dist < 14.0 / k.max(0.01) * 0.5 {
                                Some(Drag::Move2d)
                            } else if tool == 0 {
                                self.xf.box_a = Some((vx, vy));
                                self.xf.box_b = (vx, vy);
                                Some(Drag::Box)
                            } else {
                                None
                            }
                        }
                    }
                } else if k_info == "3d" && o3.len() == 2 && ax3.len() == 3 && tool > 0 {
                    let o = pos2(o3[0], o3[1]);
                    let mut hit = None;
                    let pv = pos2(vx, vy);
                    if tool == 2 {
                        for (i, r) in info["rg"].as_array().into_iter().flatten().enumerate() {
                            let pts: Vec<Pos2> = r
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|q| {
                                    q.as_array()
                                        .filter(|v| v.len() == 2)
                                        .map(|v| pos2(v[0].as_f64().unwrap_or(0.0) as f32, v[1].as_f64().unwrap_or(0.0) as f32))
                                })
                                .collect();
                            let near = pts.windows(2).any(|w| seg_dist(pv, w[0], w[1]) < 7.0 / k);
                            if near {
                                let area: f32 =
                                    pts.windows(2).map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y)).sum();
                                self.xf.ang_last = (vy - o.y).atan2(vx - o.x);
                                hit = Some(Drag::Rotate3d(i, if area >= 0.0 { 1.0 } else { -1.0 }));
                                break;
                            }
                        }
                    } else {
                        if tool == 1 {
                            let here: Pos2 = pos2(0.0, 0.0) + vec2(o3[0], o3[1]);
                            let local: Vec<Vec<f32>> = ax3.clone();
                            for (normal, handle) in Engine::plane_handles(here, &local, &o3, 1.0 / k).iter().enumerate() {
                                if handle.as_ref().is_some_and(|corners| Engine::inside_handle(corners, pv)) {
                                    hit = Some(Drag::Plane3d(normal));
                                }
                            }
                        }
                        if hit.is_none() {
                            for i in 0..3 {
                                if ax3[i].len() == 2 {
                                    let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]);
                                    if d.length() > 0.5 {
                                        let e = o + d.normalized() * (60.0 / k);
                                        if tool == 1 && seg_dist(pv, o, e) < 9.0 / k {
                                            hit = Some(Drag::Move3d(i));
                                        }
                                        if tool == 3 && (pv - e).length() < 10.0 / k {
                                            hit = Some(Drag::Scale3d(i));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    hit
                } else if tool == 0 {
                    self.xf.box_a = Some((vx, vy));
                    self.xf.box_b = (vx, vy);
                    Some(Drag::Box)
                } else {
                    None
                }
            } else {
                None
            };
            if matches!(
                self.view_drag,
                Some(
                    Drag::Move2d
                        | Drag::Rotate2d
                        | Drag::Scale2d(_)
                        | Drag::Move3d(_)
                        | Drag::Plane3d(_)
                        | Drag::Rotate3d(..)
                        | Drag::Scale3d(_)
                        | Drag::Rect2d(_)
                )
            ) {
                let s = if self.xf.multi.is_empty() { json!([self.sel.clone()]) } else { json!(self.xf.multi.clone()) };
                self.call("xbegin", json!([s]), Rk::Quiet);
            }
        }
        if resp.dragged() {
            if let Some(d) = self.view_drag {
                let dp = resp.drag_delta();
                let (dx, dy) = (dp.x / k, dp.y / k);
                self.xf.acc.0 += dx;
                self.xf.acc.1 += dy;
                let (ax, ay) = self.xf.acc;
                let cur = resp.interact_pointer_pos().map(to_view).unwrap_or((0.0, 0.0));
                match d {
                    Drag::Ruler => {
                        if let Some(line) = self.xf.x.arrange.ruler.as_mut() {
                            line.1 = cur;
                        }
                    }
                    Drag::Box => {
                        self.xf.box_b = cur;
                    }
                    Drag::Paint if self.sel_class() == "GridMap" => {
                        let s = self.sel.clone();
                        let g = gm_paint::get();
                        let sh = ctx.input(|i| i.modifiers.shift);
                        self.call("gm_paint", json!([s, cur.0, cur.1, g.item, sh, g.floor, g.turns]), Rk::Quiet);
                    }
                    Drag::Paint => {
                        let sh = ctx.input(|i| i.modifiers.shift);
                        self.tile_move(cur, sh);
                    }
                    Drag::GmBox => {
                        self.xf.x.tiles.to = cur;
                    }
                    Drag::Handle => {
                        if let Some(handle) = self.xf.x.handles.active.clone() {
                            let s = self.sel.clone();
                            self.call("handle_drag", json!([s, handle, cur.0, cur.1]), Rk::Quiet);
                        }
                    }
                    Drag::Pan => {
                        self.cam2[1] += dx;
                        self.cam2[2] += dy;
                        self.send_cams();
                    }
                    Drag::Orbit => {
                        let (gx, gy) = self.xf.x.ep.prefs.look_gain();
                        nav::orbit(&mut self.cam3, dp.x * gx, dp.y * gy);
                        self.send_cams();
                    }
                    Drag::Look => {
                        let (gx, gy) = self.xf.x.ep.prefs.look_gain();
                        nav::look(&mut self.cam3, dp.x * gx, dp.y * gy);
                        self.send_cams();
                    }
                    Drag::Poly => {
                        if let Some(pt) = resp.interact_pointer_pos() {
                            let (px, py) = to_view(pt);
                            self.poly_drag(px, py);
                        }
                    }
                    Drag::ZoomDrag => {
                        nav::zoom_drag(&mut self.cam3, dp.y);
                        self.send_cams();
                    }
                    Drag::Guide(vertical) => {
                        if let Some(pt) = resp.interact_pointer_pos() {
                            self.xf.nav.drawing_guide = Some(grid2d::guide_at(&mapper, vertical, pt));
                        }
                    }
                    Drag::PanScene => {
                        nav::pan(&mut self.cam3, dx, dy);
                        self.send_cams();
                    }
                    Drag::Move2d => {
                        self.call("xdrag", json!(["move", ax, ay]), Rk::Quiet);
                    }
                    Drag::Rect2d(handle) => {
                        self.call("xdrag", json!(["rect", handle, ax, ay]), Rk::Quiet);
                    }
                    Drag::Rotate2d => {
                        if gt.len() == 6 {
                            let a = (cur.1 - gt[5]).atan2(cur.0 - gt[4]);
                            let mut dd = a - self.xf.ang_last;
                            while dd > std::f32::consts::PI {
                                dd -= std::f32::consts::TAU;
                            }
                            while dd < -std::f32::consts::PI {
                                dd += std::f32::consts::TAU;
                            }
                            self.xf.ang_last = a;
                            self.xf.ang_acc += dd;
                            let t = self.xf.ang_acc;
                            self.call("xdrag", json!(["rotate", t]), Rk::Quiet);
                        }
                    }
                    Drag::Scale2d(m) => {
                        let (fx, fy) = match m {
                            0 => (1.0 + ax * k / 80.0, 1.0),
                            1 => (1.0, 1.0 + ay * k / 80.0),
                            _ => {
                                let f = 1.0 + (ax - ay) * k / 120.0;
                                (f, f)
                            }
                        };
                        self.call("xdrag", json!(["scale", fx.max(0.01), fy.max(0.01)]), Rk::Quiet);
                    }
                    Drag::Move3d(_) | Drag::Plane3d(_) if self.xf.x.arrange.surface => {
                        self.call("xdrag", json!(["surface", cur.0, cur.1]), Rk::Quiet);
                    }
                    Drag::Plane3d(normal) => {
                        if units.len() == 3 && ax3.len() == 3 && o3.len() == 2 {
                            let (j, l) = ((normal + 1) % 3, (normal + 2) % 3);
                            if ax3[j].len() == 2 && ax3[l].len() == 2 {
                                let first = vec2(ax3[j][0] - o3[0], ax3[j][1] - o3[1]);
                                let second = vec2(ax3[l][0] - o3[0], ax3[l][1] - o3[1]);
                                let det = first.x * second.y - first.y * second.x;
                                if det.abs() > 1e-3 {
                                    let along = (ax * second.y - ay * second.x) / det;
                                    let across = (first.x * ay - first.y * ax) / det;
                                    self.call("xdrag", json!(["plane", normal, along, across]), Rk::Quiet);
                                }
                            }
                        }
                    }
                    Drag::Move3d(i) => {
                        if units.len() == 3 && ax3.len() == 3 && ax3[i].len() == 2 {
                            let dir = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]);
                            if dir.length() > 0.5 {
                                let u = units[i].max(0.001);
                                let amount = vec2(ax, ay).dot(dir.normalized()) / u;
                                self.call("xdrag", json!(["move", i, amount]), Rk::Quiet);
                            }
                        }
                    }
                    Drag::Rotate3d(i, sign) => {
                        if o3.len() == 2 {
                            let a = (cur.1 - o3[1]).atan2(cur.0 - o3[0]);
                            let mut dd = a - self.xf.ang_last;
                            while dd > std::f32::consts::PI {
                                dd -= std::f32::consts::TAU;
                            }
                            while dd < -std::f32::consts::PI {
                                dd += std::f32::consts::TAU;
                            }
                            self.xf.ang_last = a;
                            self.xf.ang_acc += dd * sign;
                            let t = self.xf.ang_acc;
                            self.call("xdrag", json!(["rotate", i, t]), Rk::Quiet);
                        }
                    }
                    Drag::Scale3d(i) => {
                        if ax3.len() == 3 && ax3[i].len() == 2 {
                            let dir = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]);
                            if dir.length() > 0.5 {
                                let amount = vec2(ax, ay).dot(dir.normalized()) * k;
                                self.call("xdrag", json!(["scale", i, (1.0 + amount / 60.0).max(0.01)]), Rk::Quiet);
                            }
                        }
                    }
                }
            }
        }
        if resp.drag_stopped() {
            if self.view_drag == Some(Drag::Poly) {
                self.poly_release();
            }
            if let Some(Drag::Guide(_)) = self.view_drag {
                let released = resp.interact_pointer_pos().or(ctx.input(|i| i.pointer.latest_pos()));
                if let (Some(g), Some(pt)) = (self.xf.nav.drawing_guide.take(), released) {
                    if grid2d::ruler_under(resp.rect, pt).is_none() && resp.rect.contains(pt) {
                        self.xf.nav.guides.push(g);
                    }
                }
            }
            if self.view_drag == Some(Drag::Paint) {
                if self.sel_class() == "GridMap" {
                    self.need_refresh = true;
                } else {
                    let sh = ctx.input(|i| i.modifiers.shift);
                    self.tile_release(sh);
                }
            }
            if self.view_drag == Some(Drag::Handle) {
                if let Some(handle) = self.xf.x.handles.active.take() {
                    let s = self.sel.clone();
                    self.call("handle_end", json!([s, handle]), Rk::Quiet);
                    self.need_refresh = true;
                }
            }
            if self.view_drag == Some(Drag::GmBox) {
                if let Some(from) = self.xf.x.tiles.from.take() {
                    let to = self.xf.x.tiles.to;
                    let s = self.sel.clone();
                    let g = gm_paint::get();
                    let sh = ctx.input(|i| i.modifiers.shift);
                    self.call("gm_box", json!([s, from.0, from.1, to.0, to.1, sh, g.floor, g.item, g.turns]), Rk::Mut);
                    self.need_refresh = true;
                }
            }
            if self.view_drag == Some(Drag::Box) {
                if let Some(a) = self.xf.box_a.take() {
                    let b = self.xf.box_b;
                    if (a.0 - b.0).abs() + (a.1 - b.1).abs() > 4.0 {
                        self.call("pick_rect", json!([a.0, a.1, b.0, b.1]), Rk::Boxed);
                    }
                }
            }
            if matches!(
                self.view_drag,
                Some(
                    Drag::Move2d
                        | Drag::Rotate2d
                        | Drag::Scale2d(_)
                        | Drag::Move3d(_)
                        | Drag::Plane3d(_)
                        | Drag::Rotate3d(..)
                        | Drag::Scale3d(_)
                        | Drag::Rect2d(_)
                )
            ) {
                self.call("xend", Value::Null, Rk::Quiet);
                let into =
                    ctx.input(|i| i.modifiers.alt) && matches!(self.view_drag, Some(Drag::Move2d | Drag::Move3d(_) | Drag::Plane3d(_)));
                if let (true, Some(at)) = (into, resp.interact_pointer_pos().or(ctx.input(|i| i.pointer.latest_pos()))) {
                    let (vx, vy) = to_view(at);
                    let s = self.sel.clone();
                    self.call("drop_into", json!([s, vx, vy]), Rk::Dropped);
                }
                self.need_refresh = true;
                self.record_keys();
            }
            self.view_drag = None;
        }
        self.view_keys(&ctx, &resp, is3d);
        self.draw_ruler(&painter, &to_screen, is3d);
        self.poll_handles(is3d);
        self.draw_handles(&painter, &to_screen);
        if !is3d {
            self.draw_tile_drag(&painter, &to_screen);
        }
        if self.view_drag == Some(Drag::GmBox) {
            if let Some(from) = self.xf.x.tiles.from {
                let to = self.xf.x.tiles.to;
                painter.rect_stroke(
                    Rect::from_two_pos(to_screen(from.0, from.1), to_screen(to.0, to.1)),
                    0.0,
                    Stroke::new(1.5, theme::EMBER_HI),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if is3d && self.sel_class() == "Path3D" && resp.clicked_by(egui::PointerButton::Primary) {
            if let Some(p) = resp.interact_pointer_pos() {
                let (vx, vy) = to_view(p);
                let alt_now = ctx.input(|i| i.modifiers.alt);
                let under = self.handle_under(vx, vy, 9.0 / k);
                let s = self.sel.clone();
                if alt_now {
                    if let Some(index) = under.as_deref().and_then(|id| id.strip_prefix("point:")).and_then(|n| n.parse::<i64>().ok()) {
                        self.call("path_point", json!([s, "remove", index]), Rk::Mut);
                        self.need_refresh = true;
                        return;
                    }
                } else if self.xf.x.handles.adding && under.is_none() {
                    self.call("path_point", json!([s, "add", vx, vy]), Rk::Mut);
                    self.need_refresh = true;
                    return;
                }
            }
        }
        if self.xf.x.arrange.pivot_next && !is3d && resp.clicked_by(egui::PointerButton::Primary) {
            if let Some(p) = resp.interact_pointer_pos() {
                let (vx, vy) = to_view(p);
                self.xf.x.arrange.pivot_next = false;
                let s = self.sel.clone();
                self.call("set_pivot", json!([s, vx, vy]), Rk::Mut);
                self.need_refresh = true;
                return;
            }
        }
        if self.xf.x.arrange.pivot_next {
            painter.text(
                resp.rect.center_bottom() + vec2(0.0, -62.0),
                egui::Align2::CENTER_BOTTOM,
                "Click where the pivot should be",
                egui::FontId::proportional(13.0),
                theme::EMBER_HI,
            );
        }
        self.arrange_windows(&ctx, is3d);
        if resp.clicked_by(egui::PointerButton::Primary) && !self.xf.x.arrange.ruler_on {
            if let Some(p) = resp.interact_pointer_pos() {
                let (vx, vy) = to_view(p);
                if is3d && gm_paint::painting() && self.sel_class() == "GridMap" {
                    let s = self.sel.clone();
                    let g = gm_paint::get();
                    let sh = ctx.input(|i| i.modifiers.shift);
                    self.call("gm_paint", json!([s, vx, vy, g.item, sh, g.floor, g.turns]), Rk::Quiet);
                    self.call("gm_info", json!([self.sel.clone()]), Rk::GmInfo);
                } else if !is3d && self.xf.paint && self.sel_class() == "TileMapLayer" && self.bottom == Bottom::Tiles {
                    let sh = ctx.input(|i| i.modifiers.shift);
                    self.tile_press((vx, vy), sh);
                    self.tile_release(sh);
                } else if !(poly_on && self.poly_click(vx, vy, k, alt)) {
                    self.call("pick", json!([vx, vy]), Rk::Picked);
                }
            }
        }
        if (hov || self.xf.station == forge::Station::Stage)
            && !shift_k
            && !ctx.egui_wants_keyboard_input()
            && ctx.memory(|m| m.focused().is_none() || m.has_focus(resp.id))
            && ctx.input(|i| i.key_pressed(self.xf.x.settings.key("frame")))
            && !self.sel.is_empty()
        {
            let s = self.sel.clone();
            self.call("focus", json!([s]), Rk::Focus);
        }
        self.fly(&ctx, is3d);
        if self.xf.x.arrange.list_select && resp.clicked() {
            if let Some(pt) = resp.interact_pointer_pos() {
                let (vx, vy) = to_view(pt);
                self.xf.x.arrange.under_mouse.clear();
                self.xf.x.arrange.list_at = Some(pt);
                self.call("pick_all", json!([vx, vy]), Rk::PickList);
            }
        }
        self.view_overlay(ui, &ctx, &resp, scene3, is3d);
        let menu_at: Option<(f32, f32)> = resp.hover_pos().map(|pt| to_view(pt));
        if !poly_on {
            self.view_context(&resp, acts, is3d, menu_at);
        }
        if !self.playing {
            if let Some(payload) = resp.dnd_release_payload::<String>() {
                if let Some(pt) = resp.interact_pointer_pos().or(ctx.input(|i| i.pointer.latest_pos())) {
                    let (vx, vy) = to_view(pt);
                    self.drop_asset(payload.as_str(), vx, vy, is3d);
                }
            }
        }
        let _ = acts;
    }
}

const SIDE_NAMES: [&str; 4] = ["Perspective", "Top", "Front", "Right"];

struct SceneTab(usize);

fn play_chip(ui: &mut egui::Ui, glyph_id: &str, label: &str, tip: &str, fill: Color32, fg: Color32) -> egui::Response {
    let on: bool = ui.is_enabled();
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.0), fg);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, 26.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, label));
    let shade: Color32 = if !on { theme::INK2 } else if resp.hovered() { fill.gamma_multiply(1.25) } else { fill };
    ui.painter().rect_filled(rect, 6.0, shade);
    theme::glyph(ui.painter(), glyph_id, pos2(rect.left() + 15.0, rect.center().y), if on { fg } else { theme::BONE3 });
    ui.painter().galley(pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0), galley, if on { fg } else { theme::BONE3 });
    resp.on_hover_text(tip)
}

fn tab_chip(ui: &mut egui::Ui, selected: bool, text: &str, close_hint: &str) -> (bool, bool, egui::Response) {
    let font: egui::FontId = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), theme::BONE);
    let (pad, close_w): (f32, f32) = (10.0, 22.0);
    let clean: &str = text.trim_start_matches("✎ ").trim_end_matches(" •");
    let kind: Option<(&str, egui::Color32)> = if clean.ends_with(".tscn") || clean.ends_with(".scn") {
        Some(("play_scene", egui::Color32::from_rgb(236, 122, 62)))
    } else if clean.ends_with(".gd") || clean.ends_with(".kn") || clean.ends_with(".cs") || clean.ends_with(".gdshader") {
        Some(("text", egui::Color32::from_rgb(72, 170, 180)))
    } else {
        None
    };
    let icon_w: f32 = if kind.is_some() { 20.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + pad * 2.0 + close_w + icon_w, 26.0), egui::Sense::click());
    let close_rect: Rect = Rect::from_center_size(pos2(rect.right() - pad - 4.0, rect.center().y), vec2(20.0, 20.0));
    let close_response = ui.interact(close_rect, response.id.with("close"), egui::Sense::click()).on_hover_text(close_hint);
    if selected {
        ui.painter().rect_filled(rect, 2.0, theme::INK3);
        ui.painter().line_segment(
            [rect.left_bottom() - vec2(0.0, 1.0), rect.right_bottom() - vec2(0.0, 1.0)],
            egui::Stroke::new(2.0, theme::EMBER_HI),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 2.0, theme::INK2);
    }
    if let Some((glyph_id, tint)) = kind {
        theme::glyph(ui.painter(), glyph_id, pos2(rect.left() + pad + 7.0, rect.center().y), if selected { tint } else { tint.gamma_multiply(0.8) });
    }
    ui.painter().text(
        pos2(rect.left() + pad + icon_w, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        if text.ends_with('•') {
            theme::WARN
        } else if selected {
            theme::BONE
        } else {
            theme::BONE2
        },
    );
    if close_response.hovered() {
        ui.painter().rect_filled(close_rect, 2.0, theme::INK0);
    }
    ui.painter().text(
        close_rect.center(),
        egui::Align2::CENTER_CENTER,
        "×",
        egui::FontId::proportional(13.0),
        if close_response.hovered() { theme::EMBER_HI } else { theme::BONE3 },
    );
    let closed: bool = close_response.clicked() || response.middle_clicked();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    close_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Close {text}")));
    (response.clicked() && !closed, closed, response)
}

impl Engine {
    fn reveal_in_library(&mut self, res: &str) {
        let relative: &str = res.trim_start_matches("res://");
        self.xf.x.lib_dir = relative.rsplit_once('/').map(|parts| parts.0.to_string()).unwrap_or_default();
        self.file_sel = self.project().map(|project| project.join(relative));
        self.xf.lib_q.clear();
        self.xf.lib_tab = 0;
        self.bottom = Bottom::Library;
        self.show_bottom = true;
    }

    fn side_menu(&mut self, ui: &mut egui::Ui, view_id: u8, choose: bool) {
        if choose {
            for (index, name) in SIDE_NAMES.iter().enumerate() {
                if index as u8 != self.xf.nav.quad_view && ui.radio(index as u8 == view_id, *name).clicked() {
                    self.xf.nav.two_view = index as u8;
                    ui.close();
                }
            }
            ui.separator();
        }
        let slot: usize = view_id.min(3) as usize;
        for (index, name) in nav::SHADING_NAMES.iter().enumerate().take(nav::BASIC_SHADING) {
            if ui.radio(self.xf.nav.side_shade[slot] == index as u8, *name).clicked() {
                self.xf.nav.side_shade[slot] = index as u8;
            }
        }
        ui.separator();
        ui.checkbox(&mut self.xf.nav.side_helpers[slot], "Grid and gizmos");
    }

    pub(super) fn pick_quad_view(&mut self, target: u8) {
        let previous: u8 = self.xf.nav.quad_view;
        if target == previous {
            return;
        }
        if self.xf.nav.two {
            self.xf.nav.two_view = previous;
        }
        if previous == 0 {
            self.xf.nav.persp_saved = self.cam3;
            self.xf.nav.persp_ortho = self.xf.nav.ortho;
        }
        let (distance, at): (f32, [f32; 3]) = (self.cam3[2], [self.cam3[3], self.cam3[4], self.cam3[5]]);
        match target {
            0 => {
                self.cam3 = self.xf.nav.persp_saved;
                self.xf.nav.ortho = self.xf.nav.persp_ortho;
            }
            1 => {
                self.cam3 = [0.0, 1.5533, distance, at[0], at[1], at[2]];
                self.xf.nav.ortho = true;
            }
            2 => {
                self.cam3 = [0.0, 0.0, distance, at[0], at[1], at[2]];
                self.xf.nav.ortho = true;
            }
            _ => {
                self.cam3 = [std::f32::consts::FRAC_PI_2, 0.0, distance, at[0], at[1], at[2]];
                self.xf.nav.ortho = true;
            }
        }
        self.xf.nav.quad_view = target;
        self.send_cams();
    }
}
