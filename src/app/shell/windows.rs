use super::*;
use crate::ui::window;

pub(super) const HELP_TITLE: &str = "Help and shortcuts";

enum SaveStep {
    Saved,
    Working,
    Waiting,
}

// Above the modules' status bars, so the notice covers none of their controls.
const TOAST_BOTTOM: f32 = 40.0;

impl Shell {
    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.help;
        window::Window::new(HELP_TITLE).open(&mut open).default_width(580.0).default_height(540.0).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| { theme::window_heat(ui);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Project (everywhere)");
                ui.monospace("Ctrl+K - go to a workspace, tool or command        Ctrl + / Ctrl - - interface size\nCtrl+, - Preferences (Settings is at the top right, next to your account and Help)");
                ui.monospace("Ctrl+N - new file in this module    Ctrl+O - open a file\nCtrl+S - save                      Ctrl+Shift+S - save as\nAlt+Left - the Kiln tab             F1 - this help\nCtrl+Shift+P - pop the module out into its own window (again: dock it back)\nEsc - release keyboard focus from a button / field\nDrop files onto the window - a Kiln file opens in its module, anything else in the module that can use it");
                ui.label("Undo / redo belong to each workspace: Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z redoes, in the tab you are looking at. Opening or creating a project clears undo history.");
                ui.label("Pop out: right-click a module's tab (or its small window button) to move it into its own window, e.g. onto a second screen. Shortcuts typed there act on that module; Dock back or closing that window puts it back. Its file, Save and unsaved changes stay its own.");
                ui.label("Projects autosave every 2 minutes while there are unsaved changes; after a crash the work is offered back on the next start. A dot in the window title means unsaved changes.");
                let order: Vec<usize> = if self.module.is_some() { std::iter::once(self.cur).chain(self.scope().into_iter().filter(|i| *i != self.cur)).collect() } else { vec![] };
                if self.module.is_none() { ui.separator(); ui.label("On the Kiln tab: click a module's brick to open it as a tab, right-click it for its recent files; the empty cell adds a module; recent files are on the left. Alt+Left comes back to the Kiln tab and leaves the module's work open."); }
                for i in order {
                    ui.separator();
                    let id = self.tabs[i].id();
                    ui.strong(format!("{}{}", tab_title(id), if i == self.cur { "  (current)" } else { "" }));
                    let blurb = tab_blurb(id);
                    if !blurb.is_empty() {
                        ui.label(blurb);
                    }
                    // Built from the tab's actions; tabs not reworked yet still show their help text.
                    let rows: Vec<(String, &str)> = self.tabs[i]
                        .actions()
                        .iter()
                        .filter_map(|a| {
                            let how: Vec<String> =
                                crate::ui::keymap::keys_label(id, a).into_iter().chain(a.mouse.map(str::to_string)).collect();
                            (!how.is_empty()).then(|| (how.join(" or "), a.label))
                        })
                        .collect();
                    if !rows.is_empty() {
                        theme::grid(("help_keys", i)).num_columns(2).show(ui, |ui| {
                            for (k, what) in rows {
                                ui.monospace(k);
                                ui.label(what);
                                ui.end_row();
                            }
                        });
                    } else {
                        let h = self.tabs[i].help();
                        if h.is_empty() { ui.weak("no shortcuts listed"); } else { ui.monospace(h); }
                    }
                }
            });
        });
        self.help = open && !(self.help && theme::pressed_outside_windows(ctx));
    }

    pub(super) fn session_windows(&mut self, ctx: &egui::Context) {
        self.finish_saving_work(ctx);
        if self.unsaved.is_none() {
            if let Some(a) = self.recover.first().cloned() {
                let mut choice = None;
                window::Modal::new(egui::Id::unique("kiln_recover")).show(ctx, |ui| {
                    theme::window_heat(ui);
                    ui.set_max_width(420.0);
                    ui.heading("Recover unsaved work?");
                    let age = mtime(&a).elapsed().ok().map_or(String::new(), |d| {
                        let m = d.as_secs() / 60;
                        if m < 120 { format!(" from {m} min ago") } else { format!(" from {} h ago", m / 60) }
                    });
                    ui.label(format!("Kiln found work that was not saved when it last closed{age}."));
                    let known = egui::Id::unique(("recover_project", &a));
                    let from: Option<String> = ui.data(|d| d.get_temp::<Option<String>>(known)).unwrap_or_else(|| {
                        let found = project::load_doc(&a)
                            .ok()
                            .and_then(|all| self.autosaved_in(&all))
                            .and_then(|f| self.project_name(f.as_deref()));
                        ui.data_mut(|d| d.insert_temp(known, found.clone()));
                        found
                    });
                    if let Some(name) = from {
                        ui.label(format!("It is from the project {name}. Recovering switches to it."));
                    }
                    if self.recover.len() > 1 {
                        ui.weak(crate::pl(format!("{} more autosave(s) will be offered after this one.", self.recover.len() - 1)));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if crate::theme::primary_button(ui, "", "Recover", "")
                            .on_hover_text("Open it as an unsaved project (your current project is asked about first)")
                            .clicked()
                        {
                            choice = Some(0);
                        }
                        if theme::btn(ui, "Discard").on_hover_text("Delete this autosave permanently").clicked() {
                            choice = Some(1);
                        }
                        if crate::theme::btn(ui, "Later").on_hover_text("Keep the file and ask again next time Kiln starts").clicked() {
                            choice = Some(2);
                        }
                    });
                });
                match choice {
                    Some(0) => {
                        self.recover.remove(0);
                        self.request(Act::Recover(a), ctx);
                    }
                    Some(1) => {
                        self.recover.remove(0);
                        if let Some(s) = &self.session {
                            s.forget(&a);
                        } else {
                            let _ = std::fs::remove_file(&a);
                        }
                    }
                    Some(2) => {
                        self.recover.remove(0);
                    }
                    _ => {}
                }
            }
        }
        if self.unsaved_popped().is_none() {
            self.unsaved_window(ctx);
        }
    }

    pub(super) fn unsaved_popped(&self) -> Option<&'static str> {
        match self.unsaved {
            Some(Act::CloseTab(id) | Act::NewIn(id)) if self.is_popped(id) => Some(id),
            _ => None,
        }
    }

    pub(super) fn unsaved_window(&mut self, ctx: &egui::Context) {
        if let Some(act) = self.unsaved.clone() {
            let mut choice = None;
            let m = window::Modal::new(egui::Id::unique("kiln_unsaved")).show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_max_width(420.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                    theme::glyph(ui.painter(), "save", r.center(), theme::WARNING);
                    ui.heading("Save changes?");
                });
                ui.add_space(4.0);
                let name = self
                    .project_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map_or("The untitled file".to_string(), |n| format!("\"{}\"", n.to_string_lossy()));
                let what = match act {
                    Act::Close => "before closing",
                    Act::CloseTab(_) => "before closing its tab",
                    Act::New | Act::NewIn(_) => "before starting a new one",
                    Act::Example => "before opening the example",
                    Act::Open(_) => "before opening another file",
                    Act::Project(_) => "before switching projects",
                    Act::Recover(_) => "before recovering the autosave",
                };
                let others: Vec<String> = self
                    .docs
                    .iter()
                    .filter(|(_, d)| d.baseline.is_some())
                    .filter_map(|(id, _)| suite::module(id))
                    .filter(|m| matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) && self.module.map(|x| x.id) != Some(m.id))
                    .map(|m| m.title.to_string())
                    .collect();
                let here = match act {
                    Act::CloseTab(id) | Act::NewIn(id) => {
                        let n = if self.module.is_some_and(|m| m.id == id) {
                            name.clone()
                        } else {
                            self.docs
                                .get(id)
                                .and_then(|d| d.path.as_ref())
                                .and_then(|p| p.file_name())
                                .map_or("The untitled file".to_string(), |n| format!("\"{}\"", n.to_string_lossy()))
                        };
                        format!("{n} in Kiln {}", suite::module(id).map_or(id, |m| m.title))
                    }
                    _ => self.module.map_or(String::new(), |m| format!("{} in Kiln {}", name, m.title)),
                };
                if matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) && self.module.is_none_or(|_| !others.is_empty()) {
                    ui.label(format!(
                        "Some modules have changes that are not saved. Save them {what}? Each one asks for a name if it has none."
                    ));
                } else {
                    ui.label(format!("{here} has changes that are not saved. Save them {what}?"));
                }
                // Tabs that edit files in place (Code, Forge) name the files.
                let covered: Vec<&'static Module> = match act {
                    Act::CloseTab(id) | Act::NewIn(id) => suite::module(id).into_iter().collect(),
                    Act::Close | Act::Recover(_) | Act::Project(_) => suite::MODULES.iter().collect(),
                    _ => self.module.into_iter().collect(),
                };
                let files: Vec<String> = covered
                    .into_iter()
                    .flat_map(|m| self.tabs_of(m))
                    .flat_map(|i| self.tabs[i].unsaved_files())
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect();
                if !files.is_empty() {
                    let more = if files.len() > 5 { format!(" and {} more", files.len() - 5) } else { String::new() };
                    ui.label(format!("Unsaved files: {}{more}", files[..files.len().min(5)].join(", ")));
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::primary_button(ui, "", "Save", "").clicked() {
                        choice = Some(0);
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        choice = Some(2);
                    }
                    if crate::theme::btn_any(ui, egui::RichText::new("Don't save").color(theme::DANGER)).clicked() {
                        choice = Some(1);
                    }
                });
            });
            if choice.is_none() && m.should_close() {
                choice = Some(2);
            }
            match choice {
                Some(0) => {
                    let todo = match act {
                        Act::Close | Act::Recover(_) | Act::Project(_) => self.dirty_modules(),
                        Act::CloseTab(id) | Act::NewIn(id) => suite::module(id).into_iter().collect(),
                        _ => self.module.into_iter().collect(),
                    };
                    let mut waiting = false;
                    let mut working = false;
                    for m in todo {
                        let step = if self.is_popped(m.id) {
                            self.with_module(m, |s| s.save_before(m, ctx, &act))
                        } else {
                            self.switch_to(Some(m));
                            self.save_before(m, ctx, &act)
                        };
                        match step {
                            SaveStep::Saved => {}
                            SaveStep::Working => working = true,
                            SaveStep::Waiting => {
                                waiting = true;
                                break;
                            }
                        }
                    }
                    if working && !waiting {
                        self.unsaved = None;
                        self.saving_work = Some((act, Instant::now()));
                    } else if !waiting {
                        self.unsaved = None;
                        if self.dirty_modules().is_empty() || !matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) {
                            self.perform(act, ctx);
                        }
                    }
                }
                Some(1) => {
                    self.unsaved = None;
                    self.perform(act, ctx);
                }
                Some(2) => {
                    if matches!(act, Act::Close) {
                        crate::update::cancel_relaunch();
                    }
                    if let Act::Recover(p) = act {
                        self.recover.insert(0, p);
                    }
                    self.unsaved = None;
                }
                _ => {}
            }
        }
    }

    fn save_before(&mut self, m: &'static Module, ctx: &egui::Context, act: &Act) -> SaveStep {
        if let Some(saved) = self.save_linked() {
            if saved {
                return SaveStep::Saved;
            }
            self.unsaved = None;
            return SaveStep::Waiting;
        }
        if self.tab_work(m) {
            for i in self.tabs_of(m) {
                self.tabs[i].save_files();
            }
            return SaveStep::Working;
        }
        if self.project_path.is_some() {
            self.save_project(ctx, false);
        } else if self.save_into_project() != Some(true) {
            self.unsaved = None;
            self.begin_save_dialog(ctx, Some(act.clone()));
            return SaveStep::Waiting;
        }
        SaveStep::Saved
    }

    // One notice at a time (task 2.14): the newest takes the place. A tool's hint answers what the user just did, so it
    // shows even over an error (which stays on the Messages page).
    fn show_toast(&mut self, level: Level, msg: String) {
        let secs = match level {
            Level::Error => 10,
            Level::Warn => 7,
            _ => 4,
        };
        self.toasts.clear();
        self.toasts.push(Toast { level, msg, until: Instant::now() + Duration::from_secs(secs) });
    }

    pub(super) fn toasts(&mut self, ctx: &egui::Context) {
        super::update_toast(ctx);
        for note in tabs::take_notes() {
            // A note under a standing error waits on the Messages page.
            let error_up = self.toasts.iter().any(|t| t.level == Level::Error && t.msg != note.msg);
            if note.level == Level::Error || !error_up {
                self.show_toast(note.level, note.msg.clone());
            }
            super::messages::record(&mut self.messages, note, crate::util::time::unix_now());
        }
        if let Some(hint) = tabs::take_hint() {
            self.show_toast(hint.level, hint.msg);
        }
        let now = Instant::now();
        self.toasts.retain(|t| t.until > now);
        self.messages_page(ctx);
        if self.toasts.is_empty() {
            return;
        }
        let mut dismiss = None;
        let mut open_messages = false;
        egui::Area::new(egui::Id::unique("kiln_toasts"))
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                vec2(-16.0, -TOAST_BOTTOM - if super::update_toast_wanted() { super::UPDATE_TOAST_LIFT } else { 0.0 }),
            )
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                let width = (ui.ctx().content_rect().width() - 32.0).clamp(220.0, 340.0);
                ui.set_width(width);
                for (i, t) in self.toasts.iter().enumerate() {
                    let (accent, label) = match t.level {
                        Level::Error => (theme::DANGER, "Error"),
                        Level::Warn => (theme::WARNING, "Warning"),
                        Level::Success => (theme::SUCCESS, ""),
                        Level::Info => (theme::TEXT_MUTED, ""),
                    };
                    let r = egui::Frame::new()
                        .fill(theme::DOCK)
                        .stroke(egui::Stroke::new(1.0, if t.level == Level::Error { accent } else { theme::SEPARATOR }))
                        .corner_radius(8.0)
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 4],
                            blur: 14,
                            spread: 0,
                            color: crate::theme::a(crate::theme::SHADOW, 90),
                        })
                        .inner_margin(egui::Margin { left: 14, right: 12, top: 9, bottom: 9 })
                        .show(ui, |ui| {
                            ui.set_width(width - 28.0);
                            ui.horizontal_top(|ui| {
                                if !label.is_empty() {
                                    ui.label(egui::RichText::new(label).strong().color(accent));
                                }
                                ui.add(egui::Label::new(egui::RichText::new(&t.msg).color(theme::TEXT)).wrap());
                            });
                        })
                        .response;
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(
                            egui::pos2(r.rect.min.x + 5.0, r.rect.center().y),
                            vec2(3.0, (r.rect.height() - 14.0).max(6.0)),
                        ),
                        1.5,
                        accent,
                    );
                    let looks = matches!(t.level, Level::Error | Level::Warn);
                    let tip = if looks { "Click to see the full message" } else { "Click to dismiss" };
                    if crate::theme::kit::name(ui, r.interact(egui::Sense::click()), "Message").on_hover_text(tip).clicked() {
                        dismiss = Some(i);
                        open_messages |= looks;
                    }
                    ui.add_space(6.0);
                }
            });
        if let Some(i) = dismiss {
            self.toasts.remove(i);
        }
        if open_messages {
            self.messages_open = true;
            ctx.request_repaint();
        }
        if let Some(next) = self.toasts.iter().map(|t| t.until).min() {
            ctx.request_repaint_after(next.saturating_duration_since(now) + Duration::from_millis(20));
        }
    }

    pub(super) fn remember_window(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.data_dir.clone() else { return };
        ctx.input(|i| {
            let v = i.viewport();
            let maxed = v.maximized.unwrap_or(false);
            let full = v.fullscreen.unwrap_or(false);
            self.prefs.maximized = maxed;
            if !maxed && !full {
                if let Some(r) = v.inner_rect {
                    self.prefs.size = Some([r.width(), r.height()]);
                }
                if let Some(r) = v.outer_rect {
                    self.prefs.pos = Some([r.min.x, r.min.y]);
                }
            }
            if let Some(m) = v.monitor_size {
                self.prefs.monitor = Some([m.x, m.y]);
            }
        });
        if self.module.is_some() {
            self.prefs.tab = Some(self.tabs[self.cur].id().to_string());
        }
        self.prefs.open_tabs = self.open.iter().filter(|m| !suite::is_instance(m.id)).map(|m| m.id.to_string()).collect();
        self.prefs.popped = self.popped.iter().map(|p| p.m.id.to_string()).collect();
        self.prefs.update_channel = crate::update::chosen();
        if self.prefs != self.prefs_saved && self.prefs_at.elapsed() > Duration::from_secs(2) {
            match self.prefs.save(&dir) {
                Ok(_) => self.prefs_saved = self.prefs.clone(),
                Err(e) => {
                    if !self.prefs_warned {
                        self.prefs_warned = true;
                        notify(Level::Warn, format!("Could not save preferences: {e}"));
                    }
                }
            }
            self.prefs_at = Instant::now();
        }
    }

    pub(super) fn update_title(&mut self, ctx: &egui::Context) {
        if self.dirty_at.elapsed() > Duration::from_millis(700) {
            self.dirty_at = Instant::now();
            self.dirty_shown = self.dirty(false);
        }
        let name =
            self.project_path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
        let t = if self.module.is_some() {
            format!("{name}{} \u{2014} {}", if self.dirty_shown { " \u{2022}" } else { "" }, suite::window_title())
        } else {
            crate::update::app_name().to_string()
        };
        if t != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.title = t;
        }
    }

    pub(super) fn manage_focus(&mut self, ctx: &egui::Context) {
        release_focus(ctx, &mut self.last_focus, &mut self.focus_by_key);
    }
}
