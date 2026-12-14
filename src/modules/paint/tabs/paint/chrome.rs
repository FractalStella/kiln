//! Paint's tool column, document picker, gallery, top bar and palettes.
use super::*;

/// The canvas list: cards per row, card size, the gap between cards, the scrollbar's room and the list's tallest height.
const GALLERY_COLS: f32 = 5.0;
const GALLERY_CARD: egui::Vec2 = vec2(86.0, 104.0);
const GALLERY_GAP: f32 = 6.0;
const GALLERY_SCROLLBAR: f32 = 12.0;
const GALLERY_MAX_H: f32 = 560.0;

/// Room the colour squares and the swap button need under the tools.
const COLOUR_BLOCK_H: f32 = 96.0;
const TOOL_COLUMN_ID: &str = "paint_tools";
/// The tool column's groups (QA-0185): move and select, paint, fill, shapes, text, picker; each in its group colour.
const TOOL_GROUPS: [(&[Tool], egui::Color32); 6] = [
    (&[Tool::Move, Tool::Select, Tool::Lasso, Tool::Wand], crate::theme::GROUP_6),
    (&[Tool::Brush, Tool::Pencil, Tool::Eraser, Tool::Spray, Tool::Dither, Tool::Smudge, Tool::Blur], crate::theme::GROUP_2),
    (&[Tool::Fill, Tool::Gradient], crate::theme::GROUP_4),
    (&[Tool::Line, Tool::Rect, Tool::Ellipse], crate::theme::GROUP_5),
    (&[Tool::Text], crate::theme::GROUP_7),
    (&[Tool::Pick], crate::theme::GROUP_8),
];

/// The group colour of tool `t` in the tool column.
pub(super) fn tool_colour(t: Tool) -> egui::Color32 {
    TOOL_GROUPS.iter().find(|g| g.0.contains(&t)).map_or(crate::theme::TEXT_SECONDARY, |g| g.1)
}

