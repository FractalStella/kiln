// Home's Projects column, its To do cards and its recent files.
use super::*;
use crate::workspace::{Ask, rgb};

const ROW_H: f32 = 36.0;

impl Home {
    /// The projects, and the ways into one. `fill`: it has the window's height, so the list scrolls
    /// and the guide's button stays at the foot; under the page it simply follows.
    pub(super) fn projects_column(&mut self, ui: &mut egui::Ui, fill: bool, acts: &mut Vec<Act>) {
        let ws = &self.workspace;
        let w = ui.available_width();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Projects").font(egui::FontId::new(crate::theme::text::BODY, theme::logo_font())).color(theme::TEXT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::theme::kit::menu_button(ui, "More", |ui| {
                    ui.set_min_width(240.0);
                    if let Some(a) = crate::workspace::menu_more(ui, ws) {
                        acts.push(Act::Project(a));
                    }
                })
                .response
                .on_hover_text("Godot games, project settings and the default folder");
            });
        });
        let list = ws.listed();
        // Room for the three buttons and the guide's below the list.
        let below = 4.0 * 32.0 + 16.0;
        let rows = |ui: &mut egui::Ui, acts: &mut Vec<Act>| {
            let on = ws.current.is_none();
            if project_row(ui, w, theme::TEXT_MUTED, "No project", if on { "Open now" } else { "" }, on)
                .on_hover_text("For quick one-off work. New files go into the general Kiln folder")
                .clicked()
            {
                acts.push(Act::Project(Ask::Switch(None)));
            }
            for p in &list {
                let on = ws.current.as_ref() == Some(&p.folder);
                let side = if on {
                    "Open now"
                } else if p.pinned {
                    "Pinned"
                } else {
                    ""
                };
                let resp = project_row(ui, w, rgb(p.colour), &p.about.name, side, on).on_hover_text(p.folder.display().to_string());
                if resp.clicked() {
                    acts.push(Act::Project(Ask::Switch(Some(p.folder.clone()))));
                }
                crate::ui::menu::right_click(&resp, |ui| {
                    let (icon, label) = if p.pinned { ("unpin", "Unpin") } else { ("pin", "Pin to the front") };
                    if crate::ui::menu::item(ui, icon, label).clicked() {
                        acts.push(Act::Project(Ask::Pin(p.folder.clone())));
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "gear", "Project settings…").clicked() {
                        acts.push(Act::Project(Ask::Settings(p.folder.clone())));
                        ui.close();
                    }
                });
            }
        };
        if fill {
            let room = (ui.available_height() - below).max(ROW_H * 2.0);
            egui::ScrollArea::vertical().id_salt("home_projects").max_height(room).show(ui, |ui| rows(ui, acts));
        } else {
            rows(ui, acts);
        }
        ui.add_space(6.0);
        for (icon, label, tip, ask) in [
            ("plus", "New project", "Starts an empty project in the default folder", Ask::New),
            ("open", "Open a folder", "Makes a folder of work you already have a project", Ask::AddFolder),
            ("import", "Get from GitHub", "Copy a GitHub repository into a new project", Ask::FromGit),
        ] {
            if theme::btn_icon_wide(ui, icon, label, w).on_hover_text(tip).clicked() {
                acts.push(Act::Project(ask));
            }
        }
        if fill {
            ui.add_space((ui.available_height() - 30.0).max(0.0));
        }
        if theme::btn_icon(ui, "help", "New to making games?").on_hover_text("Pick what you want to make and follow the steps").clicked() {
            self.guide.open = true;
        }
    }

    /// One row of cards, two on a narrow page; "Show" picks which kinds appear.
    pub(super) fn todo_row(&mut self, ui: &mut egui::Ui, aw: f32, items: Vec<crate::overview::Item>, acts: &mut Vec<Act>) {
        let q = ui.painter().clone();
        ui.horizontal(|ui| {
            heading(ui, &q, (aw - 90.0).max(80.0), "To do");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::theme::kit::menu_button(ui, ("Show", crate::theme::kit::arrow()), |ui| {
                    for (id, title) in crate::overview::WIDGETS.into_iter().filter(|w| crate::overview::widget_shown(w.0)) {
                        let mut on = !self.hidden_widgets.iter().any(|h| h == id);
                        if crate::ui::menu::check(ui, &mut on, &title).changed() {
                            let mut next = self.hidden_widgets.clone();
                            next.retain(|h| h != id);
                            if !on {
                                next.push(id.to_string());
                            }
                            acts.push(Act::Widgets(next));
                        }
                    }
                })
                .response
                .on_hover_text("Choose which cards show here");
                if items.len() > 4 {
                    let more = if self.todo_all { "Show fewer".to_string() } else { format!("{} more", items.len() - 4) };
                    if theme::btn(ui, &more).clicked() {
                        self.todo_all = !self.todo_all;
                    }
                }
            });
        });
        // Says how to get git when it is missing; the git cards are empty without it.
        if self.overview.data.git.is_some() {
            theme::git_missing(ui);
        }
        if items.is_empty() {
            // As high as a row of cards, so the recent files below stay put when the first card comes. Nothing is
            // claimed before the folder has been read.
            let row = grid(ui, aw, 1, 1, TILE_H, 10.0)(0);
            if self.overview.data.read {
                q.text(
                    pos2(row.left() + 2.0, row.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Nothing waiting",
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_MUTED,
                );
            }
            ui.add_space(10.0);
            return;
        }
        let per = if aw >= 880.0 { 4 } else { 2 };
        let count = if self.todo_all { items.len() } else { items.len().min(4) };
        let zone = grid(ui, aw, count, per, TILE_H, 10.0);
        for (k, item) in items.into_iter().take(count).enumerate() {
            let r = zone(k);
            let resp = crate::theme::kit::name(ui, ui.interact(r, ui.scope_id().with(("todo", k)), egui::Sense::click()), "To do card");
            tile_face(&q, r, resp.hovered() || resp.has_focus(), resp.is_pointer_button_down_on(), false);
            theme::glyph(&q, item.icon, pos2(r.left() + 22.0, r.center().y), theme::TEXT_SECONDARY);
            let sub_col = if item.urgent { theme::WARNING } else { theme::TEXT_MUTED };
            two_lines(&q, r, &item.title, Some(item.sub.as_str()).filter(|s| !s.is_empty()), sub_col, r.right() - 8.0);
            theme::focus_ring(ui, &resp);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", item.title, item.sub)));
            if resp
                .on_hover_text(format!("{}\n{}", item.title, item.sub).trim_end())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                acts.push(from_overview(item.go));
            }
        }
        ui.add_space(10.0);
    }

    /// The latest files as pictures: a second row only when the window has the height for it.
    pub(super) fn recent_grid(
        &mut self,
        ui: &mut egui::Ui,
        aw: f32,
        wall: &[&'static suite::Module],
        recent: &[(SystemTime, PathBuf, &'static suite::Module)],
        acts: &mut Vec<Act>,
    ) {
        let files: Vec<_> = recent.iter().filter(|x| wall.iter().any(|w| w.id == x.2.id)).collect();
        if files.is_empty() {
            return;
        }
        let q = ui.painter().clone();
        let ctx = ui.ctx().clone();
        heading(ui, &q, aw, "Recent files");
        let gap = 10.0;
        let cols = (((aw + gap) / (170.0 + gap)).floor() as usize).clamp(1, 7);
        let cw = (aw - (cols as f32 - 1.0) * gap) / cols as f32;
        let pic = (cw * 0.52).clamp(RECENT_PIC.0, RECENT_PIC.1);
        let h = pic + RECENT_FOOT;
        let left = ui.clip_rect().bottom() - ui.cursor().top();
        let rows = if left >= 2.0 * h + gap { 2 } else { 1 };
        let count = files.len().min(cols * rows);
        let zone = grid(ui, aw, count, cols, h, gap);
        for (k, x) in files.into_iter().take(count).enumerate() {
            let (when, file, m) = (&x.0, &x.1, x.2);
            let r = zone(k);
            let resp =
                crate::theme::kit::name(ui, ui.interact(r, ui.scope_id().with(("recent_card", k)), egui::Sense::click()), "Recent file");
            let hot = resp.hovered() || resp.has_focus();
            tile_face(&q, r, hot, resp.is_pointer_button_down_on(), false);
            let th = Rect::from_min_size(r.min, vec2(r.width(), pic)).shrink(1.0);
            match self.preview(&ctx, file) {
                Some(tex) => {
                    let sz = tex.size_vec2();
                    let kk = (th.width() / sz.x).max(th.height() / sz.y);
                    let uv = vec2(th.width() / (sz.x * kk), th.height() / (sz.y * kk));
                    q.image(
                        tex.id(),
                        th,
                        Rect::from_min_max(pos2(0.5 - uv.x * 0.5, 0.5 - uv.y * 0.5), pos2(0.5 + uv.x * 0.5, 0.5 + uv.y * 0.5)),
                        theme::NO_TINT,
                    );
                }
                None => {
                    let g = hearth::glaze(m.id);
                    q.rect_filled(th, 7.0, theme::a(g, 26));
                    hearth::mark(&q, m.id, th.center(), 1.0, g);
                }
            }
            let y = r.bottom() - RECENT_FOOT * 0.5;
            hearth::mark(&q, m.id, pos2(r.left() + 16.0, y), 0.4, hearth::glaze(m.id));
            let age = crate::util::time::ago_since(*when);
            let small = egui::FontId::proportional(crate::theme::text::SMALL);
            let age_w = q.layout_no_wrap(age.clone(), small.clone(), theme::TEXT_MUTED).size().x;
            q.text(pos2(r.right() - 8.0, y), egui::Align2::RIGHT_CENTER, age, small, theme::TEXT_MUTED);
            theme::text_fit(
                &q,
                pos2(r.left() + 30.0, y),
                egui::Align2::LEFT_CENTER,
                &file.file_stem().map_or_else(|| file_name(file), |n| n.to_string_lossy().to_string()),
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::TEXT,
                (r.width() - 44.0 - age_w).max(10.0),
                true,
            );
            theme::focus_ring(ui, &resp);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("{} {}", file_name(file), m.title)));
            if resp.on_hover_text(file.display().to_string()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(Act::OpenFile(m, file.clone()));
            }
        }
        ui.add_space(10.0);
    }
}

/// A project's row: its colour, its name and, at the right end, whether it is open or pinned.
fn project_row(ui: &mut egui::Ui, w: f32, colour: Color32, name: &str, side: &str, on: bool) -> egui::Response {
    let (r, resp) = crate::theme::kit::hand_drawn_selected(ui, vec2(w, ROW_H), egui::Sense::click(), name, on);
    let p = ui.painter();
    if on || resp.hovered() || resp.has_focus() {
        p.rect_filled(r, 6.0, theme::CONTROL);
    }
    let sw = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 10.0), vec2(28.0, 20.0));
    p.rect_filled(sw, 4.0, theme::a(colour, 170));
    let small = egui::FontId::proportional(crate::theme::text::SMALL);
    let side_w = if side.is_empty() { 0.0 } else { p.layout_no_wrap(side.to_string(), small.clone(), theme::TEXT_MUTED).size().x + 6.0 };
    p.text(pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, side, small, theme::TEXT_MUTED);
    theme::text_fit(
        p,
        pos2(sw.right() + 10.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(crate::theme::text::BODY),
        theme::TEXT,
        (r.right() - sw.right() - 18.0 - side_w).max(10.0),
        true,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
