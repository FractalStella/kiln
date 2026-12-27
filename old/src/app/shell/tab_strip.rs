use super::*;

/// Menus from the top bar: the main menu, and the wider File submenu (every row is this wide, so the whole row is
/// the click target).
const MENU_W: f32 = 170.0;

/// The room the module tabs keep on the left: the Kiln tab with its margins, then each open module tab when there
/// is room (`TAB_WANTED`), or at least the other modules' folded tab (`OTHER_TABS_LEAST`).
const KILN_TAB_ROOM: f32 = 100.0;
const TAB_WANTED: f32 = 78.0;
const OTHER_TABS_LEAST: f32 = 62.0;

/// The menu button (File, Edit and the module's menus) after the Kiln tab: its width, and the room it takes with its gap.
const MENU_BTN_W: f32 = theme::size::HEADER;
const MENU_ROOM: f32 = MENU_BTN_W + 4.0;

/// The least width of the Edit menu, so its rows are easy to hit.
const EDIT_W: f32 = 220.0;

/// The size of a module's icon on its tab (`hearth::mark`).
const TAB_MARK: f32 = 0.45;

/// The unsaved mark on a tab: its radius, and how far its middle stands after the name.
const UNSAVED_R: f32 = 3.0;
const UNSAVED_AFTER: f32 = 8.0;

/// The project drop-down after the tabs: the most letters of a name, and what the button takes beside its text.
const PROJECT_LETTERS: usize = 16;
const PROJECT_EXTRA: f32 = 34.0;

