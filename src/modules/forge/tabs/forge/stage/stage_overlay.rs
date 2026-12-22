use super::grid2d;
use super::viewcube;
use super::*;
use eframe::egui::{Color32, Pos2, Rect, RichText, Stroke, pos2, vec2};

fn tool_glyph(p: &egui::Painter, c: Pos2, i: usize, col: Color32) {
    let st = Stroke::new(1.7, col);
    match i {
        0 => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(-5.0, -8.0),
                    c + vec2(-5.0, 6.0),
                    c + vec2(-1.5, 2.5),
                    c + vec2(1.5, 8.0),
                    c + vec2(3.5, 7.0),
                    c + vec2(0.5, 1.5),
                    c + vec2(5.5, 1.0),
                ],
                col.gamma_multiply(0.3),
                st,
            ));
        }
        1 => {
            for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                let tip = c + d * 9.0;
                p.line_segment([c, tip], st);
                let n = vec2(-d.y, d.x);
                p.add(egui::Shape::line(vec![tip - d * 3.5 + n * 3.0, tip, tip - d * 3.5 - n * 3.0], st));
            }
        }
        2 => {
            let r = 7.0;
            let pts: Vec<Pos2> = (0..=18)
                .map(|k| {
                    let a = -2.4 + k as f32 * 4.6 / 18.0;
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect();
            let end = *pts.last().unwrap();
            p.add(egui::Shape::line(pts, st));
            p.add(egui::Shape::line(vec![end + vec2(-4.0, -1.0), end, end + vec2(0.5, 4.5)], st));
        }
        4 => {
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 10.0)), 1.0, st, egui::StrokeKind::Middle);
            for d in [vec2(-7.0, -5.0), vec2(7.0, -5.0), vec2(-7.0, 5.0), vec2(7.0, 5.0)] {
                p.rect_filled(Rect::from_center_size(c + d, vec2(3.5, 3.5)), 0.5, col);
            }
        }
        _ => {
            p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(9.0, 9.0)), 1.0, st, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(2.0, -2.0), c + vec2(8.0, -8.0)], st);
            p.add(egui::Shape::line(vec![c + vec2(3.0, -8.0), c + vec2(8.0, -8.0), c + vec2(8.0, -3.0)], st));
        }
    }
}

const TOOL_NAMES: [&str; 5] = ["Select  Q", "Move  W", "Rotate  E", "Scale  R", "Rect  T"];

impl Engine {
    pub(super) fn fly(&mut self, ctx: &egui::Context, is3d: bool) {
        if self.playing || !is3d || self.view_drag != Some(view::Drag::Look) {
            self.xf.nav.velocity = [0.0, 0.0, 0.0];
            return;
        }
        let (dt, fast): (f32, bool) = ctx.input(|input| (input.stable_dt.min(0.05), input.modifiers.shift));
        let held = |key: egui::Key| -> f32 { ctx.input(|input| input.key_down(key)) as i32 as f32 };
        let forward_axis: f32 = held(egui::Key::W) - held(egui::Key::S);
        let right_axis: f32 = held(egui::Key::D) - held(egui::Key::A);
        let up_axis: f32 = held(egui::Key::E) - held(egui::Key::Q);
        let wanted: [f32; 3] = [forward_axis, right_axis, up_axis];
        let mut velocity: [f32; 3] = self.xf.nav.velocity;
        if self.xf.nav.inertia {
            let blend: f32 = (dt * 9.0).min(1.0);
            for index in 0..3 {
                velocity[index] += (wanted[index] - velocity[index]) * blend;
            }
        } else {
            velocity = wanted;
        }
        self.xf.nav.velocity = velocity;
        if velocity.iter().all(|part| part.abs() < 0.01) {
            return;
        }
        let speed: f32 = self.xf.nav.fly_speed * if fast { 3.5 } else { 1.0 };
        nav::fly(&mut self.cam3, dt, velocity[0], velocity[1], velocity[2], speed);
        self.send_cams();
        ctx.request_repaint();
    }

    fn mode_pill(&mut self, ui: &mut egui::Ui, area: Rect) {
        let painter: egui::Painter = ui.painter().clone();
        let background: Color32 = theme::BACKGROUND.gamma_multiply(0.86);
        let pill: Rect = Rect::from_center_size(pos2(area.center().x - 40.0, area.top() + 24.0), vec2(120.0, 30.0));
        painter.rect_filled(pill, 15.0, background);
        painter.rect_stroke(pill, 15.0, Stroke::new(1.0, theme::CONTROL), egui::StrokeKind::Inside);
        for (index, (name, want_flat)) in [("3D", false), ("2D", true)].iter().enumerate() {
            let button: Rect = Rect::from_min_size(pill.min + vec2(4.0 + index as f32 * 56.0, 3.0), vec2(54.0, 24.0));
            let response: egui::Response =
                crate::theme::kit::name(ui, ui.interact(button, egui::Id::unique(("viewmode", index)), egui::Sense::click()), "View mode");
            let active: bool = self.xf.mode2d == *want_flat;
            if active {
                painter.rect_filled(button, 12.0, theme::ACCENT_FILL);
            }
            painter.text(
                button.center(),
                egui::Align2::CENTER_CENTER,
                *name,
                egui::FontId::proportional(crate::theme::text::BODY),
                if active { theme::TEXT } else { theme::TEXT_SECONDARY },
            );
            let tip: &str = if *want_flat { "The flat layer: UI and 2D nodes of this scene" } else { "The 3D world" };
            if response.on_hover_text(tip).clicked() && !active {
                self.xf.mode2d = *want_flat;
                self.call("view_mode", json!([if *want_flat { "2d" } else { "3d" }]), Rk::Quiet);
                self.send_cams();
            }
        }
    }

