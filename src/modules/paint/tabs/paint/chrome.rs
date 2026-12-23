//! Paint's tool column, document picker, gallery, top bar and palettes.
use super::*;

/// The Canvases list's name for its saved list view.
const GALLERY_DOCK: &str = "paint.canvases";
/// The gap between cells, the scrollbar's room and the list's tallest height.
const GALLERY_GAP: f32 = 6.0;
const GALLERY_SCROLLBAR: f32 = 12.0;
const GALLERY_MAX_H: f32 = 560.0;

/// Room the colour squares and the swap button need under the tools.
const COLOUR_BLOCK_H: f32 = 96.0;
const TOOL_COLUMN_ID: &str = "paint_tools";
/// The group colour of tool `t` in the tool column.
pub(super) fn tool_colour(t: Tool) -> egui::Color32 {
    t.spec().group.colour()
}

/// A tool button being dragged (card 226): the tool, and whether its whole group goes (Shift held as the drag began).
#[derive(Clone, Copy)]
struct ToolDrag {
    tool: Tool,
    whole: bool,
}

/// What a tool drag does if it drops at `at` over `target`: the edge it lands on, the rect that edge belongs to (the
/// target's button, or its whole group's for a group drag) and whether it lands after the target. `None` where the
/// drop would change nothing, so no line claims otherwise.
fn tool_landing(
    order: &super::tool_column::Column,
    rects: &[Vec<egui::Rect>],
    d: ToolDrag,
    target: Tool,
    at: Pos2,
    columns: usize,
) -> Option<(crate::theme::DropEdge, egui::Rect, bool)> {
    use crate::theme::DropEdge;
    let g = order.iter().position(|gr| gr.contains(&target))?;
    let i = order[g].iter().position(|&t| t == target)?;
    if d.whole {
        // Groups stack top to bottom in one column and in several (each its own rows), so a group lands above or below.
        if order[g].contains(&d.tool) {
            return None;
        }
        let r = rects[g].iter().fold(egui::Rect::NOTHING, |u, r| u.union(*r));
        let after = at.y > r.center().y;
        return Some((if after { DropEdge::Below } else { DropEdge::Above }, r, after));
    }
    if d.tool == target {
        return None;
    }
    let r = rects[g][i];
    // One column stacks tools; several lay a group out in rows, left to right.
    Some(match columns {
        1 if at.y > r.center().y => (DropEdge::Below, r, true),
        1 => (DropEdge::Above, r, false),
        _ if at.x > r.center().x => (DropEdge::Right, r, true),
        _ => (DropEdge::Left, r, false),
    })
}

/// The tool button being dragged, if one is: the Quick access dock takes it.
pub(super) fn dragged_tool(ctx: &egui::Context) -> Option<Tool> {
    egui::DragAndDrop::payload::<ToolDrag>(ctx).map(|d| d.tool)
}

impl Paint {
    /// Sets the tool column's order and keeps it app-wide.
    pub(super) fn set_tool_order(&mut self, col: super::tool_column::Column) {
        super::tool_column::save(&col);
        self.docks.tool_order = col;
    }

