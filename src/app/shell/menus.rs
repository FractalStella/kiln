use super::*;
use crate::ui::window;

pub(super) const ABOUT_TITLE: &str = "About Kiln";
pub(super) const PALETTE_TITLE: &str = "palette";

impl Shell {
    pub(super) fn open_about(&mut self) {
        use std::io::Read;
        let mut text = String::new();
        let _ =
            flate2::read::GzDecoder::new(&include_bytes!(concat!(env!("OUT_DIR"), "/third_party.txt.gz"))[..]).read_to_string(&mut text);
        self.info = Some(Info::About(text.lines().map(String::from).collect()));
    }

    pub(super) fn about_window(&mut self, ctx: &egui::Context) {
        let Some(Info::About(lines)) = &self.info else { return };
        let mut open = true;
        window::Window::new(ABOUT_TITLE).open(&mut open).collapsible(false).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            theme::window_heat(ui);
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::hover()); hearth::wordmark(ui.painter(), egui::pos2(hr.left(), hr.center().y));
            ui.painter().text(egui::pos2(hr.left() + 104.0, hr.center().y + 2.0), egui::Align2::LEFT_CENTER, format!("v{}", crate::update::VERSION), egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_MUTED);
            ui.label(egui::RichText::new("Tools for making games.").color(theme::TEXT_SECONDARY));
            ui.add_space(8.0); ui.strong("Third-party software"); ui.small("Kiln is built with these open source components and fonts. Their licenses are reproduced below. Symphonia (MPL-2.0) source is available from its repository, listed below.");
            ui.add_space(4.0); let h = ui.text_style_height(&egui::TextStyle::Small);
            egui::ScrollArea::both().auto_shrink(false).show_rows(ui, h, lines.len(), |ui, rows| { for l in &lines[rows] { ui.add(egui::Label::new(egui::RichText::new(l).small().monospace()).wrap_mode(egui::TextWrapMode::Extend)); } });
        });
        if !open {
            self.info = None;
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
                ui.painter().rect_filled(screen, 0.0, crate::theme::a(crate::theme::SHADOW, 120));
            });
        window::Window::new(m.title)
            .id(egui::Id::unique(("kiln_sheet", m.id)))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(size)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::hover());
                ui.painter().text(
                    head.center(),
                    egui::Align2::CENTER_CENTER,
                    m.title,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_SECONDARY,
                );
                let cross = egui::Rect::from_center_size(egui::pos2(head.right() - 16.0, head.center().y), vec2(26.0, 26.0));
                let hit = crate::theme::kit::name(
                    ui,
                    ui.interact(cross, egui::Id::unique(("kiln_sheet_close", m.id)), egui::Sense::click()),
                    "Close",
                );
                if hit.hovered() {
                    ui.painter().rect_filled(cross, 6.0, theme::CONTROL);
                }
                theme::glyph(ui.painter(), "close", cross.center(), if hit.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY });
                if hit.on_hover_text("Close  Esc").clicked() {
                    open = false;
                }
                tabs::set_current_tab(tab.id());
                crashed =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::modules::show_tab(tab.as_mut(), ui, &mut cx))).is_err();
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
        if let Some(k) = suite::MODULES.iter().position(|m| m.id == "customize") {
            cmds.push(("Looks and storage".to_string(), "Project", Cmd::Module(k)));
        }
        cmds.push(("Messages  ·  Ctrl+Shift+M".to_string(), "Project", Cmd::Messages));
        cmds.push(("Feature usage".to_string(), "Project", Cmd::Usage));
        // Debug overlay: betas only, like Preferences > Debug.
        if crate::update::is_preview(crate::update::VERSION) {
            let label = if crate::ui::usage::names_shown() { "Hide control names" } else { "Show control names" };
            cmds.push((label.to_string(), "Project", Cmd::ControlNames));
        }
        cmds.push(("About Kiln".to_string(), "Project", Cmd::About));
        let here = if self.module.is_some() { self.tabs[self.cur].commands() } else { vec![] };
        let names: Vec<String> = here.iter().map(|c| c.1.clone()).collect();
        for (n, (l, _)) in here.into_iter().enumerate() {
            cmds.push((l, "Here", Cmd::Here(n)));
        }
        if self.module.is_some() {
            use crate::ui::key_list::Runs;
            // A list whose tab asks the keymap itself (Forge) has its commands among `commands` already.
            let lists = self.tabs[self.cur].key_lists(ctx).iter().filter(|l| l.runs != Runs::ByKeymap);
            for (list, a) in lists.flat_map(|l| l.actions().map(move |a| (*l, a))).filter(|(_, a)| a.in_palette) {
                let named =
                    |c: &(String, &str, Cmd)| c.1 == "Here" && c.0.split("  ·  ").next().is_some_and(|n| n.eq_ignore_ascii_case(a.label));
                if cmds.iter().any(named) {
                    continue;
                }
                let keys = crate::ui::keymap::keys_label(list.id, a).map_or_else(String::new, |k| format!("  ·  {k}"));
                cmds.push((format!("{}{keys}", a.label), "Here", Cmd::Action(list, a)));
            }
        }
        let mut recent_files: Vec<PathBuf> = vec![];
        if !pal.query.trim().is_empty() {
            // The project's own files first, so any of them can be found by name, opened before or not.
            if let Some(folder) = self.ws.current.clone() {
                for (_, path, m) in self.project_files(&folder) {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    cmds.push((format!("{name}  ·  {}", m.title), "Project file", Cmd::File(recent_files.len())));
                    recent_files.push(path);
                }
            }
            for (mid, list) in &self.prefs.recent_by {
                let Some(m) = suite::module(mid) else { continue };
                for p in list {
                    let path = PathBuf::from(p);
                    if !path.exists() || self.ws.owner(&path) != self.ws.current.as_deref() || recent_files.contains(&path) {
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
        // A module is also found by what it is for ("dialogue" finds Story).
        let about = |c: &Cmd| matches!(c, Cmd::Module(k) if q.len() > 2 && suite::MODULES[*k].tagline.to_lowercase().contains(&q));
        let list: Vec<&(String, &str, Cmd)> = cmds.iter().filter(|c| fits(&c.0) || about(&c.2)).collect();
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
        let win = window::Window::new(PALETTE_TITLE)
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .fixed_size(size)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, (room.y * 0.1).min(90.0)))
            .show(ctx, |ui| {
                theme::window_heat(ui);
                let r = ui.add(
                    crate::theme::kit::TextEdit::search(&mut pal.query, "Find a workspace, file or command").desired_width(f32::INFINITY),
                );
                r.request_focus();
                if std::mem::take(&mut pal.seeded) {
                    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
                    let end = egui::text::CCursor::new(egui::text::CharIndex(pal.query.chars().count()));
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                    state.store(ui.ctx(), r.id);
                }
                let typed = r.changed();
                if typed {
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
                                let resp = ui.add(crate::theme::kit::Button::selectable(i == pal.sel, c.0.as_str()).wide(w - 80.0));
                                if i == pal.sel && (down || up || typed) {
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
            Some(Cmd::Help) => self.info = Some(Info::help()),
            Some(Cmd::Prefs) => self.info = Some(Info::Prefs),
            Some(Cmd::About) => self.open_about(),
            Some(Cmd::Messages) => self.messages_open = true,
            Some(Cmd::Usage) => self.info = Some(Info::Usage),
            Some(Cmd::ControlNames) => toggle_control_names(),
            Some(Cmd::Action(list, action)) => match list.runs {
                crate::ui::key_list::Runs::ByShell => {
                    let mut cx = cx!(self, 0.0);
                    self.tabs[self.cur].run(action, &mut cx);
                }
                _ => crate::ui::key_list::ask(ctx, list, action),
            },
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
