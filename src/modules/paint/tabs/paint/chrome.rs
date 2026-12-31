//! Paint's tool column, document picker, gallery, top bar and palettes.
use super::*;

const TOOL_COLUMN_ID: &str = "paint_tools";

/// A tool button being dragged (card 226): the tool, and whether its whole group goes (Shift held as the drag began).
#[derive(Clone, Copy)]
struct ToolDrag {
    tool: Tool,
    whole: bool,
}

/// What a tool drag does if it drops at `at` over `target`: the edge it lands on, the rect that edge belongs to (the
/// target's button, or its group's for a group drag) and whether it lands after the target. `None` where the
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
        if order[g].contains(&d.tool) {
            return None;
        }
        if columns == 1 {
            let r = rects[g].iter().fold(egui::Rect::NOTHING, |u, r| u.union(*r));
            let after = at.y > r.center().y;
            return Some((if after { DropEdge::Below } else { DropEdge::Above }, r, after));
        }
        // Several columns run groups on, row after row, so a group has no box of its own: the line goes before its
        // first button or after its last, whichever is nearer in reading order.
        let half_buttons = 2 * i + usize::from(at.x > rects[g][i].center().x);
        let after = half_buttons >= rects[g].len();
        return Some(if after { (DropEdge::Right, *rects[g].last()?, true) } else { (DropEdge::Left, *rects[g].first()?, false) });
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
        // Tools only: the colours are in the Colour dock, so the rail has the whole height and stays one column longer.
        let zone = ui.available_rect_before_wrap();
        let me = std::cell::RefCell::new(&mut *self);
        crate::theme::rail(
            ui,
            "paint_tools",
            0.0,
            |ui, columns| {
                let order = me.borrow().docks.tool_order.clone();
                // Each button's rect by group, and the drag hovering or dropped on a button, settled after the loop
                // because a group drag's line spans the target's whole group.
                let mut rects: Vec<Vec<egui::Rect>> = Vec::new();
                let mut over: Option<(ToolDrag, Tool, bool)> = None;
                let mut n = 0;
                for (g, group) in order.iter().enumerate() {
                    // Several columns run on without a break, so no group leaves holes in its last row.
                    if g > 0 && columns == 1 {
                        ui.add_space(crate::theme::size::GAP_S);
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
                            crate::theme::TOOL,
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
                        crate::ui::menu::right_click(&resp, |ui| {
                            if crate::ui::menu::item(ui, "plus", "Add to Quick access").clicked() {
                                me.borrow_mut().quick_add(super::quick::Entry::Tool(spec.action.id.to_string()));
                                ui.close();
                            }
                            if crate::theme::enabled_group(ui, group.len() > 1, "This tool has a group of its own already", |ui| {
                                crate::ui::menu::item(ui, "ungroup", "Move to its own group")
                            })
                            .inner
                            .clicked()
                            {
                                let mut col = order.clone();
                                super::tool_column::split_tool(&mut col, t);
                                let mut p = me.borrow_mut();
                                p.set_tool_order(col);
                                // With several columns, groups run on without a gap, so the words say it happened.
                                p.note(format!("{} is in its own group", t.name()));
                                ui.close();
                            }
                            ui.separator();
                            let (custom, was) = {
                                let p = me.borrow();
                                (p.docks.tool_order != super::tool_column::default_column(), p.docks.tool_order_was.is_some())
                            };
                            if !custom && was {
                                if crate::ui::menu::item(ui, "reset", "Bring back my tool order").clicked() {
                                    let mut p = me.borrow_mut();
                                    if let Some(col) = p.docks.tool_order_was.take() {
                                        p.set_tool_order(col);
                                    }
                                    ui.close();
                                }
                            } else if crate::theme::enabled_group(ui, custom, "The tools are in Kiln's order", |ui| {
                                crate::ui::menu::item(ui, "reset", "Reset the tool order")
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
            |_| {},
        );
        self.pin_drop(ui, zone);
    }

    /// The Docks menu (QA-0125): one row per family of panels to show or hide it, and one to bring them all back.
    pub(super) fn docks_menu(&mut self, ui: &mut egui::Ui) {
        crate::ui::menu::sub(ui, "docks", "Docks", |ui| {
            let ctx = ui.ctx().clone();
            // One row per docks::FAMILIES entry, in its order.
            let rows: [(&str, &str); 6] = [
                ("Colour", "The colour wheel, Palettes and Gradients"),
                ("Brushes", "Every brush: search, categories, favourites"),
                ("Layers", "The layers of this canvas, History, Navigator, Timelapse, Fill layer and Layer effects"),
                ("Game preview", "The picture as the game shows it"),
                ("Quick access", "Sets of the tools, brushes, colours and actions you use most"),
                ("Frames", "The frames of an animation: draw, play and time them"),
            ];
            for (k, (name, tip)) in rows.into_iter().enumerate() {
                let on = docks::family_open(&ctx, k);
                if crate::ui::menu::tick(ui, on, name).on_hover_text(tip).clicked() {
                    docks::set_family(&ctx, k, !on);
                }
            }
            ui.separator();
            if crate::ui::menu::item(ui, "patterns", "Navigator")
                .on_hover_text("The whole picture with the visible part outlined")
                .clicked()
            {
                self.show_panel("navigator");
                ui.close();
            }
            let recording = self.canvases.cur.is_some_and(|id| self.recording(id));
            if crate::ui::menu::item(ui, "record", if recording { "Timelapse (recording)" } else { "Timelapse" })
                .on_hover_text("Record this canvas as you paint, play it back and export it")
                .clicked()
            {
                self.show_panel("timelapse");
                ui.close();
            }
            if crate::ui::menu::item(ui, "eye", "Show all docks").clicked() {
                for k in (0..docks::FAMILIES.len()).filter(|k| *k != docks::FRAMES) {
                    docks::set_family(&ctx, k, true);
                }
                ui.close();
            }
        });
    }
    pub(super) fn new_dialog(&mut self, cx: &TabCtx) {
        let taken = |name: &str| cx.shared.textures.iter().any(|t| t.name == name);
        let name = crate::util::text::free_name(1, |n| format!("canvas_{n}"), taken);
        self.dialog = Some(Dialog::New(Box::new(new_texture::Form::new(name, new_texture::load_memory()))));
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

    /// Runs `f` with the canvas being shown taken out of `docs`, as `ui` does, for the shell's top bar (drawn before
    /// the tab): its menus need the canvas.
    pub(super) fn with_doc(&mut self, f: impl FnOnce(&mut Self, &mut Option<Doc>)) {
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
                crate::theme::enabled_group(ui, free, super::edit_menu::ADJUSTING, |ui| {
                    p.image_menu(ui, d);
                    p.layer_bar_menu(ui, d);
                    p.select_menu(ui, d);
                    p.filter_menu(ui, d);
                });
                p.view_menu(ui, d);
            }
        });
    }

    /// Paint's File entries: new, import, then this canvas's own file actions. Export is in the top bar. The list of canvases is behind
    /// the + of the canvas tabs.
    fn file_entries(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        {
            if crate::ui::menu::item(ui, "plus", "New canvas…  Ctrl+N").on_hover_text("A new blank canvas").clicked() {
                self.new_dialog(cx);
                ui.close();
            }
            if crate::ui::menu::item(ui, "plus", "New canvas from clipboard").on_hover_text("A canvas of the copied picture").clicked() {
                self.canvas_from_clipboard(cx);
                self.park(doc);
                ui.close();
            }
            self.import_menu(ui);
            let Some(d) = doc.as_mut() else { return };
            ui.separator();
            let id = d.id;
            let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
            if crate::ui::menu::item(ui, "rename", "Rename canvas…").clicked() {
                self.dialog = Some(Dialog::Rename { id, name: name.clone() });
                ui.close();
            }
            if crate::suite::reachable("generate")
                && crate::ui::menu::item(ui, "open", "Open in Generate").on_hover_text("Open this canvas in Generate").clicked()
            {
                mailbox::post("generate", "texture", id.to_string());
                request_tab("generate");
                ui.close();
            }
            if crate::suite::reachable("nodes")
                && let Some(g) = self.canvases.anims.get(&id).and_then(|a| a.graph_json())
                && crate::ui::menu::item(ui, "open", "Open animation in Anim nodes")
                    .on_hover_text("Open this canvas's saved animation in Anim nodes")
                    .clicked()
            {
                mailbox::post("nodes", "graph", serde_json::json!({"texture": id, "graph": g}).to_string());
                request_tab("nodes");
                ui.close();
            }
            ui.separator();
            if crate::ui::menu::item(ui, "delete", "Delete canvas…").clicked() {
                self.dialog = Some(Dialog::Delete { id });
                ui.close();
            }
        }
    }

    /// The View menu's own entries after guides and grids: tiling, fit, flip, rotate, board, docks.
    pub(super) fn view_more(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if crate::ui::menu::check(ui, &mut self.opts.tile, "Tile 3×3").on_hover_text(actions::tip(&actions::TILE)).clicked() {
            self.view.fit_pending = true;
        }
        let tip = "Lay every open canvas out side by side as artboards, and draw in any of them";
        if crate::ui::menu::check(ui, &mut self.board.board_on, "Artboards").on_hover_text(tip).clicked() {
            self.view.fit_pending = true;
            self.board.view_set = false;
        }
        ui.separator();
        if crate::ui::menu::item(ui, "fit", &format!("Fit in view   {}", actions::keys(&actions::FIT))).clicked() {
            self.view.fit_pending = true;
            ui.close();
        }
        let flip = format!("Flip view   {}", actions::keys(&actions::FLIP));
        let mut flipped = self.view.flip_view;
        crate::ui::menu::check(ui, &mut flipped, &flip).on_hover_text(FLIP_TIP);
        if flipped != self.view.flip_view {
            self.mirror_view();
        }
        let keys = format!("{} {}", actions::keys(&actions::ROTATE_LEFT), actions::keys(&actions::ROTATE_RIGHT));
        if crate::ui::menu::item(ui, "rotate", &format!("Rotate view   {keys}")).on_hover_text(ROTATE_TIP).clicked() {
            self.rotate_view(ROTATE_STEP);
        }
        if self.view.rot != 0.0 && crate::ui::menu::item(ui, "reset", "Reset rotation").clicked() {
            self.turn_view_to(0.0);
            ui.close();
        }
        ui.separator();
        self.references_menu(ui);
        self.docks_menu(ui);
        // Paint settings had a button in Paint's own menu bar; that bar is gone (one top bar, owner 2026-12-16), so
        // it lives here. The workspaces are at the end of the tool bar.
        if crate::ui::menu::item(ui, "gear", "Paint settings…")
            .on_hover_text("The layout grid, page guides, pen pressure and drawing")
            .clicked()
        {
            self.dialog = Some(Dialog::Settings);
            ui.close();
        }
    }
    /// The Paint settings window: settings of Paint itself rather than of a canvas. Every change is kept at once.
    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui) {
        crate::theme::section(ui, "Layout grid");
        crate::theme::kit::form_row(ui, "Spacing", "", |ui| {
            ui.add(crate::theme::drag_value(&mut self.opts.grid_step).range(2..=1024).suffix(" px"));
        });
        crate::theme::kit::form_row(ui, "Colour", "", |ui| {
            crate::ui::colour::button(ui, &mut self.opts.grid_colour);
        });
        crate::theme::section(ui, "Page guides");
        crate::theme::kit::form_row(ui, "Bleed", "", |ui| {
            ui.add(crate::theme::drag_value(&mut self.opts.bleed_mm).range(0.0..=50.0).speed(0.1).suffix(" mm"))
                .on_hover_text("From the canvas's edge to where the paper is cut");
        });
        crate::theme::kit::form_row(ui, "Safe margin", "", |ui| {
            ui.add(crate::theme::drag_value(&mut self.opts.margin_mm).range(0.0..=50.0).speed(0.1).suffix(" mm"))
                .on_hover_text("From the cut to where words and faces are safe");
        });
        crate::theme::section(ui, "Pen pressure");
        crate::theme::kit::switch(ui, &mut self.pen.pen_pressure, "Pressure", "")
            .on_hover_text("Pressing harder paints bigger or stronger. Off, every stroke is even (on by default)");
        self.pen_curve_page(ui);
        crate::theme::section(ui, "Drawing");
        let tip = "Mix layers on the graphics card, so showing or changing a layer is instant on big canvases. \
                   Uses the processor when the card cannot";
        crate::theme::kit::switch(ui, &mut self.opts.gpu_drawing, "GPU drawing", "").on_hover_text(tip);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/chrome/tests.rs"]
mod tests;