impl Paint {
    pub(super) fn tool_column(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            // The colours stay in view: when the window is short the tools scroll above them.
            egui::ScrollArea::vertical().max_height((ui.available_height() - COLOUR_BLOCK_H).max(60.0)).auto_shrink([false, true]).show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing.y = crate::theme::size::GAP_S;
                    for (n, (group, colour)) in TOOL_GROUPS.iter().enumerate() {
                        let items: Vec<crate::ui::dock::flyout::Item> = group
                            .iter()
                            .map(|&t| crate::ui::dock::flyout::Item {
                                name: TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1).to_string(),
                                keys: actions::keys(actions::tool_action(t)),
                                hint: hint(t).to_string(),
                            })
                            .collect();
                        let lit = group.iter().position(|t| self.tool_lit(*t));
                        let mut icon = |p: &egui::Painter, i: usize, c: Pos2, col: egui::Color32| tool_icon(p, group[i], c, col);
                        if let Some(i) = crate::ui::dock::flyout::group(ui, TOOL_COLUMN_ID, n, *colour, &items, lit, &mut icon) {
                            self.select_tool(group[i]);
                            self.spring = None;
                        }
                    }
                },
            );
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            let back = ERect::from_min_size(r.min + vec2(13.0, 13.0), vec2(22.0, 22.0));
            let front = ERect::from_min_size(r.min + vec2(1.0, 1.0), vec2(22.0, 22.0));
            // The second colour swaps in without opening the picker (QA-0089); the front square opens it.
            let swap_hit = ui.interact(back, ui.scope_id().with("second_colour"), Sense::click());
            let resp = ui.interact(front, ui.scope_id().with("brush_colour"), Sense::click());
            if crate::theme::steady_tip(swap_hit, |ui| {
                ui.label(colour_panel::SECOND_COLOUR_TIP);
            })
            .clicked()
            {
                self.swap_colors();
            }
            let p = ui.painter();
            colour_panel::swatch(p, back, self.c2, self.clear[1]);
            p.rect_stroke(back, 3.0, EStroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Outside);
            colour_panel::swatch(p, front, self.c1, self.clear[0]);
            p.rect_stroke(
                front,
                3.0,
                EStroke::new(1.5, if resp.hovered() { crate::theme::ACCENT } else { crate::theme::BACKGROUND }),
                egui::StrokeKind::Outside,
            );
            let resp = crate::theme::steady_tip(resp, |ui| {
                ui.label("Colours: primary (left mouse) and secondary (right mouse). Click to pick colours");
            });
            egui::Popup::menu(&resp)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .align(egui::RectAlign::RIGHT_START)
                .show(|ui| self.colour_popover(ui));
            if crate::theme::icon_btn(ui, "switch", "Swap the brush colour and the second colour (X)").clicked() {
                self.swap_colors();
            }
        });
    }
    /// The Docks menu (QA-0125): one row per dock to show or hide it, and one to bring them all back.
    pub(super) fn docks_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::icon_menu(ui, "docks", "Docks: show or hide the panels around the canvas", |ui| {
            let rows: [(&str, &str, &str, bool); 5] = [
                ("gear", "Tool properties", "The settings of the tool in use", self.props_open),
                ("paint", "Colour", "The colour wheel", self.colour_open),
                ("brush", "Brushes", "The brush library", self.brushes_open),
                ("layers", "Layers", "The layers of this canvas and its History tab", self.layers_open),
                ("play", "Game preview", "The picture as the game shows it, and the Navigator tab", self.preview_open),
            ];
            let mut flip = None;
            for (n, (icon, name, tip, on)) in rows.iter().enumerate() {
                if crate::theme::icon_text_button(ui, icon, name, *on, tip).clicked() {
                    flip = Some(n);
                }
            }
            if crate::theme::icon_text_button(
                ui,
                "patterns",
                "Navigator",
                self.navigator,
                "The whole picture with the visible part outlined: drag to pan, zoom, fit",
            )
            .clicked()
            {
                self.navigator = !self.navigator;
            }
            ui.separator();
            if crate::theme::btn(ui, "Show all docks").clicked() {
                (self.props_open, self.colour_open, self.brushes_open, self.layers_open, self.preview_open) =
                    (true, true, true, true, true);
                ui.close();
            }
            match flip {
                Some(0) => self.props_open = !self.props_open,
                Some(1) => self.colour_open = !self.colour_open,
                Some(2) => self.brushes_open = !self.brushes_open,
                Some(3) => self.layers_open = !self.layers_open,
                Some(_) => self.preview_open = !self.preview_open,
                None => {}
            }
        });
    }
    /// Keeps the shown / hidden docks in the saved settings, shared by every Paint tab: a choice saved by another tab
    /// (or at start) is taken over, a change made here is saved.
    pub(super) fn keep_docks(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("paint_docks_open");
        let stored: Option<[bool; 5]> = ctx.data_mut(|m| m.get_persisted(id));
        if let Some(s) = stored.filter(|s| Some(*s) != self.docks_seen) {
            [self.props_open, self.colour_open, self.brushes_open, self.layers_open, self.preview_open] = s;
            self.docks_seen = Some(s);
            return;
        }
        let now = [self.props_open, self.colour_open, self.brushes_open, self.layers_open, self.preview_open];
        if Some(now) != self.docks_seen {
            ctx.data_mut(|m| m.insert_persisted(id, now));
            self.docks_seen = Some(now);
        }
    }
    /// The swatches' popover: the same picker as the Colour dock (wheel, sliders, harmony, recent colours), so one picker
    /// looks the same everywhere.
    pub(super) fn colour_popover(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(230.0);
        ui.set_max_width(230.0);
        crate::theme::section(ui, "Colour");
        self.colour_panel(ui);
        ui.label(egui::RichText::new("The palette is in the bar under the canvas").small().color(crate::theme::TEXT_MUTED));
    }
    pub(super) fn new_dialog(&mut self, cx: &TabCtx) {
        let name = format!("canvas_{}", cx.shared.textures.len() + 1);
        self.dialog = Some(Dialog::New(Box::new(new_texture::Form::new(name, new_texture::load_memory()))));
    }
    pub(super) fn doc_picker(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let (name, size) =
            match doc.as_ref().and_then(|d| cx.shared.texture(d.id).map(|t| (t.name.clone(), format!("{} × {}", d.buf.w, d.buf.h)))) {
                Some(x) => x,
                None => ("No canvas".to_string(), String::new()),
            };
        let ng = ui.painter().layout_no_wrap(
            name.clone(),
            egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()),
            crate::theme::TEXT,
        );
        let sg = ui.painter().layout_no_wrap(size, egui::FontId::proportional(crate::theme::text::BODY), crate::theme::TEXT_MUTED);
        let w = (ng.size().x.min(180.0) + sg.size().x + 70.0).max(150.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(r, 7.0, if resp.hovered() { crate::theme::CONTROL } else { crate::theme::BACKGROUND });
        p.rect_stroke(r, 7.0, EStroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Inside);
        let tr = ERect::from_min_size(r.min + vec2(5.0, 4.0), vec2(22.0, 22.0));
        p.rect_filled(tr, 3.0, crate::theme::FIELD);
        if let Some((_, th)) = doc.as_ref().and_then(|d| self.thumbs.get(&d.id)) {
            let s = th.size_vec2();
            let ir = ERect::from_center_size(tr.center(), s * (22.0 / s.x.max(s.y)));
            p.image(th.id(), ir, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        }
        let tx = tr.right() + 8.0;
        let nw = ng.size().x.min(180.0);
        p.with_clip_rect(ERect::from_min_size(pos2(tx, r.min.y), vec2(nw, r.height()))).galley(
            pos2(tx, r.center().y - ng.size().y / 2.0),
            ng,
            crate::theme::TEXT,
        );
        p.galley(pos2(tx + nw + 8.0, r.center().y - sg.size().y / 2.0), sg, crate::theme::TEXT_MUTED);
        let cx0 = r.right() - 14.0;
        p.add(egui::Shape::convex_polygon(
            vec![pos2(cx0 - 4.0, r.center().y - 2.0), pos2(cx0 + 4.0, r.center().y - 2.0), pos2(cx0, r.center().y + 3.0)],
            crate::theme::TEXT_SECONDARY,
            EStroke::NONE,
        ));
        let resp = resp.on_hover_text("Your canvases: switch, make a new one, import a picture");
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.gallery(ui, cx, doc));
    }
    pub(super) fn gallery(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        ui.set_width(GALLERY_COLS * (GALLERY_CARD.x + GALLERY_GAP) + GALLERY_SCROLLBAR);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Canvases")
                    .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                    .color(crate::theme::TEXT),
            );
            ui.label(egui::RichText::new(format!("{}", cx.shared.textures.len())).color(crate::theme::TEXT_MUTED));
        });
        ui.add_space(4.0);
        let list: Vec<(u32, String, u32, u32)> = cx.shared.textures.iter().map(|t| (t.id, t.name.clone(), t.w, t.h)).collect();
        let mut act: Option<(&'static str, u32)> = None;
        // The list opens tall enough for every card up to its cap, instead of one row with a scrollbar (QA-0120).
        let rows = list.len().max(1).div_ceil(GALLERY_COLS as usize) as f32;
        let tall = (rows * (GALLERY_CARD.y + GALLERY_GAP)).min(GALLERY_MAX_H);
        egui::ScrollArea::vertical().max_height(GALLERY_MAX_H).min_scrolled_height(tall).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(GALLERY_GAP, GALLERY_GAP);
                let cs = GALLERY_CARD;
                for (id, name, w, h) in &list {
                    let (r, resp) = ui.allocate_exact_size(cs, Sense::click());
                    let p = ui.painter();
                    let sel = self.cur == Some(*id);
                    p.rect_filled(
                        r,
                        8.0,
                        if sel {
                            crate::theme::SELECTED
                        } else if resp.hovered() {
                            crate::theme::CONTROL
                        } else {
                            crate::theme::DOCK
                        },
                    );
                    if sel {
                        p.rect_stroke(r, 8.0, EStroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 150)), egui::StrokeKind::Inside);
                    }
                    let tr = ERect::from_min_size(r.min + vec2(7.0, 7.0), vec2(72.0, 64.0));
                    p.rect_filled(tr, 4.0, crate::theme::FIELD);
                    if let Some((_, th)) = self.thumbs.get(id) {
                        let s = th.size_vec2();
                        let k = (72.0 / s.x).min(64.0 / s.y);
                        p.image(
                            th.id(),
                            ERect::from_center_size(tr.center(), s * k),
                            ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            crate::theme::TEXT,
                        );
                    }
                    p.with_clip_rect(r.shrink(4.0)).text(
                        pos2(r.min.x + 7.0, tr.bottom() + 5.0),
                        egui::Align2::LEFT_TOP,
                        name,
                        egui::FontId::proportional(crate::theme::text::BODY),
                        crate::theme::TEXT,
                    );
                    p.text(
                        pos2(r.min.x + 7.0, tr.bottom() + 20.0),
                        egui::Align2::LEFT_TOP,
                        format!("{w} × {h}"),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_MUTED,
                    );
                    let resp = resp.on_hover_text(format!("{name}: click to open, double-click to rename, right-click for more"));
                    if resp.double_clicked() {
                        act = Some(("rename", *id));
                    } else if resp.clicked() {
                        act = Some(("open", *id));
                    }
                    resp.context_menu(|ui| {
                        for (l, a) in [("Open", "open"), ("Rename…", "rename"), ("Duplicate", "dup"), ("Delete…", "delete")] {
                            if crate::theme::btn_any(ui, l).clicked() {
                                act = Some((a, *id));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
        let Some((a, id)) = act else { return };
        match a {
            "open" => self.select_tex(id),
            "rename" => {
                let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                self.dialog = Some(Dialog::Rename { id, name });
            }
            "dup" => {
                let name = cx.shared.texture(id).map_or("texture".into(), |t| format!("{}_copy", t.name));
                match doc.as_ref().filter(|d| d.id == id) {
                    Some(d) => self.duplicate_canvas(cx, d, &name),
                    None => {
                        if let Some((w, h, px)) = cx.shared.texture(id).map(|t| (t.w as i32, t.h as i32, t.rgba.to_vec())) {
                            self.add_tex(cx, &name, w, h, px);
                        }
                    }
                }
            }
            "delete" => self.dialog = Some(Dialog::Delete { id }),
            _ => {}
        }
        if a != "dup" {
            ui.close();
        }
    }
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let name = doc.as_ref().and_then(|d| cx.shared.texture(d.id)).map_or(String::new(), |t| t.name.clone());
            self.doc_picker(ui, cx, doc);
            if crate::theme::quiet_button(ui, "+ New", "A new blank canvas").clicked() {
                self.new_dialog(cx);
            }
            if let Some(d) = doc.as_mut() {
                ui.separator();
                if let Some(redo) = self.wanted_history.take() {
                    if redo {
                        self.redo(d);
                    } else {
                        self.undo(d);
                    }
                }
                ui.separator();
                self.edit_menu(ui, d);
                self.import_menu(ui);
                self.references_menu(ui);
                self.docks_menu(ui);
                let now = self.layout_now(ui.ctx());
                if let Some(l) = crate::ui::dock::workspace::switcher(ui, docks::MODULE, &docks::presets(), &now) {
                    self.apply_layout(ui.ctx(), &l);
                }
                crate::forge_ui::toggle(ui, &mut self.opts.grid, "Grid", &format!("{}, from 2x zoom", actions::tip(&actions::GRID)));
                if crate::forge_ui::toggle(ui, &mut self.opts.tile, "Tile 3×3", &actions::tip(&actions::TILE)) {
                    self.fit_pending = true;
                }
                if crate::theme::tool_button(ui, "fit", false, "Fit in view", &actions::keys(&actions::FIT), "").clicked() {
                    self.fit_pending = true;
                }
                if crate::theme::tool_button(ui, "mirror", self.flip_view, "Flip view", &actions::keys(&actions::FLIP), FLIP_TIP).clicked()
                {
                    self.flip_view = !self.flip_view;
                }
                // One turned view for several open canvases is not supported: the button says so instead of doing nothing.
                let one = self.docs.len() <= 1;
                let turn = crate::theme::enabled_group(ui, one, "Close the other canvases to rotate the view", |ui| {
                    crate::theme::tool_button(
                        ui,
                        "rotate",
                        self.rot != 0.0,
                        "Rotate view",
                        &format!("{} {}", actions::keys(&actions::ROTATE_LEFT), actions::keys(&actions::ROTATE_RIGHT)),
                        ROTATE_TIP,
                    )
                })
                .inner;
                if turn.clicked() {
                    self.rotate_view(ROTATE_STEP);
                }
                if turn.secondary_clicked() {
                    self.rot = 0.0;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let has = doc.is_some();
                if crate::theme::enabled_group(ui, has, "There is no canvas to export yet", |ui| {
                    crate::theme::primary_button(ui, "export", "Export", "Save this canvas as a PNG file")
                })
                .inner
                .clicked()
                {
                    if let Some(d) = doc.as_ref() {
                        let tags = cx.shared.texture(d.id).map(|t| t.tags).unwrap_or_default();
                        self.export_png(d, if name.is_empty() { "texture" } else { &name }, tags);
                    }
                }
                let id = doc.as_ref().map(|d| d.id);
                let g = id.and_then(|i| self.anims.get(&i)).and_then(|a| a.graph_json());
                let mut act: Option<&'static str> = None;
                crate::theme::more_menu(ui, "More", |ui| {
                    ui.separator();
                    if crate::theme::btn(ui, "Keyboard shortcuts").on_hover_text("See and change the keys of every Paint action").clicked()
                    {
                        self.shortcuts.open = true;
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Kiln keys").on_hover_text("Paint's own keys, the default").clicked() {
                        actions::apply_key_set(false);
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Photoshop keys")
                        .on_hover_text("The keys Photoshop uses for the common tools. Replaces the keys you set before")
                        .clicked()
                    {
                        actions::apply_key_set(true);
                        ui.close();
                    }
                    ui.separator();
                    crate::theme::enabled_group(ui, has, "There is no canvas yet", |ui| {
                        if crate::theme::btn(ui, "Rename…").clicked() {
                            act = Some("rename");
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Resize…").clicked() {
                            act = Some("resize");
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Duplicate").clicked() {
                            act = Some("dup");
                            ui.close();
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete canvas…").color(crate::theme::DANGER)).clicked()
                        {
                            act = Some("delete");
                            ui.close();
                        }
                        ui.separator();
                        if crate::theme::btn(ui, "Open in Generate…")
                            .on_hover_text("Open Generate with this canvas as the starting point")
                            .clicked()
                        {
                            act = Some("generate");
                            ui.close();
                        }
                    });
                    if g.is_some()
                        && crate::theme::btn(ui, "Animate in Anim nodes")
                            .on_hover_text("Open the node graph of this canvas's saved animation")
                            .clicked()
                    {
                        act = Some("nodes");
                        ui.close();
                    }
                });
                crate::theme::enabled_group(ui, has, "There is no canvas yet", |ui| {
                    ui.separator();
                    if crate::theme::icon_text_button(
                        ui,
                        "filter",
                        "Adjust",
                        self.dock == 1,
                        "Hue, saturation, brightness, contrast and filters (blur, quantize, dither, make seamless…)",
                    )
                    .clicked()
                    {
                        self.dock = if self.dock == 1 { 0 } else { 1 };
                    }
                });
                match (act, id) {
                    (Some("rename"), Some(id)) => self.dialog = Some(Dialog::Rename { id, name: name.clone() }),
                    (Some("resize"), Some(_)) => {
                        if let Some(d) = doc.as_ref() {
                            self.dialog = Some(Dialog::Resize { w: d.buf.w, h: d.buf.h, mode: ResizeMode::Smooth, anchor: (1, 1) });
                        }
                    }
                    (Some("dup"), Some(_)) => {
                        if let Some(d) = doc.as_ref() {
                            self.duplicate_canvas(cx, d, &format!("{name}_copy"));
                        }
                    }
                    (Some("delete"), Some(id)) => self.dialog = Some(Dialog::Delete { id }),
                    (Some("generate"), Some(id)) => {
                        mailbox::post("generate", "texture", id.to_string());
                        request_tab("generate");
                    }
                    (Some("nodes"), Some(id)) => {
                        if let Some(g) = g {
                            mailbox::post("nodes", "graph", serde_json::json!({"texture": id, "graph": g}).to_string());
                            request_tab("nodes");
                        }
                    }
                    _ => {}
                }
            });
        });
    }

    pub(super) fn swatches(
        ui: &mut egui::Ui,
        list: &[[u8; 3]],
        removable: bool,
        wrap: bool,
        s: f32,
    ) -> (Option<(u8, [u8; 3])>, Option<usize>) {
        let mut pick = None;
        let mut rem = None;
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let body = |ui: &mut egui::Ui| {
            for (i, c) in list.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(s, s), Sense::click());
                ui.painter().rect_filled(r, 2.0, c32(*c));
                if resp.hovered() {
                    ui.painter().rect_stroke(r, 2.0, EStroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Inside);
                }
                let resp = resp.on_hover_text(format!(
                    "{}  ·  click = primary, right-click = secondary{}",
                    ops::rgb2hex(*c),
                    if removable { ", Shift+click = remove" } else { "" }
                ));
                if resp.clicked() {
                    if removable && ui.input(|i| i.modifiers.shift) {
                        rem = Some(i);
                    } else {
                        pick = Some((1, *c));
                    }
                }
                if resp.secondary_clicked() {
                    pick = Some((2, *c));
                }
            }
        };
        if wrap {
            ui.horizontal_wrapped(body);
        } else {
            ui.horizontal(body);
        }
        (pick, rem)
    }

    pub(super) fn palette_bar(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: Option<&Doc>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let pal = self.palette.clone();
            let room = (ui.available_width() - 520.0).max(80.0);
            egui::ScrollArea::horizontal().id_salt("paint_pal_scroll").max_width(room).auto_shrink([true, true]).show(ui, |ui| {
                let (p, rem) = Self::swatches(ui, &pal, true, false, 18.0);
                if let Some((n, c)) = p {
                    self.set_color(n, c);
                }
                if let Some(i) = rem {
                    self.palette.remove(i);
                }
            });
            if pal.is_empty() {
                ui.label(egui::RichText::new("Empty palette").color(crate::theme::TEXT_MUTED));
            }
            if crate::theme::enabled_group(ui, !self.clear[0], "A transparent colour cannot go in the palette", |ui| {
                crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add the primary colour to the palette")
            })
            .inner
            .clicked()
                && !self.palette.contains(&self.c1)
            {
                self.palette.push(self.c1);
            }
            egui::ComboBox::from_id_salt("palpreset").selected_text("Presets").width(78.0).show_ui(ui, |ui| {
                for (name, cols) in ops::palette_presets() {
                    if ui.selectable_label(false, name).clicked() {
                        self.palette = cols.iter().filter_map(|h| ops::hex2rgb(h)).collect();
                    }
                }
            });
            crate::theme::more_menu(ui, "Palette", |ui| {
                if crate::theme::btn(ui, "Import palette…").clicked() {
                    crate::ui::files::pick("paint_pal", || {
                        crate::ui::files::Dialog::new().add_filter("Palette", &["hex", "gpl", "txt", "pal"])
                    });
                    ui.close();
                }
                if crate::theme::btn(ui, "Export palette…").clicked() {
                    let t: String = self.palette.iter().map(|c| format!("{}\n", &ops::rgb2hex(*c)[1..])).collect();
                    crate::ui::files::save_bytes(|| crate::ui::files::Dialog::new().set_file_name("palette.hex"), t.into_bytes());
                    ui.close();
                }
                if crate::theme::btn_any(ui, crate::theme::danger("Clear palette")).clicked() {
                    self.palette.clear();
                    ui.close();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(crate::theme::drag_value(&mut self.extract_n).range(2..=64).prefix("Colours "));
                    if ui
                        .add_enabled(doc.is_some(), egui::Button::new("Extract from canvas"))
                        .on_disabled_hover_text("Open a canvas first")
                        .clicked()
                    {
                        if let Some(d) = doc {
                            let p = ops::extract_palette(&d.buf.crop(d.buf.full()), self.extract_n as usize);
                            if !p.is_empty() {
                                self.palette = p;
                            }
                        }
                        ui.close();
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let Some(d) = doc else { return };
                // The zoom is typed here or picked from the presets (QA-0174); Ctrl+0 fits, Ctrl+1 is 100 %.
                let mut percent = (self.zoom * 100.0).round();
                if ui.add(crate::theme::drag_value(&mut percent).range(2.0..=12800.0).suffix("%").speed(1.0).fixed_decimals(0)).changed() {
                    self.set_zoom_at_centre(percent / 100.0);
                }
                crate::theme::more_menu(ui, "Zoom presets", |ui| {
                    // The same actions the keys run, so the behaviour lives in one place.
                    if crate::theme::btn(ui, "Fit in view").clicked() {
                        self.queued.push(actions::FIT.id);
                        ui.close();
                    }
                    if crate::theme::btn(ui, "100%").clicked() {
                        self.queued.push(actions::ACTUAL_SIZE.id);
                        ui.close();
                    }
                    if crate::theme::btn(ui, "200%").clicked() {
                        self.set_zoom_at_centre(2.0);
                        ui.close();
                    }
                });
                // The turned view's angle (QA-0175); a click turns the view upright again.
                if self.rot != 0.0 {
                    let degrees = self.rot.to_degrees().round().rem_euclid(360.0);
                    ui.label(egui::RichText::new(format!("{degrees}°")).color(crate::theme::TEXT_MUTED));
                    if crate::theme::icon_btn(ui, "rotate", "Turned view: click to turn it upright").clicked() {
                        self.rot = 0.0;
                    }
                }
                if let Some((x, y)) = self.mouse {
                    if x >= 0 && y >= 0 && x < d.buf.w && y < d.buf.h {
                        // The colour you see (every layer and its opacity), not just the current layer's pixel.
                        let p = d.stack.seen(&d.buf, x, y);
                        ui.monospace(format!(
                            "{x},{y}  {}{}",
                            ops::rgb2hex([p[0], p[1], p[2]]),
                            if p[3] < 255 { format!(" a{}", p[3]) } else { String::new() }
                        ));
                    }
                }
                // A message fades after a few seconds, so an old one never sits in the bar.
                const STATUS_SHOWN_SECS: f64 = 5.0;
                let now = ui.input(|i| i.time);
                let seen_id = egui::Id::unique("paint_status_seen");
                let (seen, since) = ui.data(|d| d.get_temp::<(String, f64)>(seen_id)).unwrap_or_default();
                let since = if seen == self.status { since } else { now };
                ui.data_mut(|d| d.insert_temp(seen_id, (self.status.clone(), since)));
                if !self.status.is_empty() {
                    if now - since < STATUS_SHOWN_SECS {
                        ui.colored_label(crate::theme::WARNING, &self.status);
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(STATUS_SHOWN_SECS - (now - since)));
                    } else {
                        self.status.clear();
                    }
                }
                let _ = cx;
            });
        });
        if let Some(p) = crate::ui::files::take("paint_pal") {
            match std::fs::read_to_string(&p) {
                Ok(t) => {
                    let v = parse_palette(&t);
                    if v.is_empty() {
                        self.status = "No colors found".into();
                    } else {
                        self.palette = v;
                    }
                }
                Err(e) => self.status = format!("Palette: {e}"),
            }
        }
    }
}