    /// The buttons at the Stage's top right, Unity-like (user, 2026-12-21): how 3D objects are drawn, which gizmos show,
    /// the statistics, the play heat and the preview language. They replace the old eye "View" drop-down. Returns
    /// where the row starts, so the selection's buttons stop before it.
    fn view_buttons(&mut self, ui: &mut egui::Ui, area: Rect, top: f32, is3d: bool) -> f32 {
        let row: Rect = Rect::from_min_max(pos2(area.left(), top + 9.0), pos2(area.right() - 8.0, top + 39.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = 4.0;
        self.language_menu(&mut child);
        self.heat_menu(&mut child);
        if child
            .add(crate::theme::kit::Button::new("Stats").selected(self.xf.stats))
            .on_hover_text("Frames per second, draw calls, objects, memory and nodes")
            .clicked()
        {
            self.xf.stats = !self.xf.stats;
        }
        self.gizmos_menu(&mut child, is3d);
        if is3d {
            self.shading_menu(&mut child);
        }
        child.min_rect().left()
    }

    /// How 3D objects are drawn: the common modes, and Godot's debug views in a submenu.
    fn shading_menu(&mut self, ui: &mut egui::Ui) {
        let now: &str = nav::SHADING_NAMES.get(self.xf.nav.shade as usize).copied().unwrap_or("Shaded");
        let resp = crate::theme::kit::MenuButton::new(format!("{now}  ▾")).config(crate::theme::kit::settings_menu_config()).ui(ui, |ui| {
            for (index, name) in nav::SHADING_NAMES.iter().enumerate().take(nav::BASIC_SHADING) {
                if crate::theme::kit::radio(ui, self.xf.nav.shade == index as u8, *name).clicked() {
                    self.xf.nav.shade = index as u8;
                }
            }
            crate::theme::kit::menu_button(ui, "Debug views", |ui| {
                for (index, name) in nav::SHADING_NAMES.iter().enumerate().skip(nav::BASIC_SHADING) {
                    if crate::theme::kit::radio(ui, self.xf.nav.shade == index as u8, *name).clicked() {
                        self.xf.nav.shade = index as u8;
                    }
                }
            });
        });
        crate::theme::close_menu_on_background_press(ui.ctx(), &resp.0);
        resp.0.on_hover_text("How 3D objects are drawn");
    }

    /// Which editor drawings show in the view, and the running game's debug drawing.
    fn gizmos_menu(&mut self, ui: &mut egui::Ui, is3d: bool) {
        let resp = crate::theme::kit::MenuButton::new("Gizmos  ▾").config(crate::theme::kit::settings_menu_config()).ui(ui, |ui| {
            crate::theme::section(ui, "In the view");
            // One switch for every kind for now: the host draws lights, cameras, shapes and bones together (nav.gizmos).
            crate::forge_ui::toggle(ui, &mut self.xf.nav.gizmos, "Lights, cameras, shapes and bones", "");
            if !is3d {
                crate::forge_ui::toggle(ui, &mut self.xf.nav.show_frame, "Screen edge", "The area the game window shows at the start");
            }
            crate::theme::section(ui, "In the running game");
            self.running_game_toggles(ui);
        });
        crate::theme::close_menu_on_background_press(ui.ctx(), &resp.0);
        resp.0.on_hover_text("Choose which helpers are drawn");
    }

    /// Play heat: where the followed node went, stopped and died while you played. Drop a node from the scene tree on
    /// the button to choose what it follows (user, 2026-12-21).
    fn heat_menu(&mut self, ui: &mut egui::Ui) {
        // Recorded heat and the running game name scenes by their res:// path.
        let scene: String = match self.scene.as_ref().map(|s| s.path.clone()) {
            Some(path) if path.starts_with("res://") => path,
            Some(path) => format!("res://{path}"),
            None => String::new(),
        };
        let following: Option<String> = self.xf.x.play_heat.follow.get(&scene).cloned();
        let button = crate::theme::kit::Button::new("Heat  ▾").selected(self.xf.x.play_heat.show);
        let resp = crate::theme::kit::MenuButton::from_button(button).config(crate::theme::kit::settings_menu_config()).ui(ui, |ui| {
            crate::forge_ui::toggle(ui, &mut self.xf.x.play_heat.show, "Show the play heat", "");
            let followed: String = match following.as_deref() {
                Some(".") => "Following the scene root".to_string(),
                Some(path) => format!("Following {}", path.rsplit('/').next().unwrap_or(path)),
                None => "Following the player group".to_string(),
            };
            ui.label(RichText::new(followed).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            if crate::theme::btn_if(ui, !scene.is_empty(), "Clear this scene's heat").clicked() {
                self.xf.x.play_heat.clear(&scene);
                ui.close();
            }
        });
        crate::theme::close_menu_on_background_press(ui.ctx(), &resp.0);
        if let Some(drop) = resp.0.dnd_release_payload::<super::types::NodeDrop>() {
            if !scene.is_empty() {
                let path: String = if drop.path.is_empty() { ".".to_string() } else { drop.path.clone() };
                self.xf.x.play_heat.set_follow(&scene, &path);
                self.xf.x.play_heat.show = true;
                notify(Level::Info, format!("Play heat now follows {}", drop.name));
            }
        }
        resp.0.on_hover_text("Where the player went, stopped and died while you played. Drop a node here to follow it");
    }

    /// The 3D camera menu: how the camera moves, the preview light and the saved views. Projection and facing are on
    /// the corner view cube (and 5); the game camera's view is the Game tab; a selected camera previews itself in a
    /// corner (user, 2026-12-21).
    /// Returns the right edge of the menu's button.
    fn camera_menu(&mut self, ui: &mut egui::Ui, at: Pos2) -> f32 {
        let current_cam: [f32; 6] = self.cam3;
        let mut recall: Option<[f32; 6]> = None;
        let mut remove: Option<usize> = None;
        let mut save_view: bool = false;
        let fly_before: (f32, bool) = (self.xf.x.settings.fly_speed, self.xf.x.settings.inertia);
        let rename_id = egui::Id::unique("forge_view_rename");
        let mut renaming: Option<usize> = ui.ctx().data(|d| d.get_temp(rename_id));
        let mut child: egui::Ui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(190.0, 28.0))));
        let (resp, _) =
            crate::theme::kit::MenuButton::new("Camera  ▾").config(crate::theme::kit::settings_menu_config()).ui(&mut child, |ui| {
                crate::theme::section(ui, "Moving");
                ui.add(crate::theme::kit::Slider::new(&mut self.xf.x.settings.fly_speed, 0.1..=10.0).text("Fly speed").suffix("×"))
                    .on_hover_text("How fast the camera moves while you hold the right mouse button");
                crate::forge_ui::toggle(
                    ui,
                    &mut self.xf.x.settings.inertia,
                    "Smooth fly",
                    "Flying (hold the right mouse button, WASD) eases in and out instead of starting and stopping at once",
                );
                crate::theme::section(ui, "Preview light");
                crate::forge_ui::toggle(
                    ui,
                    &mut self.xf.nav.scene_env,
                    "Use this scene's own sky and light",
                    "Off: a preview sun and sky light the scene while you look around",
                );
                if !self.xf.nav.scene_env {
                    let mut pitch: f32 = self.xf.nav.sun[0].to_degrees();
                    let mut yaw: f32 = self.xf.nav.sun[1].to_degrees();
                    ui.add(crate::theme::kit::Slider::new(&mut pitch, -90.0..=90.0).text("Sun up and down").suffix("°"));
                    ui.add(crate::theme::kit::Slider::new(&mut yaw, -180.0..=180.0).text("Sun around").suffix("°"));
                    ui.add(crate::theme::kit::Slider::new(&mut self.xf.nav.sun[2], 0.0..=4.0).text("Sun brightness"));
                    self.xf.nav.sun[0] = pitch.to_radians();
                    self.xf.nav.sun[1] = yaw.to_radians();
                }
                crate::theme::section(ui, "Saved views");
                if crate::theme::btn(ui, "Save this view").clicked() {
                    save_view = true;
                }
                for (index, (name, cam)) in self.xf.nav.bookmarks.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if renaming == Some(index) {
                            let edit = ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(130.0));
                            edit.request_focus();
                            if edit.lost_focus() {
                                renaming = None;
                            }
                        } else {
                            let pick = crate::theme::btn_any(ui, name.as_str()).on_hover_text("Go to this view; double-click to rename it");
                            if pick.double_clicked() {
                                renaming = Some(index);
                            } else if pick.clicked() {
                                recall = Some(*cam);
                                ui.close();
                            }
                        }
                        if crate::theme::small(ui, "x").on_hover_text("Forget this view").clicked() {
                            remove = Some(index);
                        }
                    });
                }
            });
        crate::theme::close_menu_on_background_press(ui.ctx(), &resp);
        let right: f32 = resp.rect.right();
        resp.on_hover_text("Camera: fly speed, preview light and saved views");
        ui.ctx().data_mut(|d| match renaming {
            Some(index) => {
                d.insert_temp(rename_id, index);
            }
            None => d.remove::<usize>(rename_id),
        });
        if fly_before != (self.xf.x.settings.fly_speed, self.xf.x.settings.inertia) {
            super::settings::save(&self.xf.x.settings);
            self.xf.nav.fly_speed = self.xf.x.settings.fly_speed;
            self.xf.nav.inertia = self.xf.x.settings.inertia;
        }
        if save_view {
            let name: String = format!("View {}", self.xf.nav.bookmarks.len() + 1);
            self.xf.nav.bookmarks.push((name, current_cam));
        }
        if let Some(index) = remove {
            self.xf.nav.bookmarks.remove(index);
        }
        if let Some(cam) = recall {
            self.cam3 = cam;
            self.send_cams();
        }
        right
    }

    fn selection_crumbs(&mut self, ui: &mut egui::Ui, area: Rect, clear_of: f32) {
        let steps = crumbs(self.scene.as_ref().map_or("", |s| s.path.as_str()), &self.sel);
        if steps.len() < 2 || area.width() < 360.0 {
            return;
        }
        let left: f32 = (area.left() + 100.0).max(clear_of + 8.0);
        let strip = Rect::from_min_size(pos2(left, area.bottom() - 74.0), vec2((area.right() - 140.0 - left).max(60.0), 24.0));
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(strip));
        row.set_clip_rect(strip.intersect(area));
        let mut go: Option<String> = None;
        row.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let skip = steps.len().saturating_sub(5);
            for (i, (name, path)) in steps.iter().enumerate().skip(skip) {
                if i > skip {
                    ui.label(RichText::new("›").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                }
                let last = i + 1 == steps.len();
                let text =
                    RichText::new(name).size(crate::theme::text::BODY).color(if last { theme::ACCENT } else { theme::TEXT_SECONDARY });
                if ui.add(crate::theme::kit::Button::new(text).fill(theme::FIELD.gamma_multiply(0.9))).on_hover_text("Select").clicked() {
                    go = Some(path.clone());
                }
            }
        });
        if let Some(path) = go {
            self.select(path);
        }
    }

    /// The preview language: off, pseudo-language (long accented text to find layout problems) or one of the game's
    /// languages, in one list (user, 2026-12-21).
    fn language_menu(&mut self, ui: &mut egui::Ui) {
        // Words, not a 文A picture: Kiln's fonts have no CJK glyphs.
        let shown: String = if self.xf.x.pseudoloc {
            "Language: pseudo".to_string()
        } else if self.xf.x.preview_locale.is_empty() {
            "Language".to_string()
        } else {
            format!("Language: {}", self.xf.x.preview_locale)
        };
        let locales: Vec<String> = self.xf.x.locales.clone();
        // (pseudo-language, locale)
        let mut chosen: Option<(bool, String)> = None;
        let opened =
            crate::theme::kit::MenuButton::new(format!("{shown}  ▾")).config(crate::theme::kit::settings_menu_config()).ui(ui, |ui| {
                let off: bool = !self.xf.x.pseudoloc && self.xf.x.preview_locale.is_empty();
                if crate::theme::kit::selectable_label(ui, off, "Off").clicked() {
                    chosen = Some((false, String::new()));
                    ui.close();
                }
                if crate::theme::kit::selectable_label(ui, self.xf.x.pseudoloc, "Pseudo-language")
                    .on_hover_text("Longer, accented text to find words that do not fit")
                    .clicked()
                {
                    chosen = Some((true, String::new()));
                    ui.close();
                }
                for locale in &locales {
                    if crate::theme::kit::selectable_label(ui, !self.xf.x.pseudoloc && self.xf.x.preview_locale == *locale, locale)
                        .clicked()
                    {
                        chosen = Some((false, locale.clone()));
                        ui.close();
                    }
                }
            });
        crate::theme::close_menu_on_background_press(ui.ctx(), &opened.0);
        if opened.0.clicked() {
            self.call("locales", Value::Null, Rk::Locales);
        }
        opened.0.on_hover_text("Preview the scene in another language");
        if let Some((pseudo, locale)) = chosen {
            self.xf.x.pseudoloc = pseudo;
            if locale != self.xf.x.preview_locale {
                self.call("preview_locale", json!([locale]), Rk::Quiet);
                self.xf.x.preview_locale = locale;
            }
        }
    }

    pub(super) fn view_overlay(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, resp: &egui::Response, scene3: bool, is3d: bool) {
        if self.xf.nav.cinematic {
            // The Game tab's camera view has no editor buttons.
            return;
        }
        let area: Rect = resp.rect;
        let painter: egui::Painter = ui.painter().clone();
        let flat_rulers: bool = !is3d && self.xf.nav.rulers;
        let bar_top: f32 = area.top() + if flat_rulers { grid2d::RULER_HEIGHT } else { 0.0 };
        let (_, rail_right): (f32, f32) = self.toolbar(ui, area, bar_top, is3d);
        let pill_id = egui::Id::unique("view_pill_width");
        let last_width: f32 = ctx.data(|d| d.get_temp::<f32>(pill_id)).unwrap_or(330.0);
        let buttons_left: f32 = self.view_buttons(ui, area, bar_top, is3d);
        // The pill stays clear of the top-right buttons.
        let start: f32 = (area.center().x - last_width / 2.0).min(buttons_left - last_width - 12.0).max(rail_right + 12.0);
        let pill_at = painter.add(egui::Shape::Noop);
        ui.interact(
            Rect::from_min_size(pos2(start, bar_top + 3.0), vec2(last_width, 40.0)),
            egui::Id::unique("view_pill_bg"),
            egui::Sense::click_and_drag(),
        );
        let mut x: f32 = start + 8.0;
        let at = |cx: f32| Rect::from_min_max(pos2(cx - 1.0, bar_top), pos2(cx + 1.0, bar_top + 10.0));
        if scene3 {
            self.mode_pill(ui, at(x + 100.0));
            x += 128.0;
        }
        if is3d {
            x = self.camera_menu(ui, pos2(x, bar_top + 7.0)) + 8.0;
        }
        let end: f32 = self.toolbar_context(ui, bar_top, x, buttons_left - 12.0, is3d);
        let pill: Rect = Rect::from_min_max(pos2(start, bar_top + 3.0), pos2(end.max(start + 120.0) + 4.0, bar_top + 43.0));
        painter.set(pill_at, egui::Shape::rect_filled(pill, 10.0, theme::BACKGROUND));
        painter.add(egui::Shape::rect_stroke(pill, 10.0, Stroke::new(1.0, theme::CONTROL), egui::StrokeKind::Inside));
        ctx.data_mut(|d| d.insert_temp(pill_id, pill.width()));
        if is3d {
            let cube_area: Rect = Rect::from_min_size(area.right_top() + vec2(-112.0, 52.0), vec2(104.0, 130.0));
            match viewcube::draw(ui, cube_area, &self.cam3, self.xf.nav.ortho) {
                Some(viewcube::Click::Axis(axis)) => {
                    nav::look_along(&mut self.cam3, axis);
                    self.send_cams();
                }
                Some(viewcube::Click::ToggleOrtho) => {
                    self.xf.nav.ortho = !self.xf.nav.ortho;
                }
                None => {}
            }
        }
        if let Some(at) = self.xf.x.arrange.list_at {
            let under: Vec<String> = self.xf.x.arrange.under_mouse.clone();
            if !under.is_empty() {
                let mut chosen: Option<String> = None;
                let shown = egui::Area::new(egui::Id::unique("list_select_popup"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(at + vec2(8.0, 8.0))
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(RichText::new("Nodes under the pointer").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                            for path in &under {
                                if crate::theme::btn_any(ui, if path == "." { "The scene root" } else { path.as_str() }).clicked() {
                                    chosen = Some(path.clone());
                                }
                            }
                        });
                    });
                let outside: bool = ctx.input(|i| i.pointer.primary_pressed()) && !shown.response.hovered() && !resp.hovered();
                if let Some(path) = chosen {
                    self.xf.x.arrange.list_at = None;
                    self.xf.x.arrange.under_mouse.clear();
                    self.run(Act::Select(path));
                } else if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.xf.x.arrange.list_at = None;
                }
            }
        }
        if !self.playing {
            self.selection_crumbs(ui, area, rail_right);
        }
        if self.xf.stats {
            let stats: &Value = &self.xf.stats_val;
            let text: String = format!(
                "{} fps   {} draws   {} objects   {:.0} MB   {} nodes   camera lag {:.0} ms",
                stats["fps"].as_i64().unwrap_or(0),
                stats["draw"].as_i64().unwrap_or(0),
                stats["objects"].as_i64().unwrap_or(0),
                stats["mem"].as_f64().unwrap_or(0.0) / 1048576.0,
                stats["nodes"].as_i64().unwrap_or(0),
                self.xf.x.latency_ms
            );
            painter.text(
                area.left_bottom() + vec2(14.0, -32.0),
                egui::Align2::LEFT_BOTTOM,
                text,
                egui::FontId::monospace(crate::theme::text::SMALL),
                theme::TEXT_SECONDARY,
            );
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if let Some(shown) = self.xf.nav.speed_toast {
            if shown.elapsed() < Duration::from_millis(1200) {
                let text: String = format!("Fly speed {:.2}x", self.xf.nav.fly_speed);
                painter.text(
                    area.center_bottom() + vec2(0.0, -44.0),
                    egui::Align2::CENTER_BOTTOM,
                    text,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::ACCENT,
                );
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if !self.xf.nav.look_through.is_empty() {
            painter.text(
                area.center_top() + vec2(0.0, 58.0),
                egui::Align2::CENTER_TOP,
                format!("Looking through {}", self.xf.nav.look_through),
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::ACCENT,
            );
        }
        if self.xf.snap {
            let mut step: f32 = self.xf.step;
            // Under the top-right buttons, and under the view cube in 3D.
            let below: f32 = if is3d { 190.0 } else { 48.0 };
            let box_rect: Rect = Rect::from_min_size(area.right_top() + vec2(-128.0, below), vec2(116.0, 26.0));
            let mut snap_ui: egui::Ui = ui.new_child(egui::UiBuilder::new().max_rect(box_rect));
            snap_ui.horizontal(|ui| {
                ui.label(RichText::new("grid").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                if ui.add(crate::theme::kit::DragValue::new(&mut step).range(0.01..=1000.0).speed(0.5)).changed() {
                    self.xf.step = step;
                }
            });
        }
    }
}

fn tint(name: &str) -> Color32 {
    match name {
        "select" | "local" | "global" | "pivot" | "center" => crate::theme::GROUP_6,
        "move" => crate::theme::DANGER,
        "rotate" | "grid" | "show_grid" | "smart" | "surface" => crate::theme::GROUP_4,
        "scale" | "lock" | "ruler" | "rulers" => crate::theme::WARNING,
        "rect" | "bones" => crate::theme::GROUP_7,
        "group" => crate::theme::INFO,
        _ => theme::TEXT_SECONDARY,
    }
}

fn small_glyph(p: &egui::Painter, c: Pos2, name: &str, col: Color32) {
    let st = Stroke::new(1.6, col);
    let sq = |d: Pos2, w: f32, h: f32| Rect::from_center_size(d, vec2(w, h));
    match name {
        "lock" => {
            p.rect_filled(sq(c + vec2(0.0, 3.0), 12.0, 9.0), 1.5, col);
            let top = c + vec2(0.0, -2.0);
            p.add(egui::Shape::line(
                vec![top + vec2(-4.0, 0.0), top + vec2(-4.0, -4.0), top + vec2(0.0, -7.0), top + vec2(4.0, -4.0), top + vec2(4.0, 0.0)],
                st,
            ));
        }
        "group" => {
            p.rect_stroke(sq(c + vec2(-3.0, -3.0), 9.0, 9.0), 1.0, st, egui::StrokeKind::Middle);
            p.rect_stroke(sq(c + vec2(3.0, 3.0), 9.0, 9.0), 1.0, st, egui::StrokeKind::Middle);
            p.rect_stroke(sq(c, 18.0, 18.0), 2.0, Stroke::new(1.0, col.gamma_multiply(0.6)), egui::StrokeKind::Middle);
        }
        "show_grid" => {
            for k in [-6.0, 0.0, 6.0] {
                for j in [-6.0, 0.0, 6.0] {
                    p.circle_filled(c + vec2(k, j), 1.3, col);
                }
            }
        }
        "surface" => {
            p.line_segment([c + vec2(-8.0, 7.0), c + vec2(8.0, 7.0)], st);
            p.rect_stroke(sq(c + vec2(0.0, 0.0), 9.0, 9.0), 1.0, st, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(0.0, 4.5), c + vec2(0.0, 7.0)], st);
        }
        "global" => {
            p.circle_stroke(c, 7.5, st);
            p.line_segment([c + vec2(-7.5, 0.0), c + vec2(7.5, 0.0)], Stroke::new(1.0, col));
            p.add(egui::Shape::ellipse_stroke(c, vec2(3.5, 7.5), Stroke::new(1.0, col)));
        }
        "pivot" => {
            p.rect_stroke(sq(c, 14.0, 14.0), 1.5, Stroke::new(1.0, col.gamma_multiply(0.6)), egui::StrokeKind::Middle);
            p.circle_filled(c + vec2(-4.0, 4.0), 2.5, col);
        }
        "center" => {
            p.rect_stroke(sq(c, 14.0, 14.0), 1.5, Stroke::new(1.0, col.gamma_multiply(0.6)), egui::StrokeKind::Middle);
            p.circle_filled(c, 2.5, col);
        }
        "rulers" => {
            p.add(egui::Shape::line(vec![c + vec2(8.0, -7.0), c + vec2(-7.0, -7.0), c + vec2(-7.0, 8.0)], st));
            for k in [-3.0, 1.0, 5.0] {
                p.line_segment([c + vec2(k, -7.0), c + vec2(k, -4.0)], Stroke::new(1.0, col));
                p.line_segment([c + vec2(-7.0, k), c + vec2(-4.0, k)], Stroke::new(1.0, col));
            }
        }
        "grid" => {
            for k in [-3.0, 3.0] {
                p.line_segment([c + vec2(k, -8.0), c + vec2(k, 8.0)], st);
                p.line_segment([c + vec2(-8.0, k), c + vec2(8.0, k)], st);
            }
        }
        "smart" => {
            p.add(egui::Shape::line(
                vec![
                    c + vec2(-6.0, -8.0),
                    c + vec2(-6.0, 2.0),
                    c + vec2(-3.0, 7.0),
                    c + vec2(3.0, 7.0),
                    c + vec2(6.0, 2.0),
                    c + vec2(6.0, -8.0),
                ],
                st,
            ));
            p.line_segment([c + vec2(-6.0, -4.0), c + vec2(-2.0, -4.0)], st);
            p.line_segment([c + vec2(2.0, -4.0), c + vec2(6.0, -4.0)], st);
        }
        "local" => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(-6.0, -6.0)], st);
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, 6.0)], st);
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(3.0, -3.0)], Stroke::new(1.2, col.gamma_multiply(0.7)));
        }
        "ruler" => {
            p.line_segment([c + vec2(-8.0, 5.0), c + vec2(8.0, -5.0)], st);
            for k in -2..=2 {
                let at = c + vec2(k as f32 * 3.2, -k as f32 * 2.0);
                p.line_segment([at, at + vec2(1.5, 2.5)], Stroke::new(1.0, col));
            }
        }
        "anchor" => {
            p.rect_stroke(sq(c, 15.0, 12.0), 1.5, st, egui::StrokeKind::Middle);
            p.circle_filled(c + vec2(-7.5, -6.0), 2.0, col);
            p.line_segment([c + vec2(-7.5, -6.0), c + vec2(-2.0, -6.0)], Stroke::new(1.0, col));
        }
        _ => {}
    }
}