    pub(super) fn tool_column(&mut self, ui: &mut egui::Ui) {
        // The colours stay in view: when the window is short the tools scroll above them (the shared rail).
        let zone = ui.available_rect_before_wrap();
        let me = std::cell::RefCell::new(&mut *self);
        crate::theme::rail(
            ui,
            "paint_tools",
            COLOUR_BLOCK_H,
            |ui, columns| {
                let order = me.borrow().docks.tool_order.clone();
                // Each button's rect by group, and the drag hovering or dropped on a button, settled after the loop
                // because a group drag's line spans the target's whole group.
                let mut rects: Vec<Vec<egui::Rect>> = Vec::new();
                let mut over: Option<(ToolDrag, Tool, bool)> = None;
                let mut n = 0;
                for (g, group) in order.iter().enumerate() {
                    if g > 0 {
                        if columns == 1 {
                            ui.add_space(crate::theme::size::GAP_S);
                        } else {
                            ui.end_row();
                        }
                    }
                    rects.push(Vec::new());
                    for &t in group {
                        let spec = t.spec();
                        // One item per button, so the flyout's own hold and right-click menu never open here and the
                        // context menu below is the only one.
                        let items = vec![crate::ui::dock::flyout::Item {
                            name: t.name().to_string(),
                            keys: actions::keys(&spec.action),
                            hint: spec.hint.to_string(),
                        }];
                        let lit = me.borrow().tool_lit(t).then_some(0);
                        let mut icon = |p: &egui::Painter, _: usize, c: Pos2, col: egui::Color32| tool_icon(p, t, c, col);
                        let (picked, resp) = crate::ui::dock::flyout::group(
                            ui,
                            TOOL_COLUMN_ID,
                            n,
                            spec.group.colour(),
                            &items,
                            lit,
                            Some("Drag to move it, Shift+drag to move its group"),
                            &mut icon,
                        );
                        n += 1;
                        if let Some(r) = rects.last_mut() {
                            r.push(resp.rect);
                        }
                        if picked.is_some() {
                            let mut p = me.borrow_mut();
                            p.select_tool(t);
                            p.spring = None;
                        }
                        if resp.drag_started() {
                            resp.dnd_set_drag_payload(ToolDrag { tool: t, whole: ui.input(|i| i.modifiers.shift) });
                        }
                        if let Some(d) = resp.dnd_release_payload::<ToolDrag>() {
                            over = Some((*d, t, true));
                        } else if let Some(d) = resp.dnd_hover_payload::<ToolDrag>() {
                            over = over.or(Some((*d, t, false)));
                        }
                        resp.context_menu(|ui| {
                            if crate::theme::menu_item_icon(ui, "bolt", crate::theme::TEXT_SECONDARY, "Add to Quick access").clicked() {
                                me.borrow_mut().quick_add(super::quick::Entry::Tool(spec.action.id.to_string()));
                                ui.close();
                            }
                            let (custom, was) = {
                                let p = me.borrow();
                                (p.docks.tool_order != super::tool_column::default_column(), p.docks.tool_order_was.is_some())
                            };
                            if !custom && was {
                                if crate::theme::menu_item_icon(ui, "undo", crate::theme::TEXT_SECONDARY, "Bring back my tool order")
                                    .clicked()
                                {
                                    let mut p = me.borrow_mut();
                                    if let Some(col) = p.docks.tool_order_was.take() {
                                        p.set_tool_order(col);
                                    }
                                    ui.close();
                                }
                            } else if crate::theme::enabled_group(ui, custom, "The tools are in Kiln's order", |ui| {
                                crate::theme::menu_item_icon(ui, "undo", crate::theme::TEXT_SECONDARY, "Reset the tool order")
                            })
                            .inner
                            .clicked()
                            {
                                let mut p = me.borrow_mut();
                                p.docks.tool_order_was = Some(p.docks.tool_order.clone());
                                p.set_tool_order(super::tool_column::default_column());
                                ui.close();
                            }
                        });
                    }
                }
                let at = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
                let landing = over.zip(at).and_then(|((d, target, dropped), at)| {
                    tool_landing(&order, &rects, d, target, at, columns).map(|l| (d, target, dropped, l))
                });
                if let Some((d, target, dropped, (edge, r, after))) = landing {
                    if dropped {
                        let mut col = order.clone();
                        if d.whole {
                            super::tool_column::move_group(&mut col, d.tool, target, after);
                        } else {
                            super::tool_column::move_tool(&mut col, d.tool, target, after);
                        }
                        me.borrow_mut().set_tool_order(col);
                    } else {
                        crate::theme::drop_line(ui.painter(), r, edge);
                    }
                }
                me.borrow_mut().pinned_buttons(ui, columns);
            },
            |ui| me.borrow_mut().colour_block(ui),
        );
        self.pin_drop(ui, zone);
    }