impl Shell {
    pub(super) fn tab_strip(&mut self, ui: &mut egui::Ui) {
        let busy = self.unsaved.is_some() || !self.recover.is_empty();
        let (mut go, mut close): (Option<Option<&'static Module>>, Option<&'static str>) = (None, None);
        let (mut pop, mut dock): (Option<&'static Module>, Option<&'static str>) = (None, None);
        let mut newtab: Option<&'static Module> = None;
        let ctx = ui.ctx().clone();
        egui::Panel::top("tabs")
            .exact_size(theme::size::TOP_BAR)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(HEADER))
            .show(ui, |ui| {
                let full = ui.max_rect();
                let p = ui.painter().clone();
                let (top, bot) = (full.top() + 4.0, full.bottom() - 4.0);
                let font = egui::FontId::new(crate::theme::text::BODY, theme::semibold());
                let module = self.module;
                // A module with file tabs has one tab here, whichever of its files shows.
                let shown_here = module.map(|m| self.front_of(m));
                let right = ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_max(egui::pos2(full.left() + 200.0, top), egui::pos2(full.right() - 10.0, bot)))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    |ui| {
                        self.bar_right(ui, full.width(), busy);
                    },
                );
                // The right side is laid out first and measured: its width changes with icons, language and text size, so never guess it.
                let right_w = full.right() - right.response.rect.left();
                let idx: Vec<usize> = module.map(|m| self.tabs_of(m)).unwrap_or_default();
                let seg_font = egui::FontId::new(crate::theme::text::BODY, theme::semibold());
                let titles: Vec<String> = idx.iter().map(|i| tab_title(self.tabs[*i].id()).to_string()).collect();
                let width_of = |ts: &[String]| {
                    ts.iter().map(|t| p.layout_no_wrap(t.clone(), seg_font.clone(), theme::TEXT).size().x + 22.0).sum::<f32>() + 4.0
                };
                let own_tab = module
                    .map_or(0.0, |m| p.layout_no_wrap(self.title_of(m).to_string(), font.clone(), theme::TEXT).size().x + TAB_ACTIVE_EXTRA);
                let fronts: Vec<&'static Module> = self.open.iter().copied().filter(|m| self.front_of(*m).id == m.id).collect();
                let project = self.ws.active().map(|p| project_words(&p.about.name, full.width()));
                let project_w =
                    project.as_ref().map_or(0.0, |t| p.layout_no_wrap(t.clone(), seg_font.clone(), theme::TEXT).size().x + PROJECT_EXTRA);
                let least = KILN_TAB_ROOM + MENU_ROOM + project_w + own_tab + if fronts.len() > 1 { OTHER_TABS_LEAST } else { 0.0 };
                let wanted: f32 = KILN_TAB_ROOM + MENU_ROOM + project_w + TAB_WANTED * fronts.len().clamp(1, 3) as f32;
                let reserve: f32 =
                    if (full.right() - right_w - 12.0) - (full.left() + wanted) >= width_of(&titles) { wanted } else { wanted.min(least) };
                let room: f32 = ((full.right() - right_w - 12.0) - (full.left() + reserve)).max(60.0);
                let folded = idx.len() > 1 && width_of(&titles) > room;
                let picked = idx.iter().position(|i| *i == self.cur).unwrap_or(0);
                let seg_w: f32 = if folded {
                    (p.layout_no_wrap(titles.get(picked).cloned().unwrap_or_default(), seg_font.clone(), theme::TEXT).size().x + 46.0)
                        .min(room)
                } else {
                    width_of(&titles)
                };
                let seg_w = seg_w.min(((full.right() - right_w - 12.0) - (full.left() + reserve)).max(24.0));
                let seg = (idx.len() > 1).then(|| {
                    let lo = full.left() + reserve + seg_w * 0.5;
                    // The right side wins when there is too little room: the picker may crowd the tabs but never runs under the right group.
                    let hi = full.right() - right_w - 12.0 - seg_w * 0.5;
                    let cx = full.center().x.clamp(lo, hi.max(lo)).min(hi);
                    egui::Rect::from_center_size(egui::pos2(cx, full.center().y), vec2(seg_w, theme::size::HEADER))
                });
                let middle = if seg.is_none() && module.is_some() && self.tabs[self.cur].loaded() {
                    self.tab_middle(ui, full, full.left() + least, full.right() - right_w - 12.0)
                } else {
                    None
                };
                let tabs_end = seg.or(middle).map_or(full.right() - right_w, |r| r.left() - 14.0) - project_w;
                let mut x = full.left() + 8.0;
                let wall = egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + 84.0, bot));
                x = wall.right() + 4.0;
                let r = crate::theme::kit::name(
                    ui,
                    ui.interact(wall, ui.scope_id().with("tab_wall"), egui::Sense::click()),
                    "Home: your modules and recent files",
                );
                let on = module.is_none();
                tab_shape(&p, wall, on, r.hovered());
                theme::kiln_mark(&p, egui::pos2(wall.left() + 20.0, wall.center().y), 0.5, 0.0);
                p.text(
                    egui::pos2(wall.left() + 36.0, wall.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Kiln",
                    font.clone(),
                    if on { theme::TEXT } else { theme::TEXT_SECONDARY },
                );
                if r.on_hover_text("Home: your modules and recent files (Alt+Left)").clicked() && !busy {
                    go = Some(None);
                }
                let menu_r =
                    egui::Rect::from_center_size(egui::pos2(x + MENU_BTN_W * 0.5, full.center().y), vec2(MENU_BTN_W, theme::size::HEADER));
                x = menu_r.right() + 4.0;
                self.main_menu(ui, menu_r, &ctx, busy);
                let mut ops: Vec<tab_groups::TabOp> = vec![];
                let mut spots: Vec<(String, egui::Rect)> = vec![];
                let mut chips: Vec<(usize, egui::Rect)> = vec![];
                let groups = self.prefs.tab_groups.clone();
                let hidden = |m: &Module| {
                    tab_groups::group_of(&groups, m.id).is_some_and(|k| groups[k].collapsed) && shown_here.is_none_or(|c| c.id != m.id)
                };
                let chip_text = |k: usize| {
                    let g = &groups[k];
                    let n = if g.name.is_empty() { String::new() } else { g.name.clone() };
                    if g.collapsed { format!("{n} {}", g.members.len()).trim().to_string() } else { n }
                };
                let chip_w = |k: usize| (p.layout_no_wrap(chip_text(k), seg_font.clone(), theme::TEXT).size().x + 16.0).max(16.0);
                let listed: Vec<&'static Module> = fronts.iter().copied().filter(|m| !hidden(m)).collect();
                let chips_room: f32 = (0..groups.len())
                    .filter(|k| self.open.iter().any(|m| groups[*k].members.iter().any(|x| x == m.id)))
                    .map(|k| chip_w(k) + 4.0)
                    .sum();
                let widths: Vec<f32> = listed
                    .iter()
                    .map(|m| {
                        let text = p.layout_no_wrap(self.title_of(*m).to_string(), font.clone(), theme::TEXT).size().x;
                        let extra = if shown_here.is_some_and(|c| c.id == m.id) || self.popped.iter().any(|o| o.m.id == m.id) {
                            TAB_ACTIVE_EXTRA
                        } else {
                            TAB_IDLE_EXTRA
                        };
                        text + extra
                    })
                    .collect();
                let current = shown_here.and_then(|c| listed.iter().position(|o| o.id == c.id));
                let shown = tabs_that_fit(&widths, current, tabs_end - x - chips_room, 58.0);
                let visible: Vec<&'static Module> = shown.iter().map(|i| listed[*i]).collect();
                let spilled: Vec<&'static Module> =
                    listed.iter().enumerate().filter(|(i, _)| !shown.contains(i)).map(|(_, m)| *m).collect();
                let end = if spilled.is_empty() { tabs_end } else { tabs_end - 58.0 };
                let clip = p.with_clip_rect(egui::Rect::from_min_max(full.min, egui::pos2(tabs_end, full.max.y)));
                let mut chipped: Vec<usize> = vec![];
                let strip: Vec<&'static Module> = fronts
                    .iter()
                    .copied()
                    .filter(|m| {
                        visible.iter().any(|v| v.id == m.id)
                            || (hidden(m) && tab_groups::group_of(&groups, m.id).is_some_and(|k| groups[k].members.first().is_some()))
                    })
                    .collect();
                for m in strip {
                    if let Some(k) = tab_groups::group_of(&groups, m.id)
                        && !chipped.contains(&k)
                    {
                        chipped.push(k);
                        let w = chip_w(k);
                        let cr = egui::Rect::from_min_size(egui::pos2(x, top + 6.0), vec2(w, bot - top - 12.0));
                        if cr.right() <= tabs_end {
                            let tint = crate::workspace::rgb(crate::workspace::COLOURS[groups[k].colour as usize % 8]);
                            let chip = crate::theme::kit::name(
                                ui,
                                ui.interact(cr, ui.scope_id().with(("tab_group", k)), egui::Sense::click()),
                                "Tab group",
                            )
                            .on_hover_text(if groups[k].collapsed {
                                "Show this group's tabs. Right-click to rename"
                            } else {
                                "Fold this group away. Right-click to rename"
                            });
                            clip.rect_filled(cr, 5.0, tint.gamma_multiply(if chip.hovered() { 0.55 } else { 0.38 }));
                            clip.rect_stroke(cr, 5.0, egui::Stroke::new(1.0, tint), egui::StrokeKind::Inside);
                            clip.text(cr.center(), egui::Align2::CENTER_CENTER, chip_text(k), seg_font.clone(), theme::TEXT);
                            chip.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tab group {}", groups[k].name))
                            });
                            if chip.clicked() {
                                ops.push(tab_groups::TabOp::Toggle(k));
                            }
                            crate::ui::menu::right_click(&chip, |ui| {
                                ui.set_min_width(190.0);
                                let mut name = groups[k].name.clone();
                                if ui
                                    .add(
                                        crate::theme::kit::TextEdit::singleline(&mut name)
                                            .id(egui::Id::unique(("tab_group_name", k)))
                                            .hint_text("Name this group")
                                            .desired_width(180.0),
                                    )
                                    .changed()
                                {
                                    ops.push(tab_groups::TabOp::Rename(k, name));
                                }
                                ui.horizontal(|ui| {
                                    for (c, col) in crate::workspace::COLOURS.iter().enumerate() {
                                        let (r, resp) =
                                            crate::theme::kit::hand_drawn(ui, vec2(18.0, 18.0), egui::Sense::click(), "Group colour");
                                        ui.painter().circle_filled(r.center(), 7.0, crate::workspace::rgb(*col));
                                        if groups[k].colour as usize == c {
                                            ui.painter().circle_stroke(r.center(), 8.5, egui::Stroke::new(1.5, theme::TEXT));
                                        }
                                        if resp.clicked() {
                                            ops.push(tab_groups::TabOp::Colour(k, c as u8));
                                        }
                                    }
                                });
                                ui.separator();
                                if crate::ui::menu::item(ui, "ungroup", "Ungroup").clicked() {
                                    ops.push(tab_groups::TabOp::Ungroup(k));
                                    ui.close();
                                }
                                if crate::ui::menu::item(ui, "close", "Close group").clicked() {
                                    ops.push(tab_groups::TabOp::CloseGroup(k));
                                    ui.close();
                                }
                            });
                            chips.push((k, cr));
                            x += w + 4.0;
                        }
                    }
                    if hidden(m) {
                        continue;
                    }
                    let on = shown_here.is_some_and(|c| c.id == m.id);
                    let title = self.title_of(m);
                    let extra = if on || self.popped.iter().any(|o| o.m.id == m.id) { TAB_ACTIVE_EXTRA } else { TAB_IDLE_EXTRA };
                    let natural = clip.layout_no_wrap(title.to_string(), font.clone(), theme::TEXT).size().x;
                    let w = (natural + extra).min((end - x).max(extra + 24.0));
                    let name =
                        if w + 0.5 < natural + extra { theme::elide(&clip, title, &font, w - extra, false) } else { title.to_string() };
                    let g = clip.layout_no_wrap(name, font.clone(), theme::TEXT);
                    let r = egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + w, bot));
                    x += w + 4.0;
                    if r.left() > tabs_end {
                        break;
                    }
                    let resp = ui.interact(r, ui.scope_id().with(("tab", m.id)), egui::Sense::click_and_drag());
                    let glaze = hearth::glaze(m.id);
                    spots.push((m.id.to_string(), r));
                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        self.tab_drag = Some(m.id);
                    }
                    tab_shape(&clip, r, on, resp.hovered());
                    if let Some(k) = tab_groups::group_of(&groups, m.id) {
                        clip.rect_filled(
                            egui::Rect::from_min_max(egui::pos2(r.left() + 4.0, r.bottom() - 2.5), egui::pos2(r.right() - 4.0, r.bottom())),
                            1.0,
                            crate::workspace::rgb(crate::workspace::COLOURS[groups[k].colour as usize % 8]),
                        );
                    }
                    hearth::mark(&clip, m.id, egui::pos2(r.left() + 18.0, r.center().y), TAB_MARK, glaze);
                    let name_end = r.left() + 33.0 + g.size().x;
                    clip.galley(
                        egui::pos2(r.left() + 33.0, r.center().y - g.size().y * 0.5),
                        g,
                        if on { theme::TEXT } else { theme::TEXT_SECONDARY },
                    );
                    let popped = self.popped.iter().find(|p| p.m.id == m.id).map(|p| p.dirty_shown);
                    let unsaved = popped.unwrap_or_else(|| self.shows_unsaved(m));
                    let pr = if on || popped.is_some() {
                        egui::Rect::from_center_size(egui::pos2(r.right() - 34.0, r.center().y), vec2(18.0, 18.0))
                    } else {
                        egui::Rect::NOTHING
                    };
                    let pb = crate::theme::kit::name(
                        ui,
                        ui.interact(pr, ui.scope_id().with(("tab_pop", m.id)), egui::Sense::click()),
                        "Pop out",
                    )
                    .on_hover_text(if popped.is_some() {
                        "In its own window: click to bring it forward"
                    } else {
                        "Pop out to its own window (Ctrl+Shift+P)"
                    });
                    if pb.hovered() {
                        clip.rect_filled(pr, 5.0, crate::theme::a(crate::theme::TEXT, 22));
                    }
                    if popped.is_some() || (on && (pb.hovered() || resp.hovered())) {
                        pop_glyph(
                            &clip,
                            pr.center(),
                            if popped.is_some() {
                                glaze
                            } else if pb.hovered() {
                                theme::TEXT
                            } else {
                                theme::TEXT_MUTED
                            },
                        );
                    }
                    if pb.clicked() && !busy {
                        pop = Some(m);
                    }
                    let xr = egui::Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), vec2(18.0, 18.0));
                    let xb =
                        crate::theme::kit::name(ui, ui.interact(xr, ui.scope_id().with(("tab_x", m.id)), egui::Sense::click()), "Close")
                            .on_hover_text("Close (Ctrl+W)");
                    if xb.hovered() {
                        clip.rect_filled(xr, 5.0, crate::theme::a(crate::theme::TEXT, 22));
                    }
                    // The one unsaved mark of the main window: beside the name, so the cross stays a cross.
                    if unsaved {
                        clip.circle_filled(egui::pos2(name_end + UNSAVED_AFTER, r.center().y), UNSAVED_R, theme::ACCENT);
                    }
                    if on || resp.hovered() || xb.hovered() {
                        let c = xr.center();
                        let col = if xb.hovered() { theme::TEXT } else { theme::TEXT_MUTED };
                        for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                            clip.line_segment([c - d, c + d], egui::Stroke::new(1.4, col));
                        }
                    }
                    let resp = resp.on_hover_text(m.blurb);
                    let at = fronts.iter().position(|o| o.id == m.id).unwrap_or(0);
                    let tabs = fronts.len();
                    crate::ui::menu::right_click_under(&resp, |ui| {
                        if popped.is_some() {
                            if crate::ui::menu::item(ui, "open", "Focus window").clicked() {
                                pop = Some(m);
                                ui.close();
                            }
                            if crate::ui::menu::item(ui, "docks", "Dock back").clicked() {
                                dock = Some(m.id);
                                ui.close();
                            }
                        } else if crate::ui::menu::item(ui, "pop_out", "Pop out to window  Ctrl+Shift+P").clicked() {
                            pop = Some(m);
                            ui.close();
                        }
                        if suite::multi(m.id)
                            && crate::ui::menu::item(
                                ui,
                                "plus",
                                &format!("New {} tab", suite::module(suite::base_id(m.id)).map_or(m.title, |b| b.title)),
                            )
                            .on_hover_text("Another tab of this module, to work on two files at once")
                            .clicked()
                        {
                            newtab = Some(m);
                            ui.close();
                        }
                        ui.separator();
                        let mine = tab_groups::group_of(&groups, m.id);
                        let alone = mine.is_some_and(|k| groups[k].members.len() == 1);
                        if crate::ui::menu::item_if(ui, !alone, "plus", "New tab group")
                            .on_hover_text("A coloured label that holds tabs together and folds them away")
                            .on_disabled_hover_text("This tab has a group to itself")
                            .clicked()
                        {
                            ops.push(tab_groups::TabOp::NewGroup(m.id.to_string()));
                            ui.close();
                        }
                        if groups.iter().enumerate().any(|(k, _)| mine != Some(k)) {
                            crate::ui::menu::sub(ui, "plus", "Add to tab group", |ui| {
                                for (k, g) in groups.iter().enumerate() {
                                    if mine == Some(k) {
                                        continue;
                                    }
                                    let label = if g.name.is_empty() {
                                        g.members
                                            .iter()
                                            .filter_map(|x| suite::module(x))
                                            .map(|x| x.title)
                                            .take(2)
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    } else {
                                        g.name.clone()
                                    };
                                    if crate::ui::menu::thing(
                                        ui,
                                        "group",
                                        crate::workspace::rgb(crate::workspace::COLOURS[g.colour as usize % 8]),
                                        &label,
                                    )
                                    .clicked()
                                    {
                                        ops.push(tab_groups::TabOp::JoinGroup(m.id.to_string(), k));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        if mine.is_some() && crate::ui::menu::item(ui, "minus", "Remove from tab group").clicked() {
                            ops.push(tab_groups::TabOp::Leave(m.id.to_string()));
                            ui.close();
                        }
                        ui.separator();
                        if crate::ui::menu::item(ui, "close", "Close  Ctrl+W").clicked() {
                            close = Some(m.id);
                            ui.close();
                        }
                        if crate::ui::menu::item_if(ui, tabs > 1, "close", "Close other tabs")
                            .on_disabled_hover_text("This is the only tab")
                            .clicked()
                        {
                            ops.push(tab_groups::TabOp::CloseOthers(m.id.to_string()));
                            ui.close();
                        }
                        if crate::ui::menu::item_if(ui, at + 1 < tabs, "close", "Close tabs to the right")
                            .on_disabled_hover_text("There is no tab to the right")
                            .clicked()
                        {
                            ops.push(tab_groups::TabOp::CloseRight(m.id.to_string()));
                            ui.close();
                        }
                    });
                    if xb.clicked() || resp.middle_clicked() {
                        close = Some(m.id);
                    } else if resp.clicked() && !busy {
                        go = Some(Some(m));
                    }
                }
                if let Some(dragged) = self.tab_drag {
                    if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                        let onto = chips.iter().find(|c| c.1.expand(2.0).contains(at)).map(|c| c.0);
                        let before = spots.iter().find(|s| at.x < s.1.center().x).map(|s| s.0.clone());
                        let mark = match (onto, &before) {
                            (Some(_), _) => None,
                            (None, Some(b)) => spots.iter().find(|s| &s.0 == b).map(|s| s.1.left() - 2.0),
                            (None, None) => spots.last().map(|s| s.1.right() + 2.0),
                        };
                        if let Some(mx) = mark {
                            p.line_segment([egui::pos2(mx, top), egui::pos2(mx, bot)], egui::Stroke::new(2.5, theme::ACCENT));
                        }
                        if let Some((_, cr)) = onto.and_then(|k| chips.iter().find(|c| c.0 == k)) {
                            p.rect_stroke(cr.expand(2.0), 6.0, egui::Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Outside);
                        }
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        if ui.input(|i| i.pointer.any_released()) {
                            ops.push(tab_groups::TabOp::Drop { tab: dragged.to_string(), before, onto_group: onto });
                            self.tab_drag = None;
                        }
                    }
                    if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                        self.tab_drag = None;
                    }
                }
                for op in ops {
                    let mut order: Vec<String> = fronts.iter().map(|m| m.id.to_string()).collect();
                    let closing = tab_groups::apply(&mut order, &mut self.prefs.tab_groups, &op);
                    let place: HashMap<&'static str, usize> = self
                        .open
                        .iter()
                        .map(|m| (m.id, order.iter().position(|o| o == self.front_of(*m).id).unwrap_or(usize::MAX)))
                        .collect();
                    self.open.sort_by_key(|m| place.get(m.id).copied().unwrap_or(usize::MAX));
                    for m in fronts.iter().filter(|m| closing.iter().any(|id| id == m.id)) {
                        self.tab_closing.extend(self.files_of(*m).iter().map(|o| o.id));
                    }
                }
                if !spilled.is_empty() {
                    let at = x.min(tabs_end - 52.0);
                    x = at + 56.0;
                    let more = egui::Rect::from_center_size(egui::pos2(at + 26.0, (top + bot) / 2.0), vec2(52.0, theme::size::CONTROL));
                    let dirty = spilled.iter().any(|m| self.shows_unsaved(*m));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(more), |ui| {
                        let more = egui::RichText::new(format!("+{}{}", spilled.len(), if dirty { " •" } else { "" }));
                        crate::theme::kit::menu_button(ui, if dirty { more.color(theme::ACCENT) } else { more }, |ui| {
                            ui.set_min_width(190.0);
                            for m in &spilled {
                                let mark = if self.shows_unsaved(*m) { "  •" } else { "" };
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            crate::theme::kit::Button::new(format!("{}{mark}", self.title_of(*m)))
                                                .wrap_mode(egui::TextWrapMode::Extend)
                                                .wide(150.0),
                                        )
                                        .on_hover_text(m.blurb)
                                        .clicked()
                                        && !busy
                                    {
                                        go = Some(Some(*m));
                                        ui.close();
                                    }
                                    if theme::icon_btn(ui, "close", "").on_hover_text("Close").clicked() {
                                        close = Some(m.id);
                                        ui.close();
                                    }
                                });
                            }
                        })
                        .response
                        .on_hover_text("More open modules");
                    });
                }
                if let Some(text) = project {
                    let place = egui::Rect::from_min_size(
                        egui::pos2(x.min(tabs_end) + 4.0, full.center().y - theme::size::HEADER * 0.5),
                        vec2(project_w - 4.0, theme::size::HEADER),
                    );
                    self.project_menu(ui, place, text, &ctx);
                }
                if let Some(sr) = seg {
                    let mut cur = self.cur;
                    let items: Vec<(usize, &str, &str)> =
                        idx.iter().zip(titles.iter()).map(|(i, t)| (*i, t.as_str(), tab_blurb(self.tabs[*i].id()))).collect();
                    let centred = egui::Layout::left_to_right(egui::Align::Center);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(sr).layout(centred), |ui| {
                        if folded {
                            crate::theme::kit::menu_button(
                                ui,
                                (egui::RichText::new(titles[picked].as_str()).font(seg_font.clone()), crate::theme::kit::arrow()),
                                |ui| {
                                    ui.set_min_width(MENU_W);
                                    for (i, title, tip) in &items {
                                        if crate::ui::menu::choice(ui, *i == cur, &title).on_hover_text(*tip).clicked() {
                                            cur = *i;
                                            ui.close();
                                        }
                                    }
                                },
                            )
                            .response
                            .on_hover_text("The other parts of this module");
                            if cur != self.cur {
                                self.cur = cur;
                            }
                        } else if theme::segmented(ui, &mut cur, &items) {
                            self.cur = cur;
                        }
                    });
                }
            });
        if let Some(id) = close {
            let files = suite::module(id).map(|m| self.files_of(m)).unwrap_or_default();
            if !busy && files.len() > 1 {
                self.tab_closing.extend(files.iter().map(|o| o.id));
                ui.ctx().request_repaint();
            } else if !busy {
                self.request(Act::CloseTab(id), ui.ctx());
                if self.unsaved_popped() == Some(id) {
                    ui.ctx().send_viewport_cmd_to(pop_vid(id), egui::ViewportCommand::Focus);
                    ui.ctx().request_repaint_of(pop_vid(id));
                }
            }
        } else if !busy && self.unsaved.is_none() && self.dlg.is_none() && !self.tab_closing.is_empty() {
            let id = self.tab_closing.remove(0);
            if self.open.iter().any(|o| o.id == id) {
                self.request(Act::CloseTab(id), ui.ctx());
            }
            ui.ctx().request_repaint();
        }
        if let Some(t) = go {
            self.switch_to(t.map(|m| self.last_file_of(m)));
        }
        if let Some(m) = pop {
            if !busy {
                self.pop_out(self.last_file_of(m), &ctx);
            }
        }
        if let Some(m) = newtab {
            if !busy {
                self.new_instance(m);
            }
        }
        if let Some(id) = dock {
            self.dock(id, !busy);
        }
    }

    pub(super) fn file_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, _busy: bool) {
        ui.set_min_width(210.0);
        self.open_rows(ui, ctx);
        ui.separator();
        self.save_row(ui, ctx);
        self.file_rows(ui, ctx);
    }

    /// The project you are working in, after the tabs: what the tabs belong to.
    fn project_menu(&mut self, ui: &mut egui::Ui, place: egui::Rect, text: String, ctx: &egui::Context) {
        let Some(p) = self.ws.active().cloned() else { return };
        let mut ask = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            let text = egui::RichText::new(text).color(crate::workspace::rgb(p.colour));
            crate::theme::kit::menu_button(ui, (text, crate::theme::kit::arrow()), |ui| ask = crate::workspace::menu(ui, &self.ws))
                .response
                .on_hover_text(format!("{}: the project you are working in", p.about.name));
        });
        if let Some(a) = ask {
            self.project_ask(a, ctx);
        }
    }

    /// Edit, in the ☰ of every module that has steps to undo: Undo and Redo first, then the tab's own rows.
    pub(super) fn edit_menu(&mut self, ui: &mut egui::Ui, m: &Module, ctx: &egui::Context, busy: bool) {
        let cur = self.cur;
        if !has_undo_buttons(m.id) || !self.tabs[cur].loaded() {
            return;
        }
        crate::ui::menu::sub(ui, "edit", "Edit", |ui| {
            ui.set_min_width(EDIT_W);
            crate::theme::enabled_group(ui, !busy, BUSY, |ui| self.undo_rows(ui, ctx));
            let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
            self.tabs[cur].edit_items(ui, &mut cx);
        });
    }

    fn undo_rows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        for redo in [false, true] {
            let next = self.tabs[self.cur].undo_next(redo);
            let (icon, keys) = top_bar::undo_look(redo);
            let row = crate::ui::menu::item_if(ui, next != UndoNext::Nothing, icon, &format!("{}  {keys}", next.label(redo)));
            if row.on_disabled_hover_text("There is no step").clicked() {
                self.undo_redo(ctx, redo);
                ui.close();
            }
        }
    }

    /// New, open and recent: whole files of the module.
    fn open_rows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let m = self.module;
        // A module whose Ctrl+N makes one of its own documents (a canvas) keeps the keys on that row.
        let own_new = m.is_some() && self.tabs.get(self.cur).is_some_and(|t| t.claims_new_key());
        if file_row(ui, "plus", &format!("New {}", m.map_or("project", |m| self.title_of(m))), if own_new { "" } else { "Ctrl+N" }) {
            self.request(Act::New, ctx);
            ui.close();
        }
        if file_row(ui, "open", "Open…", "Ctrl+O") {
            match self.tabs.get_mut(self.cur).filter(|t| m.is_some() && t.claims_open_key()) {
                // Forge's own Open: a scene of this game.
                Some(tab) => tab.run_command("key:open_scene"),
                None => self.open_dialog(ctx),
            }
            ui.close();
        }
        if m.is_some_and(|m| self.example_ids().contains(&suite::base_id(m.id)))
            && crate::ui::menu::item(ui, "open", "Open an example")
                .on_hover_text("A filled-in file that shows what this module can do")
                .clicked()
        {
            self.request(Act::Example, ctx);
            ui.close();
        }
        let recent = m.map(|m| self.recent_here(m.id)).unwrap_or_default();
        crate::theme::enabled_group(ui, !recent.is_empty(), "Nothing opened here yet", |ui| {
            crate::ui::menu::sub(ui, "history", "Open recent", |ui| {
                ui.set_min_width(180.0);
                let mut pick = None;
                for p in &recent {
                    let n = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
                    if crate::ui::menu::item(ui, "", &n).on_hover_text(p.display().to_string()).clicked() {
                        pick = Some(p.clone());
                        ui.close();
                    }
                }
                ui.separator();
                if crate::ui::menu::item(ui, "clear", "Clear list").clicked() {
                    if let Some(m) = m {
                        self.prefs.recent_by.remove(m.id);
                    }
                    ui.close();
                }
                if let Some(p) = pick {
                    self.open_file(p, ctx);
                }
            });
        });
    }

    fn save_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if file_row(ui, "save", "Save", "Ctrl+S") {
            self.save_project(ctx, false);
            ui.close();
        }
    }

    /// Save as, single file and rename: what is done to the file itself.
    fn file_rows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if file_row(ui, "save", "Save as…", "Ctrl+Shift+S") {
            self.save_project(ctx, true);
            ui.close();
        }
        let in_project = self.project_path.as_deref().and_then(crate::project::pack::project_of).is_some();
        let why = if self.project_path.is_none() { "Save it first" } else { "Only for documents inside a project" };
        crate::theme::enabled_group(ui, in_project, why, |ui| {
            if crate::ui::menu::item(ui, "save", "Save as single file…").on_hover_text("A copy with all its pictures inside").clicked() {
                self.save_single_copy(ctx);
                ui.close();
            }
        });
        if crate::theme::enabled_group(ui, self.project_path.is_some(), "Save it first", |ui| {
            crate::ui::menu::item(ui, "rename", "Rename…")
                .on_hover_text("Renames the file itself, and the game files made from it")
                .clicked()
        })
        .inner
        {
            self.begin_rename();
            ui.close();
        }
    }

    /// The menu button after the Kiln tab and its menu: File (Kiln's file entries, then the module's own under its
    /// name, then Kiln's), Edit, then the module's menus (`Tab::menus`) as submenus. One top bar for every module replaces
    /// the shell's File button and each module's own menu bar (owner 2026-12-16: two top bars were confusing). A plain
    /// icon button: it has a colour only while it is open.
    fn main_menu(&mut self, ui: &mut egui::Ui, rect: egui::Rect, ctx: &egui::Context, busy: bool) {
        let module = self.module;
        let resp = ui.interact(rect, ui.scope_id().with("main_menu"), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Module menu"));
        let open = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&resp));
        let state = theme::look::State::of(&resp, open);
        theme::look::choice(ui.painter(), rect, state);
        theme::look::focus_ring(ui, &resp);
        theme::glyph(ui.painter(), "menu", rect.center(), state.tool_ink());
        let tip = match module {
            Some(m) => format!("{} menu", self.title_of(m)),
            None => "File".to_string(),
        };
        let resp = resp.on_hover_text(tip);
        let has_file = module.is_some_and(|m| !m.ext.is_empty());
        let cur = self.cur;
        let tab_ready = module.is_some() && self.tabs[cur].loaded();
        crate::ui::menu::of(&resp).stays_open().show(|ui| {
            ui.set_min_width(MENU_W);
            crate::ui::menu::sub(ui, "folder", "File", |ui| {
                ui.set_width(theme::MENU_SECTION_MAX_W);
                match module.filter(|_| tab_ready && self.tabs[cur].has_file_items()) {
                    // The module has documents of its own (canvases): one New, one Open and one Rename, all about them.
                    // The file that holds them is one row further.
                    Some(m) => {
                        let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
                        self.tabs[cur].file_items(ui, &mut cx);
                        ui.separator();
                        crate::theme::enabled_group(ui, !busy, BUSY, |ui| {
                            self.save_row(ui, ctx);
                            crate::ui::menu::sub(ui, "folder", &format!("{} file", self.title_of(m)), |ui| {
                                self.open_rows(ui, ctx);
                                ui.separator();
                                self.file_rows(ui, ctx);
                            });
                        });
                        ui.separator();
                    }
                    None if has_file => {
                        crate::theme::enabled_group(ui, !busy, BUSY, |ui| self.file_menu(ui, ctx, busy));
                        ui.separator();
                    }
                    None => {}
                }
                self.app_items(ui);
            });
            if let Some(m) = module {
                self.edit_menu(ui, m, ctx, busy);
            }
            if tab_ready {
                let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
                self.tabs[cur].menus(ui, &mut cx);
            }
        });
    }

    /// The File entries about Kiln itself, at the end of File in every module.
    fn app_items(&mut self, ui: &mut egui::Ui) {
        if crate::ui::menu::item(ui, "help", "Help  F1").clicked() {
            self.help = Some(Default::default());
            ui.close();
        }
    }
}

