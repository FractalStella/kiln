use super::*;
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::help::{After, Page, Tab};

enum SaveStep {
    Saved,
    Working,
    Waiting,
}

// Above the modules' status bars, so the notice covers none of their controls.
const TOAST_BOTTOM: f32 = 40.0;

impl Shell {
    pub(super) fn toggle_help(&mut self) {
        self.help = if self.help.is_some() { None } else { Some(Default::default()) };
    }

    /// The F1 window over everything: the keys of every visible module, starting at the one on screen.
    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        let Some(mut help) = self.help.take() else { return };
        let pages: Vec<Page> = suite::MODULES
            .iter()
            .filter(|m| suite::built(m.id))
            .map(|m| Page {
                id: m.id,
                title: m.title,
                lists: m.tabs.iter().flat_map(|t| tabs::key_lists::of(t)).copied().collect(),
                tabs: m.tabs.iter().map(|&id| Tab { id, title: tab_title(id), blurb: tab_blurb(id) }).collect(),
            })
            .collect();
        let here = self.module.map(|m| suite::base_id(m.id));
        match help.show(ctx, &pages, here) {
            After::Stay => self.help = Some(help),
            After::Close => {}
            After::ChangeKeys(module) => crate::modules::settings::open_keys(module),
        }
    }

    pub(super) fn session_windows(&mut self, ctx: &egui::Context) {
        self.finish_saving_work(ctx);
        if self.unsaved.is_none() {
            if let Some(a) = self.recover.first().cloned() {
                let form = Dialog::new("Recover unsaved work?")
                    .main("Recover")
                    .tip("Open it as an unsaved project (your current project is asked about first)")
                    .cancel("Later")
                    .other("Discard", "Delete this autosave permanently");
                let answer = form.show(ctx, |ui, _| {
                    let saved = mtime(&a);
                    let age =
                        if saved == std::time::UNIX_EPOCH { String::new() } else { format!(", {}", crate::util::time::ago_since(saved)) };
                    ui.label(format!("Kiln closed before saving your work{age}."));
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
                });
                match answer {
                    Answer::Main => {
                        self.recover.remove(0);
                        self.request(Act::Recover(a), ctx);
                    }
                    Answer::Other(_) => {
                        self.recover.remove(0);
                        if let Some(s) = &self.session {
                            s.forget(&a);
                        } else {
                            let _ = std::fs::remove_file(&a);
                        }
                    }
                    // The file stays, and is asked about the next time Kiln starts.
                    Answer::Cancel => {
                        self.recover.remove(0);
                    }
                    Answer::Waiting => {}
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
            let answer = Dialog::new("Save changes?").main("Save").other("Don't save", "The changes are lost").show(ctx, |ui, _| {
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
                        format!("{n} in Kiln {}", suite::module(id).map_or(id, |m| self.title_of(m)))
                    }
                    _ => self.module.map_or(String::new(), |m| format!("{} in Kiln {}", name, m.title)),
                };
                if matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) && self.module.is_none_or(|_| !others.is_empty()) {
                    ui.label(format!(
                        "Some modules have changes that are not saved. Save them {what}? Each one asks for a name if it has none."
                    ));
                } else {
                    ui.label(format!("{here} has unsaved changes. Save them {what}?"));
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
            });
            match answer {
                Answer::Main => {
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
                Answer::Other(_) => {
                    self.unsaved = None;
                    self.perform(act, ctx);
                }
                Answer::Cancel => {
                    // It was one of several being closed: the rest stays open too.
                    self.tab_closing.clear();
                    if matches!(act, Act::Close) {
                        crate::update::cancel_relaunch();
                    }
                    if let Act::Recover(p) = act {
                        self.recover.insert(0, p);
                    }
                    self.unsaved = None;
                }
                Answer::Waiting => {}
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
    fn show_toast(&mut self, level: Level, msg: String, undo: Option<(&'static str, &'static str)>) {
        let secs = match level {
            Level::Error => 10,
            // Time to read it and reach the button.
            _ if undo.is_some() => 10,
            Level::Warn => 7,
            _ => 4,
        };
        // One with an Undo is the only way back: it stays beside the newer one until its time is over.
        self.toasts.retain(|t| t.undo.is_some() && undo.is_none());
        self.toasts.push(Toast { level, msg, until: Instant::now() + Duration::from_secs(secs), undo });
    }

    pub(super) fn toasts(&mut self, ctx: &egui::Context) {
        super::update_toast(ctx);
        for note in tabs::take_notes() {
            // A note under a standing error waits on the Messages page.
            let error_up = self.toasts.iter().any(|t| t.level == Level::Error && t.msg != note.msg);
            if note.level == Level::Error || note.undo.is_some() || !error_up {
                self.show_toast(note.level, note.msg.clone(), note.undo);
            }
            super::messages::record(&mut self.messages, note, crate::util::time::unix_now());
        }
        if let Some(hint) = tabs::take_hint() {
            self.show_toast(hint.level, hint.msg, hint.undo);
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
                    let mut undo = None;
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
                            if t.undo.is_some() {
                                undo = Some(theme::btn(ui, "Undo"));
                            }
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
                    if let (Some((tab, mail)), Some(button)) = (t.undo, &undo)
                        && button.clicked()
                    {
                        tabs::mailbox::post(tab, mail, String::new());
                        tabs::request_tab(tab);
                        dismiss = Some(i);
                    }
                    let looks = matches!(t.level, Level::Error | Level::Warn);
                    let tip = if looks { "Click to see the full message" } else { "Click to dismiss" };
                    // The click that dismisses covers the words only, or it would take the button's.
                    let words = undo.as_ref().map_or(r.rect, |b| r.rect.with_max_y(b.rect.min.y));
                    let press = ui.interact(words, r.id.with("press"), egui::Sense::click());
                    if crate::theme::kit::name(ui, press, "Message").on_hover_text(tip).clicked() {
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
        self.prefs.open_tabs.clear();
        for m in self.open.iter().filter(|m| suite::file_tabs(m.id) || !suite::is_instance(m.id)) {
            let id = suite::base_id(m.id);
            if !self.prefs.open_tabs.iter().any(|o| o == id) {
                self.prefs.open_tabs.push(id.to_string());
            }
        }
        self.prefs.popped = self.popped.iter().map(|p| p.m.id.to_string()).collect();
        self.prefs.update_channel = crate::update::chosen();
        self.prefs.density = theme::density();
        self.prefs.volume_down = 1.0 - crate::sfx::play::volume();
        self.prefs.muted = crate::sfx::play::muted();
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
        let t = match self.module {
            Some(m) => {
                let project = self.project_name(self.ws.current.as_deref());
                window_words(self.project_path.as_deref(), !m.ext.is_empty(), project, self.dirty_shown, &suite::window_title())
            }
            None => crate::update::app_name().to_string(),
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

/// The window's title in a module: the open file, or the project in a module without a file of its own (Forge, Code), then the module.
pub(super) fn window_words(file: Option<&Path>, has_file: bool, project: Option<String>, unsaved: bool, module: &str) -> String {
    let name = if has_file {
        Some(file.and_then(|p| p.file_name()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string()))
    } else {
        project
    };
    let mark = if unsaved { " \u{2022}" } else { "" };
    name.map_or_else(|| format!("{module}{mark}"), |name| format!("{name}{mark} \u{2014} {module}"))
}
