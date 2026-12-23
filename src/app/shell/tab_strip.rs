use super::*;

/// Menus from the top bar: the main menu, and the wider File submenu and Settings menu (every row is this wide, so
/// the whole row is the click target).
const MENU_W: f32 = 170.0;
const SETTINGS_MENU_WIDTH: f32 = 230.0;

/// From this window width up Help, Settings and your name show their words; under it only their icons
/// (docs/design.md, Top bar).
const LABELS_FROM: f32 = theme::size::LAPTOP;

/// The room the module tabs keep on the left: the Kiln tab with its margins, then each open module tab when there
/// is room (`TAB_WANTED`), or at least the other modules' folded tab (`OTHER_TABS_LEAST`).
const KILN_TAB_ROOM: f32 = 100.0;
const TAB_WANTED: f32 = 78.0;
const OTHER_TABS_LEAST: f32 = 62.0;

/// The menu button's corner and its module-colour fill: stronger while open or hovered.
const MENU_BTN_ROUND: f32 = 7.0;
const MENU_FILL: f32 = 0.32;
const MENU_FILL_HOT: f32 = 0.55;

/// Below this width the idle version chip is left out (the version is in Settings); the right side is too wide to share the bar with the tabs.
const NARROW_BAR: f32 = 700.0;

const SEARCH_W: f32 = 190.0;

/// Below this window width Search keeps only its icon, so a 1366 laptop keeps room for the module tabs.
const SEARCH_ICON_BELOW: f32 = 1440.0;