impl Engine {
    /// Godot-style strip across the top of the view: every tool one click away. Returns where its free space starts.
    fn toolbar(&mut self, ui: &mut egui::Ui, area: Rect, top: f32, is3d: bool) -> (f32, f32) {
        let painter: egui::Painter = ui.painter().clone();
        let targets: Vec<String> = self.arrange_targets();
        let any: bool = !targets.is_empty();
        let mut calls: Vec<(&'static str, Value)> = vec![];
        let edge: f32 = area.left() + if !is3d && self.xf.nav.rulers { grid2d::RULER_WIDTH } else { 0.0 };
        let y0: f32 = top + 10.0;
        let avail: f32 = (area.bottom() - 8.0 - y0).max(34.0);
        let per_col: usize = ((avail / 34.0) as usize).max(1);
        let (mut sim_x, mut sim_y, mut deepest) = (edge + 7.0, y0, y0);
        // Tools, then Lock and Group, then snapping and measuring (the decisions of 2026-12-21).
        let layout: [(usize, bool); 3] = [(5, true), (2, true), (if is3d { 6 } else { 7 }, false)];
        for (items, divider) in layout {
            for _ in 0..items {
                deepest = deepest.max(sim_y + 32.0);
                sim_y += 34.0;
                if sim_y + 32.0 > y0 + per_col as f32 * 34.0 {
                    sim_y = y0;
                    sim_x += 34.0;
                }
            }
            if divider {
                sim_y += 10.0;
            }
        }
        let used_x: f32 = if sim_y > y0 { sim_x + 34.0 } else { sim_x };
        let rail: Rect = Rect::from_min_max(pos2(edge + 4.0, y0 - 4.0), pos2(used_x + 3.0, deepest + 5.0));
        let bg_at: egui::layers::ShapeIdx = painter.add(egui::Shape::Noop);
        painter.set(bg_at, egui::Shape::rect_filled(rail, 10.0, theme::BACKGROUND));
        painter.add(egui::Shape::rect_stroke(rail, 10.0, Stroke::new(1.0, theme::CONTROL), egui::StrokeKind::Inside));
        ui.interact(rail, egui::Id::unique("view_rail_bg"), egui::Sense::click_and_drag());
        let mut x: (f32, f32) = (edge + 7.0, y0);
        let step = move |at: &mut (f32, f32)| {
            at.1 += 34.0;
            if at.1 + 32.0 > y0 + per_col as f32 * 34.0 {
                at.1 = y0;
                at.0 += 34.0;
            }
        };
        let one = |ui: &mut egui::Ui, x: &mut (f32, f32), id: &str, name: &str, on: bool, enabled: bool, tip: &str| -> bool {
            let rect: Rect = Rect::from_min_size(pos2(x.0, x.1), vec2(32.0, 32.0));
            step(x);
            let response: egui::Response = crate::theme::kit::name(
                ui,
                ui.interact(rect, egui::Id::unique(("tb", id)), if enabled { egui::Sense::click() } else { egui::Sense::hover() }),
                tip,
            );
            let p: &egui::Painter = ui.painter();
            if on {
                p.rect_filled(rect, 7.0, theme::ACCENT_FILL);
            } else if response.hovered() && enabled {
                p.rect_filled(rect, 7.0, theme::DOCK);
            }
            let col: Color32 = if !enabled {
                theme::TEXT_MUTED.gamma_multiply(0.5)
            } else if on {
                tint(name)
            } else {
                tint(name).gamma_multiply(0.8)
            };
            small_glyph(p, rect.center(), name, col);
            response.on_hover_text(tip).clicked() && enabled
        };
        for index in 0..5usize {
            let active: bool = self.xf.tool == index as u8;
            let rect: Rect = Rect::from_min_size(pos2(x.0, x.1), vec2(32.0, 32.0));
            let response: egui::Response =
                crate::theme::kit::name(ui, ui.interact(rect, egui::Id::unique(("tool", index)), egui::Sense::click()), "Stage tool");
            if active {
                painter.rect_filled(rect, 7.0, theme::ACCENT_FILL);
            } else if response.hovered() {
                painter.rect_filled(rect, 7.0, theme::DOCK);
            }
            let key: &str = ["select", "move", "rotate", "scale", "rect"][index];
            tool_glyph(&painter, rect.center(), index, if active { tint(key) } else { tint(key).gamma_multiply(0.75) });
            // Screen readers and the UI tests see which tool is on.
            let label: &str = TOOL_NAMES[index].split("  ").next().unwrap_or_default();
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
            if response.on_hover_text(TOOL_NAMES[index]).clicked() {
                self.xf.tool = index as u8;
            }
            step(&mut x);
        }
        let sep = |x: &mut (f32, f32)| {
            painter.hline((x.0 + 4.0)..=(x.0 + 28.0), x.1 + 3.0, Stroke::new(1.0, theme::CONTROL));
            x.1 += 10.0;
        };
        sep(&mut x);
        // Lock and Group light up when every picked node has them; a click turns them on, or off again (user, 2026-12-21).
        let flag = |key: &str| -> bool {
            let tree: Option<&Value> = self.scene.as_ref().map(|s| &s.tree);
            any && targets.iter().all(|path| tree.and_then(|t| find(t, path)).is_some_and(|n| n[key].as_bool() == Some(true)))
        };
        let (locked, grouped): (bool, bool) = (flag("l"), flag("g"));
        if one(
            ui,
            &mut x,
            "lock",
            "lock",
            locked,
            any,
            &if locked {
                format!("Unlock the selection  {}", keymap::binding(&self.xf.x.settings, "unlock"))
            } else {
                format!("Lock the selection so the view cannot move it  {}", keymap::binding(&self.xf.x.settings, "lock"))
            },
        ) {
            for path in &targets {
                calls.push(("lock", json!([path, !locked])));
            }
        }
        if one(
            ui,
            &mut x,
            "group",
            "group",
            grouped,
            any,
            if grouped { "Ungroup the selection" } else { "Group the selection: clicking a child in the view picks the group" },
        ) {
            calls.push(("edit_group", json!([targets.clone(), !grouped])));
        }
        sep(&mut x);
        let snap_on: bool = self.xf.snap;
        let snap_rect: Rect = Rect::from_min_size(pos2(x.0, x.1), vec2(32.0, 32.0));
        if one(
            ui,
            &mut x,
            "snap",
            "grid",
            snap_on,
            true,
            "Snap to the grid  Y  (hold Ctrl to flip it while dragging; right-click for the steps)",
        ) {
            self.xf.snap = !self.xf.snap;
        }
        // Right-click opens the snap steps (was Arrange › Snap settings…).
        if ui.rect_contains_pointer(snap_rect) && ui.input(|i| i.pointer.secondary_clicked()) {
            self.xf.x.arrange.snap_open = true;
        }
        let grid_on: bool = self.xf.nav.grid;
        if one(ui, &mut x, "show_grid", "show_grid", grid_on, true, "Show the grid") {
            self.xf.nav.grid = !self.xf.nav.grid;
        }
        if is3d {
            let surface_on: bool = self.xf.x.arrange.surface;
            if one(
                ui,
                &mut x,
                "surface",
                "surface",
                surface_on,
                true,
                "Surface snap: a dragged node sticks to whatever is under the pointer",
            ) {
                self.xf.x.arrange.surface = !self.xf.x.arrange.surface;
            }
        } else {
            let smart_on: bool = self.xf.x.arrange.smart;
            if one(ui, &mut x, "smart", "smart", smart_on, true, "Smart snap: line up with the edges and middles of other nodes") {
                self.xf.x.arrange.smart = !self.xf.x.arrange.smart;
            }
        }
        let local_on: bool = self.xf.local;
        let axes_keys: String = keymap::binding(&self.xf.x.settings, "local");
        let axes_tip: String = if local_on {
            format!("Local: move along the node's own axes  {axes_keys}")
        } else {
            format!("Global: move along the world's axes  {axes_keys}")
        };
        if one(ui, &mut x, "local", if local_on { "local" } else { "global" }, local_on, true, &axes_tip) {
            self.xf.local = !self.xf.local;
        }
        let pivot_on: bool = self.xf.x.arrange.own_origins;
        let pivot_tip: &str = if pivot_on {
            "Pivot: each selected node turns and resizes around its own pivot"
        } else {
            "Center: the selected nodes turn and resize around their shared middle"
        };
        if one(ui, &mut x, "pivot", if pivot_on { "pivot" } else { "center" }, pivot_on, true, pivot_tip) {
            self.xf.x.arrange.own_origins = !self.xf.x.arrange.own_origins;
        }
        let ruler_on: bool = self.xf.x.arrange.ruler_on;
        let ruler_tip: String = format!("Ruler: drag in the view to measure  {}", keymap::binding(&self.xf.x.settings, "ruler"));
        if one(ui, &mut x, "ruler", "ruler", ruler_on, true, &ruler_tip) {
            self.xf.x.arrange.ruler_on = !self.xf.x.arrange.ruler_on;
            self.xf.x.arrange.ruler = None;
        }
        if !is3d {
            // One switch for the rulers and their guides: turning it off removes the guides (user, 2026-12-21).
            let rulers_on: bool = self.xf.nav.rulers;
            if one(
                ui,
                &mut x,
                "rulers",
                "rulers",
                rulers_on,
                true,
                "Rulers at the view's edges; drag from them to make guides. Off removes the guides",
            ) {
                self.xf.nav.rulers = !self.xf.nav.rulers;
                if !self.xf.nav.rulers {
                    self.xf.nav.guides.clear();
                }
            }
        }
        for (method, args) in calls {
            self.call(method, args, Rk::Mut);
            self.need_refresh = true;
        }
        (area.left() + 8.0, rail.right())
    }

    /// Buttons that depend on the selected node: icons with a picture popup, after the always-there ones.
    fn toolbar_context(&mut self, ui: &mut egui::Ui, top: f32, mut x: f32, right: f32, is3d: bool) -> f32 {
        let y: f32 = top + 6.0;
        let painter: egui::Painter = ui.painter().clone();
        let targets: Vec<String> = self.arrange_targets();
        let sep = |x: &mut f32| {
            painter.vline(*x + 3.0, (y + 4.0)..=(y + 28.0), Stroke::new(1.0, theme::CONTROL));
            *x += 10.0;
        };
        let class: String = self.sel_class();
        let sel: String = self.sel.clone();
        let mut later: Vec<Act> = vec![];
        let blue = crate::theme::GROUP_6;
        let teal = crate::theme::INFO;
        let pink = crate::theme::GROUP_1;
        let violet = crate::theme::GROUP_7;
        if !is3d && super::kinds::is_a(&class, "Control") && x + 48.0 < right {
            sep(&mut x);
            let flags: Vec<(&str, i64)> = [("size_flags_horizontal", 0), ("size_flags_vertical", 1)]
                .iter()
                .map(|(prop, k)| {
                    (*prop, self.props.iter().find(|i| i.n == *prop).and_then(|i| i.s.trim().parse::<i64>().ok()).unwrap_or(-(1 + *k)))
                })
                .collect();
            icon_popup(ui, x, y, "anchor", blue, "Layout: where this node sticks to its parent and how it grows", |ui| {
                ui.label(RichText::new("Stick to the parent").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                let grid: [[(i64, &str); 3]; 3] = [
                    [(0, "Top left"), (5, "Top centre"), (1, "Top right")],
                    [(4, "Middle left"), (8, "Centre"), (6, "Middle right")],
                    [(2, "Bottom left"), (7, "Bottom centre"), (3, "Bottom right")],
                ];
                for (row, line) in grid.iter().enumerate() {
                    ui.horizontal(|ui| {
                        for (col, (value, tip)) in line.iter().enumerate() {
                            let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(40.0, 30.0), egui::Sense::click(), "Anchor preset");
                            let p = ui.painter();
                            p.rect_filled(rect, 5.0, if resp.hovered() { theme::a(blue, 50) } else { theme::FIELD });
                            p.rect_stroke(rect, 5.0, Stroke::new(1.0, theme::a(blue, 90)), egui::StrokeKind::Inside);
                            let dot = pos2(rect.left() + 7.0 + col as f32 * 13.0, rect.top() + 7.0 + row as f32 * 8.0);
                            p.circle_filled(dot, 3.0, blue);
                            if resp.on_hover_text(*tip).clicked() {
                                later.push(Act::Call("anchors", json!([sel.clone(), value]), Rk::Mut));
                                ui.close();
                            }
                        }
                    });
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (value, label, tip, col) in [
                        (9, "L", "Stretch down the left", teal),
                        (11, "R", "Stretch down the right", teal),
                        (10, "T", "Stretch along the top", pink),
                        (12, "B", "Stretch along the bottom", pink),
                        (13, "V", "Stretch the middle row", violet),
                        (14, "H", "Stretch the middle column", violet),
                        (15, "Fill", "Fill the whole parent", crate::theme::GROUP_4),
                    ] {
                        let _ = label;
                        if theme::stretch_button(ui, value, col, tip).clicked() {
                            later.push(Act::Call("anchors", json!([sel.clone(), value]), Rk::Mut));
                            ui.close();
                        }
                    }
                });
                ui.separator();
                for (axis, (prop, current)) in [("Across", flags[0]), ("Down", flags[1])] {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [46.0, 24.0],
                            egui::Label::new(RichText::new(axis).size(crate::theme::text::BODY).color(theme::TEXT_MUTED)),
                        );
                        for (bit, label, tip, col) in [
                            (1, "Fill", "Stretch to the room it is given", crate::theme::GROUP_4),
                            (2, "Expand", "Take the spare room inside a container", blue),
                            (4, "Centre", "Stay small, in the middle", crate::theme::WARNING),
                            (8, "End", "Stay small, at the far end", violet),
                        ] {
                            let on = current >= 0 && current & bit != 0;
                            let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(52.0, 26.0), egui::Sense::click(), tip);
                            let p = ui.painter();
                            p.rect_filled(
                                rect,
                                13.0,
                                if on {
                                    theme::a(col, 90)
                                } else if resp.hovered() {
                                    theme::a(col, 36)
                                } else {
                                    theme::FIELD
                                },
                            );
                            p.rect_stroke(rect, 13.0, Stroke::new(1.0, theme::a(col, if on { 220 } else { 80 })), egui::StrokeKind::Inside);
                            p.text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                label,
                                egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                                if on { theme::TEXT } else { col },
                            );
                            if resp.on_hover_text(tip).clicked() && current >= 0 {
                                later.push(Act::SetProp(prop.into(), (if on { current & !bit } else { current | bit }).to_string()));
                            }
                        }
                    });
                }
            });
            x += 46.0;
        }
        if super::kinds::is_a(&class, "MeshInstance3D") && x + 48.0 < right {
            sep(&mut x);
            icon_popup(ui, x, y, "collider", teal, "Mesh: make colliders and outlines", |ui| {
                for (label, mode, tip) in [
                    ("Static body", "static", "A StaticBody3D child with the exact shape of this mesh"),
                    ("Exact shape", "trimesh", "A CollisionShape3D next to this mesh with its exact shape (for static things)"),
                    ("Convex shape", "convex", "A simpler wrapped shape that also works on moving bodies"),
                    ("Simple convex", "convex_simple", "A convex shape with far fewer points"),
                ] {
                    if theme::icon_text_button(ui, "collider", label, false, tip).clicked() {
                        later.push(Act::Call("mesh_collision", json!([sel.clone(), mode]), Rk::Mut));
                        ui.close();
                    }
                }
                ui.separator();
                if theme::icon_text_button(ui, "inset", "Outline mesh", false, "A slightly bigger copy next to this mesh: an outline look")
                    .clicked()
                {
                    later.push(Act::Call("mesh_outline", json!([sel.clone(), 0.05]), Rk::Mut));
                    ui.close();
                }
            });
            x += 46.0;
        }
        if super::kinds::is_a(&class, "Sprite2D") && x + 48.0 < right {
            sep(&mut x);
            icon_popup(ui, x, y, "collider", pink, "Sprite: make a collider from the picture", |ui| {
                if theme::icon_text_button(
                    ui,
                    "collider",
                    "Outline collider",
                    false,
                    "A CollisionPolygon2D next to this sprite that follows the solid pixels",
                )
                .clicked()
                {
                    later.push(Act::Call("sprite_collision", json!([sel.clone()]), Rk::Mut));
                    ui.close();
                }
            });
            x += 46.0;
        }
        if !is3d && !targets.is_empty() && x + 48.0 < right {
            sep(&mut x);
            let picked: Vec<String> = targets.clone();
            icon_popup(ui, x, y, "bone", violet, "Bones: build a skeleton from the selected parts", |ui| {
                theme::enabled_group(ui, picked.len() > 1, "Select two or more parts first", |ui| {
                    if theme::icon_text_button(
                        ui,
                        "bone",
                        "Make bones",
                        false,
                        "Select the parts of a limb from its start to its end (two or more)",
                    )
                    .clicked()
                    {
                        later.push(Act::Call("make_bones", json!([picked.clone()]), Rk::Mut));
                        ui.close();
                    }
                });
            });
            x += 46.0;
        }
        // Selection buttons that came from the old Arrange drop-down and camera menu (user, 2026-12-21).
        let text_button = |ui: &mut egui::Ui, x: &mut f32, label: &str, tip: &str| -> bool {
            let width: f32 =
                ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT).size().x
                    + 20.0;
            if *x + width + 10.0 > right {
                return false;
            }
            sep(x);
            let rect: Rect = Rect::from_min_size(pos2(*x, y), vec2(width, 32.0));
            *x += width + 4.0;
            ui.put(rect, crate::theme::kit::Button::new(label)).on_hover_text(tip).clicked()
        };
        if is3d
            && !targets.is_empty()
            && text_button(
                ui,
                &mut x,
                "Drop to floor",
                &format!(
                    "Drop the selection onto whatever is under it, or onto height 0  {}",
                    keymap::binding(&self.xf.x.settings, "snap_floor")
                ),
            )
        {
            later.push(Act::Call("floor", json!([targets.clone()]), Rk::Mut));
        }
        if !is3d && !targets.is_empty() && text_button(ui, &mut x, "Set pivot", "Click in the view to put the selection's pivot there") {
            self.xf.x.arrange.pivot_next = true;
        }
        let through: bool = !self.xf.nav.look_through.is_empty();
        if is3d && (class == "Camera3D" || through) {
            let (label, tip) = if through {
                ("Leave the camera", "Back to the editor camera")
            } else {
                ("Look through camera", "See the scene through this camera; moving the view moves the camera")
            };
            if text_button(ui, &mut x, label, tip) {
                self.xf.nav.look_through = if through { String::new() } else { sel.clone() };
            }
        }
        for act in later {
            self.run(act);
        }
        x
    }
}