    /// The two colour squares under the tools: primary in front, secondary behind.
    fn colour_block(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(crate::theme::size::GAP_M);
            let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            let back = ERect::from_min_size(r.min + vec2(13.0, 13.0), vec2(22.0, 22.0));
            let front = ERect::from_min_size(r.min + vec2(1.0, 1.0), vec2(22.0, 22.0));
            // The second colour swaps in without opening the picker (QA-0089); the front square shows the Colour dock.
            let swap_hit =
                crate::theme::kit::name(ui, ui.interact(back, ui.scope_id().with("second_colour"), Sense::click()), "Swap colours");
            let resp = crate::theme::kit::name(ui, ui.interact(front, ui.scope_id().with("brush_colour"), Sense::click()), "Brush colour");
            if crate::theme::steady_tip(swap_hit, |ui| {
                ui.label(colour_panel::SECOND_COLOUR_TIP);
            })
            .clicked()
            {
                self.swap_colors();
            }
            let p = ui.painter();
            colour_panel::swatch(p, back, self.col.c2, self.col.clear[1]);
            p.rect_stroke(back, 3.0, EStroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Outside);
            colour_panel::swatch(p, front, self.col.c1, self.col.clear[0]);
            p.rect_stroke(
                front,
                3.0,
                EStroke::new(1.5, if resp.hovered() { crate::theme::ACCENT } else { crate::theme::BACKGROUND }),
                egui::StrokeKind::Outside,
            );
            let resp = crate::theme::steady_tip(resp, |ui| {
                ui.label("Colours: primary (left mouse) and secondary (right mouse). Click to pick colours in the Colour dock");
            });
            if resp.clicked() {
                self.show_panel("colour");
            }
            if crate::theme::icon_btn(ui, "switch", "Swap the brush colour and the second colour (X)").clicked() {
                self.swap_colors();
            }
        });
    }
    /// The Docks menu (QA-0125): one row per family of panels to show or hide it, and one to bring them all back.
    pub(super) fn docks_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::sub_menu(ui, "Docks", "docks", |ui| {
            let ctx = ui.ctx().clone();
            // One row per docks::FAMILIES entry, in its order.
            let rows: [(&str, &str, &str); 6] = [
                ("paint", "Colour", "The colour wheel, the palette and the sliders"),
                ("brush", "Brushes", "Every brush: search, categories, favourites"),
                ("layers", "Layers", "The layers of this canvas, History, Fill layer and Layer effects"),
                ("play", "Game preview", "The picture as the game shows it, the Navigator and the Timelapse"),
                ("bolt", "Quick access", "Sets of the tools, brushes, colours and actions you use most"),
                ("animate", "Frames", "The frames of an animation: draw, play and time them"),
            ];
            for (k, (icon, name, tip)) in rows.iter().enumerate() {
                let on = docks::family_open(&ctx, k);
                if crate::theme::icon_text_button(ui, icon, name, on, tip).clicked() {
                    docks::set_family(&ctx, k, !on);
                }
            }
            ui.separator();
            if crate::theme::icon_text_button(ui, "patterns", "Navigator", false, "The whole picture with the visible part outlined")
                .clicked()
            {
                self.show_panel("navigator");
                ui.close();
            }
            if crate::theme::btn(ui, "Show all docks").clicked() {
                for k in (0..docks::FAMILIES.len()).filter(|k| *k != docks::FRAMES) {
                    docks::set_family(&ctx, k, true);
                }
                ui.close();
            }
        });
    }
    pub(super) fn new_dialog(&mut self, cx: &TabCtx) {
        let name = format!("canvas_{}", cx.shared.textures.len() + 1);
        self.dialog = Some(Dialog::New(Box::new(new_texture::Form::new(name, new_texture::load_memory()))));
    }
    pub(super) fn gallery(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let width = crate::theme::fit_width(ui.ctx(), crate::theme::size::GALLERY_W);
        ui.set_width(width);
        let mut mode = crate::ui::list_view::ListMode::default();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Canvases")
                    .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                    .color(crate::theme::TEXT),
            );
            ui.label(egui::RichText::new(format!("{}", cx.shared.textures.len())).color(crate::theme::TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                mode = crate::ui::list_view::mode_button(ui, GALLERY_DOCK);
            });
        });
        ui.add_space(4.0);
        let list: Vec<(u32, String, u32, u32)> = cx.shared.textures.iter().map(|t| (t.id, t.name.clone(), t.w, t.h)).collect();
        let mut act: Option<(&'static str, u32)> = None;
        // The list opens tall enough for every card up to its cap, instead of one row with a scrollbar (QA-0120).
        let crate::ui::list_view::Cells { cols, cell } = crate::ui::list_view::cells(mode, width - GALLERY_SCROLLBAR, GALLERY_GAP);
        let rows = list.len().max(1).div_ceil(cols) as f32;
        let tall = (rows * (cell.y + GALLERY_GAP)).min(GALLERY_MAX_H);
        egui::ScrollArea::vertical().max_height(GALLERY_MAX_H).min_scrolled_height(tall).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(GALLERY_GAP, GALLERY_GAP);
            for chunk in list.chunks(cols) {
                ui.horizontal(|ui| {
                    for (id, name, w, h) in chunk {
                        let (r, resp) = crate::theme::kit::hand_drawn(ui, cell, Sense::click(), "Canvas");
                        crate::ui::list_view::ground(
                            ui.painter(),
                            mode,
                            r,
                            crate::theme::look::State::of(&resp, self.canvases.cur == Some(*id)),
                        );
                        let at = crate::ui::list_view::parts(mode, r);
                        let p = ui.painter();
                        if let (Some(well), Some((_, th))) = (at.preview, self.canvases.thumbs.get(id)) {
                            crate::ui::list_view::show_preview(p, well, th);
                        }
                        let size_text = format!("{w} × {h}");
                        let small = egui::FontId::proportional(crate::theme::text::SMALL);
                        let g = p.layout_no_wrap(size_text, small, crate::theme::TEXT_SECONDARY);
                        let right = at.trailing.x + crate::theme::size::ICON / 2.0;
                        p.galley(pos2(right - g.size().x, at.name_at.y - g.size().y / 2.0), g.clone(), crate::theme::TEXT_SECONDARY);
                        // The name stops a gap before the size.
                        let font = egui::FontId::proportional(crate::theme::text::BODY);
                        let label =
                            crate::theme::elide(p, name, &font, right - g.size().x - crate::theme::size::GAP_M - at.name_at.x, false);
                        p.text(at.name_at, egui::Align2::LEFT_CENTER, label, font, crate::theme::TEXT);
                        let resp = resp.on_hover_text(format!("{name}: click to open, double-click to rename, right-click for more"));
                        if resp.double_clicked() {
                            act = Some(("rename", *id));
                        } else if resp.clicked() {
                            act = Some(("pick", *id));
                        }
                        resp.context_menu(|ui| {
                            use crate::theme::{DANGER, GROUP_6};
                            for (icon, tint, l, a) in [
                                ("open", GROUP_6, "Open", "open"),
                                ("text", GROUP_6, "Rename…", "rename"),
                                ("duplicate", GROUP_6, "Duplicate", "dup"),
                                ("delete", DANGER, "Delete…", "delete"),
                            ] {
                                if crate::theme::menu_item_icon(ui, icon, tint, l).clicked() {
                                    act = Some((a, *id));
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            }
        });
        let Some((a, id)) = act else { return };
        match a {
            "open" | "pick" => self.select_tex(id),
            "rename" => {
                let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                self.dialog = Some(Dialog::Rename { id, name });
            }
            "dup" => {
                let name = cx.shared.texture(id).map_or("texture".into(), |t| format!("{}_copy", t.name));
                match doc.as_ref().filter(|d| d.id == id) {
                    Some(d) => self.duplicate_canvas(cx, d, &name),
                    // Another canvas keeps its layers too: from its open document, or from the layers kept for it.
                    None => match self.canvases.docs.remove(&id) {
                        Some(other) => {
                            self.duplicate_canvas(cx, &other, &name);
                            self.canvases.docs.insert(id, other);
                        }
                        None => {
                            let kept = self.canvases.kept.get(&id).cloned();
                            if let Some((w, h, px, tags)) = cx.shared.texture(id).map(|t| (t.w as i32, t.h as i32, t.rgba.to_vec(), t.tags))
                            {
                                let copy = self.add_tex(cx, &name, w, h, px);
                                cx.shared.set_texture_tags(copy, tags);
                                if let Some(kept) = kept {
                                    self.canvases.kept.insert(copy, kept);
                                }
                            }
                        }
                    },
                }
            }
            "delete" => self.dialog = Some(Dialog::Delete { id }),
            _ => {}
        }
        // A click on a card switches canvas and keeps the list open, so a second click can still make it a
        // double-click (rename); the list closes on a click outside it.
        if !matches!(a, "dup" | "pick") {
            ui.close();
        }
    }
    /// Undo or redo asked by the shell (Ctrl+Z, its undo buttons) since the last frame, on the canvas being drawn.
    pub(super) fn take_wanted_history(&mut self, doc: &mut Option<Doc>) {
        if let Some(d) = doc.as_mut()
            && let Some(redo) = self.wanted_history.take()
        {
            if redo {
                self.redo(d);
            } else {
                self.undo(d);
            }
        }
    }

    /// The open canvases as tabs, in a row on top of the canvas area (topbar mockup, rec 1366): Paint has no menu
    /// bar of its own any more, its menus are in the shell's one top bar (`Tab::menus`).
    pub(super) fn canvas_tabs_row(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        crate::theme::edge_bar(ui, "paint_canvas_tabs", true, |ui| {
            crate::ui::tabs::strip(ui, |ui| self.tab_strip(ui, cx));
        });
    }

    /// Runs `f` with the canvas being shown taken out of `docs`, as `ui` does, for the shell's top bar (drawn before
    /// the tab): its menus need the canvas.
    fn with_doc(&mut self, f: impl FnOnce(&mut Self, &mut Option<Doc>)) {
        let mut doc = self.canvases.cur.and_then(|id| self.canvases.docs.remove(&id));
        f(self, &mut doc);
        if let Some(d) = doc {
            self.canvases.docs.insert(d.id, d);
        }
    }

    /// Paint's entries in the shell's File menu (`Tab::file_items`).
    pub(super) fn shell_file_items(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.with_doc(|p, doc| p.file_entries(ui, cx, doc));
    }

    /// Paint's menus in the shell's top-bar menu (`Tab::menus`): Edit, Image, Layer, Select, Filter and View, each a
    /// submenu there. Every action that had its own button in the old bar is an entry of one of these menus.
    pub(super) fn shell_menus(&mut self, ui: &mut egui::Ui) {
        self.with_doc(|p, doc| {
            if let Some(d) = doc.as_mut() {
                // An open adjustment holds the layer: the menus that change pixels, layers or the selection wait.
                let free = p.live.is_none();
                crate::theme::enabled_group(ui, free, "Apply or cancel the open adjustment first", |ui| {
                    p.edit_menu(ui, d);
                    p.image_menu(ui, d);
                    p.layer_bar_menu(ui, d);
                    p.select_menu(ui, d);
                    p.filter_menu(ui, d);
                });
                p.view_menu(ui, d);
            }
        });
    }

    /// Paint's main action at the right end of the shell's top bar (`Tab::bar_end`): Export.
    pub(super) fn shell_bar_end(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.with_doc(|p, doc| {
            if crate::theme::enabled_group(ui, doc.is_some(), "There is no canvas to export yet", |ui| {
                crate::theme::primary_button(ui, "export", "Export", "Save this canvas as a picture or layered file")
            })
            .inner
            .clicked()
            {
                p.export_dialog(cx, doc.as_ref());
            }
        });
    }

    fn export_dialog(&mut self, cx: &TabCtx, doc: Option<&Doc>) {
        let Some(d) = doc else { return };
        let name = cx.shared.texture(d.id).map_or(String::new(), |t| t.name.clone());
        let (fmt, quality, colour, times) = self.canvases.export_pick;
        self.dialog = Some(Dialog::Export { name: if name.is_empty() { "texture".into() } else { name }, fmt, quality, colour, times });
    }

    /// Paint's File entries: new, open (the canvas list), import, references, timelapse, then this canvas's own
    /// actions and Export.
    fn file_entries(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        use crate::theme::{DANGER, GROUP_5, GROUP_8, INFO, SUCCESS, TEXT_SECONDARY, menu_item_icon};
        {
            if menu_item_icon(ui, "plus", SUCCESS, "New canvas…").on_hover_text("A new blank canvas").clicked() {
                self.new_dialog(cx);
                ui.close();
            }
            if menu_item_icon(ui, "plus", SUCCESS, "New canvas from clipboard").on_hover_text("A canvas of the copied picture").clicked() {
                self.canvas_from_clipboard(cx);
                self.park(doc);
                ui.close();
            }
            crate::theme::sub_menu_open(ui, "Open canvas", "folder", |ui| self.gallery(ui, cx, doc));
            self.import_menu(ui);
            let Some(d) = doc.as_mut() else { return };
            self.references_menu(ui);
            self.timelapse_menu(ui, d, cx);
            ui.separator();
            let id = d.id;
            let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
            if menu_item_icon(ui, "pen", TEXT_SECONDARY, "Rename canvas…").clicked() {
                self.dialog = Some(Dialog::Rename { id, name: name.clone() });
                ui.close();
            }
            if menu_item_icon(ui, "scale", GROUP_5, "Resize canvas…").clicked() {
                self.dialog = Some(Dialog::Resize { w: d.buf.w, h: d.buf.h, mode: ResizeMode::Smooth, anchor: (1, 1), keep_shape: true });
                ui.close();
            }
            let mut linear = d.stack.blend == layers::BlendSpace::Linear;
            if crate::theme::kit::switch(ui, &mut linear, "Linear blending", "")
                .on_hover_text("Mix colours as light, so saturated blends stay bright. Off mixes the sRGB numbers, as older canvases did")
                .changed()
            {
                d.stack.blend = if linear { layers::BlendSpace::Linear } else { layers::BlendSpace::Gamma };
                d.stale = Some(d.buf.full());
                d.buf.dirty = Some(d.buf.full());
            }
            if menu_item_icon(ui, "duplicate", INFO, "Duplicate canvas").clicked() {
                self.duplicate_canvas(cx, d, &format!("{name}_copy"));
                ui.close();
            }
            if crate::suite::reachable("generate")
                && menu_item_icon(ui, "generate", GROUP_8, "Open in Generate").on_hover_text("Open this canvas in Generate").clicked()
            {
                mailbox::post("generate", "texture", id.to_string());
                request_tab("generate");
                ui.close();
            }
            if crate::suite::reachable("nodes")
                && let Some(g) = self.canvases.anims.get(&id).and_then(|a| a.graph_json())
                && menu_item_icon(ui, "nodes", GROUP_8, "Open animation in Anim nodes")
                    .on_hover_text("Open this canvas's saved animation in Anim nodes")
                    .clicked()
            {
                mailbox::post("nodes", "graph", serde_json::json!({"texture": id, "graph": g}).to_string());
                request_tab("nodes");
                ui.close();
            }
            if menu_item_icon(ui, "key", TEXT_SECONDARY, "Keyboard shortcuts…")
                .on_hover_text("See and change the keys of every Paint action")
                .clicked()
            {
                self.shortcuts.open = true;
                ui.close();
            }
            ui.separator();
            if menu_item_icon(ui, "export", crate::theme::ACCENT, "Export…").clicked() {
                self.export_dialog(cx, Some(d));
                ui.close();
            }
            if menu_item_icon(ui, "delete", DANGER, "Delete canvas…").clicked() {
                self.dialog = Some(Dialog::Delete { id });
                ui.close();
            }
        }
    }

    /// The View menu's own entries after guides and grids: tiling, fit, flip, rotate, board, docks.
    pub(super) fn view_more(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{GROUP_5, GROUP_6, GROUP_7, INFO, menu_item_icon};
        ui.separator();
        let check = |on: bool, icon: &'static str| if on { "check" } else { icon };
        if menu_item_icon(ui, check(self.opts.tile, "grid"), GROUP_7, "Tile 3×3").on_hover_text(actions::tip(&actions::TILE)).clicked() {
            self.opts.tile = !self.opts.tile;
            self.view.fit_pending = true;
        }
        let tip = "Lay every open canvas out side by side as artboards, and draw in any of them";
        if menu_item_icon(ui, check(self.board.board_on, "group"), GROUP_6, "Artboards").on_hover_text(tip).clicked() {
            self.board.board_on = !self.board.board_on;
            self.view.fit_pending = true;
            self.board.view_set = false;
        }
        ui.separator();
        if menu_item_icon(ui, "fit", INFO, &format!("Fit in view   {}", actions::keys(&actions::FIT))).clicked() {
            self.view.fit_pending = true;
            ui.close();
        }
        if menu_item_icon(ui, check(self.view.flip_view, "mirror"), INFO, &format!("Flip view   {}", actions::keys(&actions::FLIP)))
            .on_hover_text(FLIP_TIP)
            .clicked()
        {
            self.view.flip_view = !self.view.flip_view;
        }
        let keys = format!("{} {}", actions::keys(&actions::ROTATE_LEFT), actions::keys(&actions::ROTATE_RIGHT));
        if menu_item_icon(ui, "rotate", INFO, &format!("Rotate view   {keys}")).on_hover_text(ROTATE_TIP).clicked() {
            self.rotate_view(ROTATE_STEP);
        }
        if self.view.rot != 0.0 && menu_item_icon(ui, "undo", GROUP_5, "Reset rotation").clicked() {
            self.view.rot = 0.0;
            ui.close();
        }
        ui.separator();
        self.docks_menu(ui);
        // Workspace and Paint settings had buttons in Paint's own menu bar; that bar is gone (one top bar, owner
        // 2026-12-16), so they live here.
        let now = self.layout_now(ui.ctx());
        let label = match crate::ui::dock::workspace::store(ui.ctx(), docks::MODULE).current {
            Some(name) => format!("Workspace: {name}"),
            None => "Workspace".to_string(),
        };
        let mut picked = None;
        crate::theme::sub_menu(ui, &label, "docks", |ui| {
            picked = crate::ui::dock::workspace::menu(ui, docks::MODULE, &docks::presets(), &now);
        });
        if let Some(l) = picked {
            self.apply_layout(ui.ctx(), &l);
        }
        self.settings_menu(ui);
    }
    /// Paint's settings (View menu): settings of Paint itself rather than of a canvas, Pen pressure first.
    pub(super) fn settings_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::sub_menu(ui, "Paint settings", "gear", |ui| {
            crate::theme::sub_menu(ui, "Pen pressure", "curve", |ui| {
                ui.set_min_width(crate::theme::size::CARD_W);
                let on = self.pen.pen_pressure;
                let tip = "Pressing harder paints bigger or stronger. Off, every stroke is even (on by default)";
                let icon = if on { "check" } else { "pressure" };
                if crate::theme::menu_item_icon(ui, icon, crate::theme::GROUP_5, "Pressure").on_hover_text(tip).clicked() {
                    self.pen.pen_pressure = !on;
                }
                ui.separator();
                self.pen_curve_page(ui);
            });
            let tip = "Mix layers on the graphics card, so showing or changing a layer is instant on big canvases. \
                       Uses the processor when the card cannot";
            let on = self.opts.gpu_drawing;
            if crate::theme::menu_item_icon(ui, if on { "check" } else { "display" }, crate::theme::INFO, "GPU drawing")
                .on_hover_text(tip)
                .clicked()
            {
                self.opts.gpu_drawing = !on;
            }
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
                let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(s, s), Sense::click(), "Colour swatch");
                // Swatches never show the background picture (docs/design.md); only the swatch is backed.
                if let Some(fill) = crate::wallpaper::solid_fill(crate::wallpaper::Solid::Swatches) {
                    ui.painter().rect_filled(r, 2.0, fill);
                }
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
}