/// The menu button (File and the module's menus) after the Kiln tab: its width, and the room it takes with its gap.
const MENU_BTN_W: f32 = 34.0;
const MENU_ROOM: f32 = MENU_BTN_W + 4.0;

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
                let has_file = module.is_some_and(|m| !m.ext.is_empty());
                let right = ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_max(egui::pos2(full.left() + 200.0, top), egui::pos2(full.right() - 10.0, bot)))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    |ui| {
                        // One right-aligned group, laid out from the end (topbar mockup B, owner 2026-12-16): the
                        // module's main action right-most, then help, settings, you, redo and undo, Search, the file.
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let cur = self.cur;
                        if module.is_some() && self.tabs[cur].loaded() {
                            let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
                            self.tabs[cur].bar_end(ui, &mut cx);
                            ui.add_space(6.0);
                        }
                        let wide = full.width() >= LABELS_FROM;
                        let help_tip = "Shortcuts and tips (F1)";
                        let help = if wide {
                            theme::icon_text_button(ui, "help", "Help", false, help_tip)
                        } else {
                            theme::icon_btn(ui, "help", help_tip)
                        };
                        if help.clicked() {
                            self.toggle_help();
                        }
                        let mut panel: Option<&'static str> = None;
                        let settings_tip = "Settings: preferences and looks";
                        let settings = if wide {
                            theme::icon_text_button(ui, "gear", "Settings", false, settings_tip)
                        } else {
                            theme::icon_btn(ui, "gear", settings_tip)
                        };
                        crate::ui::menu::of(&settings).show(|ui| {
                            ui.set_min_width(SETTINGS_MENU_WIDTH);
                            for (glyph, label, tip, target) in [
                                ("paint", "Looks and storage", "Wallpapers, looks and what you imported", Some("customize")),
                                ("gear", "Preferences", "Layout, interface size and how Kiln behaves", None),
                            ] {
                                if crate::ui::menu::item(ui, glyph, label).on_hover_text(tip).clicked() {
                                    match target {
                                        Some(t) => panel = Some(t),
                                        None => self.info = Some(Info::Prefs),
                                    }
                                    ui.close();
                                }
                            }
                        });
                        if let Some(m) = panel.and_then(suite::module) {
                            self.switch_to(Some(m));
                        }
                        {
                            // The badge alone, so naming or unnaming yourself moves nothing; your name is in its tooltip.
                            // No name yet shows it in the warning colour.
                            let team = crate::team::load();
                            let (tip, ink) = match team.mine() {
                                Some(me) => (
                                    format!("You are {}. Your commits, cards and work carry this name. Click to see the team", me.name),
                                    egui::Color32::from_rgb(me.colour[0], me.colour[1], me.colour[2]),
                                ),
                                None => (
                                    "Who are you? Pick who you are so your commits, cards and work show your name".to_string(),
                                    theme::WARNING,
                                ),
                            };
                            let (rect, chip) = crate::theme::kit::hand_drawn(
                                ui,
                                vec2(theme::size::HEADER, theme::size::HEADER),
                                egui::Sense::click(),
                                &tip,
                            );
                            if chip.hovered() {
                                ui.painter().rect_filled(rect, 6.0, theme::CONTROL);
                            }
                            let badge = rect.center();
                            ui.painter().circle_filled(badge, 10.0, ink.gamma_multiply(0.28));
                            ui.painter().circle_stroke(badge, 10.0, egui::Stroke::new(1.2, ink));
                            theme::glyph(ui.painter(), "user", badge, ink);
                            chip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Team and you"));
                            let chip = chip.on_hover_text(tip);
                            if chip.clicked()
                                && let Some(m) = suite::module("team")
                            {
                                self.switch_to(Some(m));
                            }
                        }
                        if module.is_some_and(|m| has_undo_buttons(m.id)) {
                            for (redo, glyph, tip) in [(true, "redo", "Redo (Ctrl+Shift+Z)"), (false, "undo", "Undo (Ctrl+Z)")] {
                                let r = theme::icon_btn(ui, glyph, "").on_hover_text(tip);
                                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !busy, if redo { "Redo" } else { "Undo" }));
                                if r.clicked() && !busy {
                                    self.undo_redo(&ctx, redo);
                                }
                            }
                        }
                        ui.add_space(4.0);
                        // A laptop-wide window keeps only the magnifier, so the module tabs keep their room.
                        if search_field(ui, full.width() < SEARCH_ICON_BELOW).clicked() {
                            self.palette = Some(Palette::default());
                        }
                        if module.is_some() {
                            ui.add_space(4.0);
                            if !has_file {
                                ui.label(egui::RichText::new("Saved automatically").small().color(theme::TEXT_MUTED))
                                    .on_hover_text("This module keeps its data in Kiln's data folder; there is no file to save");
                            } else {
                                let name = self
                                    .project_path
                                    .as_ref()
                                    .and_then(|p| p.file_name())
                                    .map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
                                let dirty = self.dirty_shown;
                                let tip = match &self.project_path {
                                    Some(p) => format!(
                                        "{}\n{}",
                                        p.display(),
                                        if dirty { "Unsaved changes. Click to save (Ctrl+S)" } else { "All changes saved" }
                                    ),
                                    None => "Not saved yet. Click to choose where (Ctrl+S)".to_string(),
                                };
                                if dirty {
                                    let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                                    ui.painter().circle_filled(d.center(), 3.5, theme::WARNING);
                                }
                                let shown = theme::elide(
                                    ui.painter(),
                                    &name,
                                    &egui::TextStyle::Button.resolve(ui.style()),
                                    if full.width() < 1250.0 { 76.0 } else { 150.0 },
                                    false,
                                );
                                let r = ui
                                    .add(
                                        crate::theme::kit::Button::new(egui::RichText::new(shown).color(if dirty {
                                            theme::TEXT
                                        } else {
                                            theme::TEXT_SECONDARY
                                        }))
                                        .frame(false)
                                        .min_size(vec2(0.0, theme::size::HEADER)),
                                    )
                                    .on_hover_text(tip);
                                if r.clicked() && !busy {
                                    self.save_project(&ctx, false);
                                }
                            }
                            if let Some(p) = self.ws.active().cloned() {
                                let mut ask = None;
                                crate::theme::kit::menu_button(
                                    ui,
                                    egui::RichText::new(format!("● {}", p.about.name.chars().take(16).collect::<String>()))
                                        .color(crate::workspace::rgb(p.colour)),
                                    |ui| {
                                        ask = crate::workspace::menu(ui, &self.ws);
                                    },
                                )
                                .response
                                .on_hover_text("The project you are working in");
                                if let Some(a) = ask {
                                    self.project_ask(a, &ctx);
                                }
                            }
                            let mut acts = vec![];
                            if self.home.overview.data.git.as_ref().is_some_and(|g| g.behind > 0) || self.home.overview.busy().1 {
                                self.home.overview.update_button(ui, &mut acts);
                            }
                            for a in acts {
                                match a {
                                    crate::overview::Do::Pull => self.home.overview.pull(&ctx),
                                    crate::overview::Do::SignIn => {
                                        crate::github_login::ask(self.home.overview.needs_sign_in.as_deref().unwrap_or(""))
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if self.ws.current.is_some()
                            && let Some(g) = self.home.overview.data.git.as_ref()
                        {
                            let chip = crate::overview::git_chip(g);
                            if theme::icon_count_button(ui, "Git", chip.icon, chip.colour, chip.count, &chip.tip).clicked()
                                && let Some(m) = suite::module("projects")
                            {
                                self.switch_to(Some(m));
                            }
                        }
                        update_ui(ui, full.width() < NARROW_BAR);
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
                let own_tab =
                    module.map_or(0.0, |m| p.layout_no_wrap(m.title.to_string(), font.clone(), theme::TEXT).size().x + TAB_ACTIVE_EXTRA);
                let least = KILN_TAB_ROOM + MENU_ROOM + own_tab + if self.open.len() > 1 { OTHER_TABS_LEAST } else { 0.0 };
                let wanted: f32 = KILN_TAB_ROOM + MENU_ROOM + TAB_WANTED * self.open.len().clamp(1, 3) as f32;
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
                let tabs_end = seg.or(middle).map_or(full.right() - right_w, |r| r.left() - 14.0);
                let mut x = full.left() + 8.0;
                let wall = egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + 84.0, bot));
                x = wall.right() + 4.0;
                let r = crate::theme::kit::name(
                    ui,
                    ui.interact(wall, ui.scope_id().with("tab_wall"), egui::Sense::click()),
                    "Home: your modules and recent files",
                );
                let on = module.is_none();
                tab_shape(&p, wall, on, r.hovered(), theme::ACCENT);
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
                    tab_groups::group_of(&groups, m.id).is_some_and(|k| groups[k].collapsed) && module.is_none_or(|c| c.id != m.id)
                };
                let chip_text = |k: usize| {
                    let g = &groups[k];
                    let n = if g.name.is_empty() { String::new() } else { g.name.clone() };
                    if g.collapsed { format!("{n} {}", g.members.len()).trim().to_string() } else { n }
                };
                let chip_w = |k: usize| (p.layout_no_wrap(chip_text(k), seg_font.clone(), theme::TEXT).size().x + 16.0).max(16.0);
                let listed: Vec<&'static Module> = self.open.iter().copied().filter(|m| !hidden(m)).collect();
                let chips_room: f32 = (0..groups.len())
                    .filter(|k| self.open.iter().any(|m| groups[*k].members.iter().any(|x| x == m.id)))
                    .map(|k| chip_w(k) + 4.0)
                    .sum();
                let widths: Vec<f32> = listed
                    .iter()
                    .map(|m| {
                        let text = p.layout_no_wrap(m.title.to_string(), font.clone(), theme::TEXT).size().x;
                        let extra = if module.is_some_and(|c| c.id == m.id) || self.popped.iter().any(|o| o.m.id == m.id) {
                            TAB_ACTIVE_EXTRA
                        } else {
                            TAB_IDLE_EXTRA
                        };
                        text + extra
                    })
                    .collect();
                let current = module.and_then(|c| listed.iter().position(|o| o.id == c.id));
                let shown = tabs_that_fit(&widths, current, tabs_end - x - chips_room, 58.0);
                let visible: Vec<&'static Module> = shown.iter().map(|i| listed[*i]).collect();
                let spilled: Vec<&'static Module> =
                    listed.iter().enumerate().filter(|(i, _)| !shown.contains(i)).map(|(_, m)| *m).collect();
                let end = if spilled.is_empty() { tabs_end } else { tabs_end - 58.0 };
                let clip = p.with_clip_rect(egui::Rect::from_min_max(full.min, egui::pos2(tabs_end, full.max.y)));
                let mut chipped: Vec<usize> = vec![];
                let strip: Vec<&'static Module> = self
                    .open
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
                    let on = module.is_some_and(|c| c.id == m.id);
                    let extra = if on || self.popped.iter().any(|o| o.m.id == m.id) { TAB_ACTIVE_EXTRA } else { TAB_IDLE_EXTRA };
                    let natural = clip.layout_no_wrap(m.title.to_string(), font.clone(), theme::TEXT).size().x;
                    let w = (natural + extra).min((end - x).max(extra + 24.0));
                    let name =
                        if w + 0.5 < natural + extra { theme::elide(&clip, m.title, &font, w - extra, false) } else { m.title.to_string() };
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
                    tab_shape(&clip, r, on, resp.hovered(), glaze);
                    if let Some(k) = tab_groups::group_of(&groups, m.id) {
                        clip.rect_filled(
                            egui::Rect::from_min_max(egui::pos2(r.left() + 4.0, r.bottom() - 2.5), egui::pos2(r.right() - 4.0, r.bottom())),
                            1.0,
                            crate::workspace::rgb(crate::workspace::COLOURS[groups[k].colour as usize % 8]),
                        );
                    }
                    hearth::glazed_brick(
                        &clip,
                        egui::Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), vec2(15.0, 10.0)),
                        glaze,
                        0.8,
                    );
                    clip.galley(
                        egui::pos2(r.left() + 33.0, r.center().y - g.size().y * 0.5),
                        g,
                        if on { theme::TEXT } else { theme::TEXT_SECONDARY },
                    );
                    let popped = self.popped.iter().find(|p| p.m.id == m.id).map(|p| p.dirty_shown);
                    let unsaved = if let Some(d) = popped {
                        d
                    } else if on {
                        self.dirty_shown
                    } else {
                        self.docs.get(m.id).is_some_and(|d| d.unsaved)
                    };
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
                    if unsaved && !xb.hovered() {
                        clip.circle_filled(xr.center(), 3.5, theme::ACCENT);
                    } else if on || resp.hovered() || xb.hovered() {
                        let c = xr.center();
                        let col = if xb.hovered() { theme::TEXT } else { theme::TEXT_MUTED };
                        for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                            clip.line_segment([c - d, c + d], egui::Stroke::new(1.4, col));
                        }
                    }
                    let resp = resp.on_hover_text(m.blurb);
                    crate::ui::menu::right_click(&resp, |ui| {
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
                        if crate::ui::menu::item(ui, "plus", "Add to new group").clicked() {
                            ops.push(tab_groups::TabOp::NewGroup(m.id.to_string()));
                            ui.close();
                        }
                        let mine = tab_groups::group_of(&groups, m.id);
                        if groups.iter().enumerate().any(|(k, _)| mine != Some(k)) {
                            crate::ui::menu::sub(ui, "plus", "Add to group", |ui| {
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
                        if mine.is_some() && crate::ui::menu::item(ui, "minus", "Remove from group").clicked() {
                            ops.push(tab_groups::TabOp::Leave(m.id.to_string()));
                            ui.close();
                        }
                        ui.separator();
                        if crate::ui::menu::item(ui, "close", "Close  Ctrl+W").clicked() {
                            close = Some(m.id);
                            ui.close();
                        }
                        if crate::ui::menu::item(ui, "close", "Close other tabs").clicked() {
                            ops.push(tab_groups::TabOp::CloseOthers(m.id.to_string()));
                            ui.close();
                        }
                        if crate::ui::menu::item(ui, "close", "Close tabs to the right").clicked() {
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
                    let mut order: Vec<String> = self.open.iter().map(|m| m.id.to_string()).collect();
                    let closing = tab_groups::apply(&mut order, &mut self.prefs.tab_groups, &op);
                    self.open.sort_by_key(|m| order.iter().position(|o| o == m.id).unwrap_or(usize::MAX));
                    for id in closing {
                        if let Some(m) = self.open.iter().find(|o| o.id == id) {
                            self.tab_closing.push(m.id);
                        }
                    }
                }
                if !spilled.is_empty() {
                    let at = x.min(tabs_end - 52.0);
                    let more = egui::Rect::from_min_max(egui::pos2(at, top + 5.0), egui::pos2(at + 52.0, bot - 3.0));
                    let dirty = spilled.iter().any(|m| self.docs.get(m.id).is_some_and(|d| d.unsaved));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(more), |ui| {
                        let more = egui::RichText::new(format!("+{}{}", spilled.len(), if dirty { " •" } else { "" }));
                        crate::theme::kit::menu_button(ui, if dirty { more.color(theme::WARNING) } else { more }, |ui| {
                            ui.set_min_width(190.0);
                            for m in &spilled {
                                let mark = if self.docs.get(m.id).is_some_and(|d| d.unsaved) { "  •" } else { "" };
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            crate::theme::kit::Button::new(format!("{}{mark}", m.title))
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
                if let Some(sr) = seg {
                    let mut cur = self.cur;
                    let items: Vec<(usize, &str, &str)> =
                        idx.iter().zip(titles.iter()).map(|(i, t)| (*i, t.as_str(), tab_blurb(self.tabs[*i].id()))).collect();
                    ui.scope_builder(egui::UiBuilder::new().max_rect(sr), |ui| {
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
            if !busy {
                self.request(Act::CloseTab(id), ui.ctx());
                if self.unsaved_popped() == Some(id) {
                    ui.ctx().send_viewport_cmd_to(pop_vid(id), egui::ViewportCommand::Focus);
                    ui.ctx().request_repaint_of(pop_vid(id));
                }
            }
        } else if !busy && self.unsaved.is_none() && !self.tab_closing.is_empty() {
            let id = self.tab_closing.remove(0);
            if self.open.iter().any(|o| o.id == id) {
                self.request(Act::CloseTab(id), ui.ctx());
            }
            ui.ctx().request_repaint();
        }
        if let Some(t) = go {
            self.switch_to(t);
        }
        if let Some(m) = pop {
            if !busy {
                self.pop_out(m, &ctx);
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
        self.undo_rows(ui, ctx);
        ui.separator();
        self.save_row(ui, ctx);
        self.file_rows(ui, ctx);
    }

    fn undo_rows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if file_row(ui, "undo", "Undo", "Ctrl+Z") {
            self.undo_redo(ctx, false);
            ui.close();
        }
        if file_row(ui, "redo", "Redo", "Ctrl+Shift+Z") {
            self.undo_redo(ctx, true);
            ui.close();
        }
    }

    /// New, open and recent: whole files of the module.
    fn open_rows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let m = self.module;
        // A module whose Ctrl+N makes one of its own documents (a canvas) keeps the keys on that row.
        let own_new = m.is_some() && self.tabs.get(self.cur).is_some_and(|t| t.claims_new_key());
        if file_row(ui, "plus", &format!("New {}", m.map_or("project", |m| m.title)), if own_new { "" } else { "Ctrl+N" }) {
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
    /// name, then Kiln's), then the module's menus (`Tab::menus`) as submenus. One top bar for every module replaces
    /// the shell's File button and each module's own menu bar (owner 2026-12-16: two top bars were confusing). Filled
    /// in the module's colour so it is easy to find.
    fn main_menu(&mut self, ui: &mut egui::Ui, rect: egui::Rect, ctx: &egui::Context, busy: bool) {
        let module = self.module;
        let resp = ui.interact(rect, ui.scope_id().with("main_menu"), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Module menu"));
        let open = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&resp));
        let tint = theme::TOOL;
        let p = ui.painter();
        p.rect_filled(rect, MENU_BTN_ROUND, tint.gamma_multiply(if open || resp.hovered() { MENU_FILL_HOT } else { MENU_FILL }));
        p.rect_stroke(rect, MENU_BTN_ROUND, egui::Stroke::new(theme::BORDER_WIDTH, tint), egui::StrokeKind::Inside);
        theme::glyph(p, "menu", rect.center(), theme::TEXT);
        let tip = match module {
            Some(m) => format!("{} menu", m.title),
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
                const BUSY: &str = "Kiln is busy. Wait a moment";
                match module.filter(|_| tab_ready && self.tabs[cur].has_file_items()) {
                    // The module has documents of its own (canvases): one New, one Open and one Rename, all about them.
                    // The file that holds them is one row further.
                    Some(m) => {
                        let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
                        self.tabs[cur].file_items(ui, &mut cx);
                        ui.separator();
                        crate::theme::enabled_group(ui, !busy, BUSY, |ui| {
                            self.undo_rows(ui, ctx);
                            ui.separator();
                            self.save_row(ui, ctx);
                            crate::ui::menu::sub(ui, "folder", &format!("{} file", m.title), |ui| {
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
            if tab_ready {
                let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
                self.tabs[cur].menus(ui, &mut cx);
            }
        });
    }

    /// The File entries about Kiln itself, at the end of File in every module.
    fn app_items(&mut self, ui: &mut egui::Ui) {
        if crate::ui::menu::item(ui, "gear", "Preferences").clicked() {
            self.info = Some(Info::Prefs);
            ui.close();
        }
        if crate::ui::menu::item(ui, "help", "Help  F1").clicked() {
            self.info = Some(Info::help());
            ui.close();
        }
        if crate::ui::menu::item(ui, "chart", "Feature usage").clicked() {
            self.info = Some(Info::Usage);
            ui.close();
        }
        if crate::ui::menu::item(ui, "info", "About Kiln").clicked() {
            self.open_about();
            ui.close();
        }
    }
}

/// A row of the File menu with its keys. Returns true when it was picked.
fn file_row(ui: &mut egui::Ui, icon: &str, label: &str, keys: &str) -> bool {
    crate::ui::menu::item(ui, icon, format!("{label}  {keys}").trim_end()).clicked()
}

/// The top bar's Search: looks like a text field, opens the palette (a click or Ctrl K), so it never holds text itself.
fn search_field(ui: &mut egui::Ui, compact: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(if compact { theme::size::HEADER } else { SEARCH_W }, 26.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Search Kiln"));
    let p = ui.painter();
    p.rect_filled(rect, 6.0, if resp.hovered() { theme::HOVER } else { theme::BAR });
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, egui::Stroke::new(1.0, theme::TEXT), egui::StrokeKind::Inside);
    }
    if compact {
        theme::glyph(p, "search", rect.center(), theme::TEXT_SECONDARY);
    } else {
        theme::glyph(p, "search", rect.left_center() + vec2(14.0, 0.0), theme::TEXT_SECONDARY);
        let font = egui::FontId::proportional(crate::theme::text::BODY);
        p.text(rect.left_center() + vec2(28.0, 0.0), egui::Align2::LEFT_CENTER, "Search Kiln", font.clone(), theme::TEXT_SECONDARY);
        p.text(rect.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, "Ctrl K", font, theme::TEXT_MUTED);
    }
    resp.on_hover_text("Jump to a module, a workspace or a command (Ctrl+K)")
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