fn icon_popup(ui: &mut egui::Ui, x: f32, y: f32, glyph_id: &str, tint: Color32, tip: &str, add: impl FnOnce(&mut egui::Ui)) {
    let rect = Rect::from_min_size(pos2(x, y), vec2(42.0, 32.0));
    let resp =
        crate::theme::kit::name(ui, ui.interact(rect, egui::Id::unique(("toolbar_popup", glyph_id, x as i32)), egui::Sense::click()), tip);
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 7.0, theme::a(tint, 36));
    }
    theme::glyph(p, glyph_id, rect.center() + vec2(-5.0, 0.0), tint);
    p.add(egui::Shape::convex_polygon(
        vec![rect.center() + vec2(7.0, -1.0), rect.center() + vec2(13.0, -1.0), rect.center() + vec2(10.0, 3.0)],
        tint,
        Stroke::NONE,
    ));
    let resp = resp.on_hover_text(tip);
    crate::theme::kit::settings_menu(&resp, |ui| {
        ui.set_min_width(220.0);
        add(ui);
    });
}

pub(super) fn crumbs(scene: &str, selected: &str) -> Vec<(String, String)> {
    if selected.is_empty() {
        return Vec::new();
    }
    let root = scene.rsplit('/').next().unwrap_or(scene).trim_end_matches(".tscn").trim_end_matches(".scn");
    let mut steps = vec![(root.to_string(), ".".to_string())];
    let mut path = String::new();
    for part in selected.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(part);
        steps.push((part.to_string(), path.clone()));
    }
    steps
}
