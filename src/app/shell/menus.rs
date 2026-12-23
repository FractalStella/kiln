use super::*;
use crate::ui::window;

pub(super) const PALETTE_TITLE: &str = "palette";

impl Shell {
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
        cmds.extend(crate::modules::settings::Page::ALL.iter().map(|p| (format!("Settings: {}", p.name()), "Project", Cmd::Settings(*p))));
        cmds.push(("Messages  ·  Ctrl+Shift+M".to_string(), "Project", Cmd::Messages));
        // Debug overlay: betas only, like Settings > Updates > For testing.
        if crate::update::is_preview(crate::update::VERSION) {
            let label = if crate::ui::usage::names_shown() { "Hide control names" } else { "Show control names" };
            cmds.push((label.to_string(), "Project", Cmd::ControlNames));
        }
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
            Some(Cmd::Help) => self.help = Some(Default::default()),
            Some(Cmd::Settings(page)) => crate::modules::settings::open(page),
            Some(Cmd::Messages) => self.messages_open = true,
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
