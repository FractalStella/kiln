use super::*;

impl Shell {
    pub(super) fn open_about(&mut self) {
        use std::io::Read;
        let mut text = String::new();
        let _ =
            flate2::read::GzDecoder::new(&include_bytes!(concat!(env!("OUT_DIR"), "/third_party.txt.gz"))[..]).read_to_string(&mut text);
        self.about = Some(text.lines().map(String::from).collect());
    }

    pub(super) fn about_window(&mut self, ctx: &egui::Context) {
        let Some(lines) = &self.about else { return };
        let mut open = true;
        egui::Window::new("About Kiln").open(&mut open).collapsible(false).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            theme::window_heat(ui);
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::hover()); hearth::wordmark(ui.painter(), egui::pos2(hr.left(), hr.center().y));
            ui.painter().text(egui::pos2(hr.left() + 104.0, hr.center().y + 2.0), egui::Align2::LEFT_CENTER, format!("v{}", crate::update::VERSION), egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_MUTED);
            ui.label(egui::RichText::new("Tools for making games.").color(theme::TEXT_SECONDARY));
            ui.add_space(8.0); ui.strong("Third-party software"); ui.small("Kiln is built with these open source components and fonts. Their licenses are reproduced below. Symphonia (MPL-2.0) source is available from its repository, listed below.");
            ui.add_space(4.0); let h = ui.text_style_height(&egui::TextStyle::Small);
            egui::ScrollArea::both().auto_shrink(false).show_rows(ui, h, lines.len(), |ui, rows| { for l in &lines[rows] { ui.add(egui::Label::new(egui::RichText::new(l).small().monospace()).wrap_mode(egui::TextWrapMode::Extend)); } });
        });
        if !open {
            self.about = None;
        }
    }

    pub(super) fn sheet_window(&mut self, ctx: &egui::Context) {
        let Some(m) = self.sheet else { return };
        let Some(i) = self.tabs_of(m).first().copied() else {
            self.sheet = None;
            return;
        };
        let screen = ctx.content_rect();
        let size = vec2((screen.width() * 0.86).clamp(480.0, 1280.0), (screen.height() * 0.82).clamp(360.0, 900.0));
        let mut open = true;
        let mut cx = cx!(self, ctx.input(|i| i.stable_dt).min(0.1));
        let tab = &mut self.tabs[i];
        let mut crashed = false;
        egui::Area::new(egui::Id::unique(("kiln_sheet_scrim", m.id)))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen, 0.0, crate::theme::a(crate::theme::BACKGROUND, 120));
            });
        egui::Window::new(m.title)
            .id(egui::Id::unique(("kiln_sheet", m.id)))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(size)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_min_size(size);
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::hover());
                ui.painter().text(
                    head.center(),
                    egui::Align2::CENTER_CENTER,
                    m.title,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_SECONDARY,
                );
                let cross = egui::Rect::from_center_size(egui::pos2(head.right() - 16.0, head.center().y), vec2(26.0, 26.0));
                let hit = ui.interact(cross, egui::Id::unique(("kiln_sheet_close", m.id)), egui::Sense::click());
                if hit.hovered() {
                    ui.painter().rect_filled(cross, 6.0, theme::SURFACE_RAISED);
                }
                theme::glyph(ui.painter(), "close", cross.center(), if hit.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY });
                if hit.on_hover_text("Close  Esc").clicked() {
                    open = false;
                }
                tabs::set_current_tab(tab.id());
                theme::set_accent(Some(hearth::glaze(m.id)));
                crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    crate::modules::run_pressed_actions(tab.as_mut(), ui.ctx(), &mut cx);
                    tab.ui(ui, &mut cx)
                }))
                .is_err();
                theme::set_accent(None);
            });
        if let Some(cur) = self.module.and_then(|_| self.tabs.get(self.cur)) {
            tabs::set_current_tab(cur.id());
        }
        let esc = !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if crashed {
            self.tabs[i] = self.fresh_tab(i);
            tabs::notify(tabs::Level::Error, format!("{} hit a problem and was reopened", m.title));
        }
        if !open || esc || theme::pressed_outside_windows(ctx) {
            self.sheet = None;
        }
    }

    pub(super) fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.show_prefs {
            return;
        }
        let mut open = true;
        egui::Window::new("Preferences")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                egui::Grid::new("prefs").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                    ui.label("Layout");
                    ui.horizontal(|ui| {
                        for (kind, name, zoom, tip) in theme::DENSITIES {
                            if ui.selectable_label(self.prefs.density == kind, name).on_hover_text(tip).clicked() {
                                self.prefs.density = kind;
                                theme::set_density(ctx, kind);
                                ctx.set_zoom_factor(zoom);
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Interface size");
                    let mut z = ctx.zoom_factor();
                    if ui
                        .add(crate::theme::slider(&mut z, 0.7..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)))
                        .changed()
                    {
                        ctx.set_zoom_factor(z);
                    }
                    ui.end_row();
                    ui.label("Volume");
                    ui.horizontal(|ui| {
                        let mut level = 1.0 - self.prefs.volume_down;
                        if ui
                            .add_enabled(
                                !self.prefs.muted,
                                crate::theme::slider(&mut level, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                            )
                            .on_disabled_hover_text("Turn Mute off to change the volume")
                            .on_hover_text("Every sound Kiln plays. A running game keeps its own volume")
                            .changed()
                        {
                            self.prefs.volume_down = 1.0 - level as f32;
                        }
                        ui.checkbox(&mut self.prefs.muted, "Mute");
                    });
                    ui.end_row();
                    ui.label("Home");
                    let mut on = !self.prefs.still;
                    if ui
                        .checkbox(&mut on, "Rising sparks")
                        .on_hover_text("A few sparks drifting up from the bottom of the home screen")
                        .changed()
                    {
                        self.prefs.still = !on;
                    }
                    ui.end_row();
                });
                ui.small("Ctrl + and Ctrl - also change the interface size. Saved on this computer.");
            });
        self.show_prefs = open && !theme::pressed_outside_windows(ctx);
    }

    pub(super) fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut pal) = self.palette.take() else { return };
        let mut cmds: Vec<(String, &'static str, Cmd)> =
            self.scope().into_iter().map(|i| (tab_title(self.tabs[i].id()).to_string(), "Workspace", Cmd::Tab(i))).collect();
        for (k, m) in suite::MODULES.iter().enumerate() {
            if suite::built(m.id) && self.module.map(|x| x.id) != Some(m.id) {
                cmds.push((format!("Open Kiln {}", m.title), "Module", Cmd::Module(k)));
            }
        }
        if let Some(m) = self.module {
            cmds.push(("Back to the wall".to_string(), "Module", Cmd::Wall));
            if !m.ext.is_empty() {
                for (l, c) in [("New", Cmd::New), ("Save", Cmd::Save), ("Save as…", Cmd::SaveAs)] {
                    cmds.push((l.to_string(), "File", c));
                }
            }
        }
        for (l, c) in [("Open…", Cmd::Open), ("Help and shortcuts", Cmd::Help)] {
            cmds.push((l.to_string(), "File", c));
        }
        cmds.push(("Preferences".to_string(), "Project", Cmd::Prefs));
        cmds.push(("Settings".to_string(), "Project", Cmd::Prefs));
        for (label, id) in
            [("Account and team (who you are, GitHub sign-in)", "team"), ("Looks and storage", "customize"), ("Git Tracker", "projects")]
        {
            if let Some(k) = suite::MODULES.iter().position(|m| m.id == id) {
                cmds.push((label.to_string(), "Project", Cmd::Module(k)));
            }
        }
        cmds.push(("Messages: everything Kiln told you this session (Ctrl+Shift+M)".to_string(), "Project", Cmd::Messages));
        cmds.push(("About Kiln".to_string(), "Project", Cmd::About));
        let here = if self.module.is_some() { self.tabs[self.cur].commands() } else { vec![] };
        let names: Vec<String> = here.iter().map(|c| c.1.clone()).collect();
        for (n, (l, _)) in here.into_iter().enumerate() {
            cmds.push((l, "Here", Cmd::Here(n)));
        }
        if self.module.is_some() {
            for (n, a) in self.tabs[self.cur].actions().iter().enumerate().filter(|(_, a)| a.in_palette) {
                let keys = a.keys_text(ctx).map_or_else(String::new, |k| format!("  ·  {k}"));
                cmds.push((format!("{}{keys}", a.label), "Here", Cmd::Action(n)));
            }
        }
        let mut recent_files: Vec<PathBuf> = vec![];
        if !pal.query.trim().is_empty() {
            for (mid, list) in &self.prefs.recent_by {
                let Some(m) = suite::module(mid) else { continue };
                for p in list {
                    let path = PathBuf::from(p);
                    if !path.exists() || self.ws.owner(&path) != self.ws.current.as_deref() {
                        continue;
                    }
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    cmds.push((format!("{name}  ·  {}", m.title), "Recent file", Cmd::File(recent_files.len())));
                    recent_files.push(path);
                }
            }
        }
        let q = pal.query.to_lowercase();
        let fits = |t: &str| {
            let mut it = t.to_lowercase().chars().collect::<Vec<_>>().into_iter();
            q.chars().all(|c| it.any(|x| x == c))
        };
        let list: Vec<&(String, &str, Cmd)> = cmds.iter().filter(|c| fits(&c.0)).collect();
        let (down, up, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if down {
            pal.sel = (pal.sel + 1).min(list.len().saturating_sub(1));
        }
        if up {
            pal.sel = pal.sel.saturating_sub(1);
        }
        pal.sel = pal.sel.min(list.len().saturating_sub(1));
        let mut run = if enter { list.get(pal.sel).map(|c| c.2) } else { None };
        let room = ctx.content_rect().size();
        let size = vec2((room.x - 40.0).clamp(160.0, 480.0), (room.y - 130.0).clamp(90.0, 360.0));
        let win = egui::Window::new("palette")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .fixed_size(size)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, (room.y * 0.1).min(90.0)))
            .show(ctx, |ui| {
                theme::window_heat(ui);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut pal.query)
                        .hint_text("Go to a workspace, open a recent file, or run a command…")
                        .desired_width(f32::INFINITY),
                );
                r.request_focus();
                if r.changed() {
                    pal.sel = 0;
                }
                ui.separator();
                let tall: f32 = (size.y - 70.0)
                    .max(24.0)
                    .min(ui.ctx().content_rect().bottom() - ui.cursor().top() - 6.0)
                    .min(ui.available_height())
                    .max(0.0);
                let bar = if tall < 40.0 {
                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden
                } else {
                    egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                };
                egui::ScrollArea::vertical()
                    .max_height(tall)
                    .min_scrolled_height(tall)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(bar)
                    .show(ui, |ui| {
                        if list.is_empty() {
                            ui.weak("Nothing matches");
                        }
                        for (i, c) in list.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let w = ui.available_width();
                                let resp = ui.add_sized([w - 80.0, 26.0], egui::Button::selectable(i == pal.sel, c.0.as_str()));
                                if i == pal.sel {
                                    resp.scroll_to_me(None);
                                }
                                if resp.clicked() {
                                    run = Some(c.2);
                                }
                                ui.weak(c.1);
                            });
                        }
                    });
            });
        let esc = esc
            || win.is_some_and(|w| {
                ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !w.response.rect.contains(p)))
            });
        match run {
            Some(Cmd::Tab(i)) => self.cur = i,
            Some(Cmd::Module(k)) => self.switch_to(Some(&suite::MODULES[k])),
            Some(Cmd::Wall) => self.switch_to(None),
            Some(Cmd::New) => self.request(Act::New, ctx),
            Some(Cmd::Open) => self.open_dialog(ctx),
            Some(Cmd::Save) => {
                self.save_project(ctx, false);
            }
            Some(Cmd::SaveAs) => {
                self.save_project(ctx, true);
            }
            Some(Cmd::Help) => self.help = true,
            Some(Cmd::Prefs) => self.show_prefs = true,
            Some(Cmd::About) => self.open_about(),
            Some(Cmd::Messages) => self.messages_open = true,
            Some(Cmd::Action(n)) => {
                let action = self.tabs[self.cur].actions().get(n).copied();
                if let Some(a) = action {
                    let mut cx = cx!(self, 0.0);
                    self.tabs[self.cur].run(&a, &mut cx);
                }
            }
            Some(Cmd::Here(n)) => {
                if let Some(id) = names.get(n) {
                    self.tabs[self.cur].run_command(id);
                }
            }
            Some(Cmd::File(n)) => {
                if let Some(p) = recent_files.get(n).cloned() {
                    self.open_file(p, ctx);
                }
            }
            None => {
                if !esc {
                    self.palette = Some(pal);
                }
            }
        }
    }
}