/// Why the rows of File and Edit are off while a job runs.
const BUSY: &str = "Kiln is busy. Wait a moment";

/// What the project drop-down says: a dot in the project's colour and its name, cut when it is long. A narrow window
/// keeps the dot; the name is in the tooltip.
fn project_words(name: &str, window: f32) -> String {
    if window < theme::size::LAPTOP { "●".to_string() } else { format!("● {}", name.chars().take(PROJECT_LETTERS).collect::<String>()) }
}

/// A row of the File menu with its keys. Returns true when it was picked.
fn file_row(ui: &mut egui::Ui, icon: &str, label: &str, keys: &str) -> bool {
    crate::ui::menu::item(ui, icon, format!("{label}  {keys}").trim_end()).clicked()
}

impl Shell {
    /// Draws the open tab's `Tab::bar_middle` in the centre of the top bar, between `lo` and `hi`. Returns where it is,
    /// or None when the tab has nothing there. As with the tab picker, the right side wins when room is short.
    fn tab_middle(&mut self, ui: &mut egui::Ui, full: egui::Rect, lo: f32, hi: f32) -> Option<egui::Rect> {
        let key = egui::Id::unique("top_bar_middle_width");
        let last: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
        let left = (full.center().x - last * 0.5).max(lo).min(hi - last);
        let room = egui::Rect::from_min_max(egui::pos2(left, full.top()), egui::pos2(hi.max(left), full.bottom()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = theme::size::GAP_S;
        let cur = self.cur;
        let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
        self.tabs[cur].bar_middle(&mut child, &mut cx);
        let drawn = child.min_rect();
        let width = drawn.width();
        if (width - last).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(key, width));
            crate::ui::pointer::discard_pass(ui.ctx(), "the middle of the top bar was measured");
        }
        (width > 0.0).then_some(drawn)
    }
}
