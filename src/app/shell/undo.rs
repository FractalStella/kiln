use super::*;

#[derive(Default)]
pub(super) struct ShellUndo {
    pub(super) seen: Option<u64>,
    pub(super) cur: Option<(u64, Vec<(String, Vec<u8>)>)>,
    pub(super) undo: Vec<Vec<(String, Vec<u8>)>>,
    pub(super) redo: Vec<Vec<(String, Vec<u8>)>>,
}

impl Shell {
    pub(crate) fn undo_redo(&mut self, ctx: &egui::Context, redo: bool) {
        ctx.request_repaint();
        let i = self.cur;
        if self.tabs[i].undo_step(redo) {
            return;
        }
        if self.tabs[i].shell_undo() {
            self.shell_step(i, if redo { 1 } else { -1 });
            return;
        }
        self.send_keys = Some(if redo { egui::Modifiers::COMMAND | egui::Modifiers::SHIFT } else { egui::Modifiers::COMMAND });
    }

    pub(super) fn shell_undo_tick(&mut self, ctx: &egui::Context) {
        let i = self.cur;
        if !self.tabs[i].shell_undo() {
            return;
        }
        let typing = ctx.text_edit_focused();
        let (z, y) = if typing {
            (false, false)
        } else {
            let redo_z = take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
            let undo = take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Z);
            (undo, redo_z || take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Y))
        };
        let z = crate::modules::take_undo_request() || z;
        let settled = ctx.input(|inp| {
            inp.pointer.any_released()
                || inp.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: false, .. }))
                || (self.frame % 30 == 0 && !inp.pointer.any_down())
        });
        let first = self.sundo.get(&i).is_none_or(|s| s.cur.is_none());
        let revision = self.tabs[i].revision().filter(|r| *r != 0);
        let unchanged = !first && revision.is_some() && self.sundo.get(&i).is_some_and(|s| s.seen == revision);
        if (settled && !unchanged) || z || y || first {
            let mut cx = cx!(self, 0.0);
            let e = self.tabs[i].undo_entries(&mut cx);
            let h = canon_fingerprint(&e);
            let st = self.sundo.entry(i).or_default();
            st.seen = revision;
            match &st.cur {
                None => st.cur = Some((h, e)),
                Some((ch, _)) if *ch != h => {
                    let old = st.cur.replace((h, e)).unwrap().1;
                    st.undo.push(old);
                    st.redo.clear();
                    let mut b: usize = st.undo.iter().map(|s| s.iter().map(|x| x.1.len()).sum::<usize>()).sum();
                    while st.undo.len() > 1 && (st.undo.len() > 100 || b > 64 << 20) {
                        b -= st.undo.remove(0).iter().map(|x| x.1.len()).sum::<usize>();
                    }
                }
                _ => {}
            }
        }
        let step = if z {
            -1
        } else if y {
            1
        } else {
            0
        };
        if step != 0 {
            self.shell_step(i, step);
        }
    }

    pub(super) fn shell_step(&mut self, i: usize, step: i32) {
        let st = self.sundo.entry(i).or_default();
        let next = if step < 0 { st.undo.pop() } else { st.redo.pop() };
        let Some(next) = next else {
            notify(Level::Info, if step < 0 { "Nothing to undo" } else { "Nothing to redo" });
            return;
        };
        if let Some((_, cur)) = st.cur.take() {
            if step < 0 {
                st.redo.push(cur);
            } else {
                st.undo.push(cur);
            }
        }
        st.cur = Some((canon_fingerprint(&next), next.clone()));
        let map: HashMap<String, Vec<u8>> = next.into_iter().collect();
        let mut cx = cx!(self, 0.0);
        self.tabs[i].undo_restore(&map, &mut cx);
        if let Some(st) = self.sundo.get_mut(&i) {
            st.seen = None;
        }
    }
}

impl Shell {
    pub(super) fn autosave_tick(&mut self, ctx: &egui::Context) {
        self.poll_save(false);
        self.poll_autosave(false);
        // On Home no module is shown, so there is no baseline, but the open ones may hold unsaved work.
        let settled = self.module.is_none() || self.baseline.is_some() || !self.popped.is_empty();
        if self.session.is_some()
            && self.save_job.is_none()
            && self.save_wanted.is_none()
            && settled
            && self.autosave_at.elapsed() >= AUTOSAVE_EVERY
        {
            self.autosave_when_ready(ctx);
        }
        // Kiln draws nothing while nobody touches it: without this, what was done last before a pause is never copied.
        if self.session.is_some() {
            ctx.request_repaint_after(AUTOSAVE_EVERY.saturating_sub(self.autosave_at.elapsed()).max(Duration::from_secs(1)));
        }
    }

    /// Starts an autosave that is due once nothing is being drawn and the tabs have copied what they need for it.
    fn autosave_when_ready(&mut self, ctx: &egui::Context) {
        let windows = self.popped.iter().map(|p| pop_vid(p.m.id)).chain([egui::ViewportId::ROOT]);
        if windows.into_iter().any(|w| ctx.input_for(w, |i| i.pointer.any_down())) {
            self.pressed_at = Instant::now();
        }
        let waited = self.autosave_at.elapsed() >= AUTOSAVE_EVERY + AUTOSAVE_PATIENCE;
        let rest = AUTOSAVE_REST.saturating_sub(self.pressed_at.elapsed());
        if !waited && !rest.is_zero() {
            // What was copied for it is being drawn over.
            self.shared.autosave.soon = false;
            ctx.request_repaint_after(rest);
            return;
        }
        let copying = std::mem::take(&mut self.shared.autosave.copying);
        let told = self.shared.autosave.soon;
        if !waited && (copying || !told) && (told || !self.dirty_modules().is_empty()) {
            self.shared.autosave.soon = true;
            ctx.request_repaint();
            return;
        }
        self.autosave();
        self.shared.autosave.soon = false;
        self.autosave_at = Instant::now();
    }

    pub(super) fn popped_windows(&mut self, ctx: &egui::Context, dt: f32) {
        #[cfg(test)]
        if crate::dev_env("KILN_MONKEY_NO_WINDOWS").is_ok() {
            self.popped.clear();
        }
        let list: Vec<(&'static Module, [f32; 2])> = self.popped.iter().map(|p| (p.m, p.size)).collect();
        for (m, size) in list {
            let b = egui::ViewportBuilder::default()
                .with_title(format!("{} \u{2014} Kiln", m.title))
                .with_inner_size(size)
                .with_min_inner_size([480.0, 320.0]);
            let dock = ctx.show_viewport_immediate(pop_vid(m.id), b, |ui, _| {
                let dock = self.popped_ui(ui, m, dt);
                crate::ui::usage::collect(ui.ctx(), suite::base_id(m.id));
                crate::platform::tablet::watch_popped();
                crate::platform::tablet::hide_pointer(ui.ctx());
                dock
            });
            if dock {
                self.dock(m.id, true);
            }
        }
    }

    pub(super) fn popped_ui(&mut self, ui: &mut egui::Ui, m: &'static Module, dt: f32) -> bool {
        let ctx = ui.ctx().clone();
        let Some(k) = self.popped.iter().position(|p| p.m.id == m.id) else { return true };
        crate::wallpaper::paint_base(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Act::CloseTab(m.id), &ctx);
            ctx.request_repaint();
            return false;
        }
        if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
            if r.width() >= 320.0 && r.height() >= 240.0 {
                self.prefs.popped_size.insert(m.id.to_string(), [r.width().round(), r.height().round()]);
            }
        }
        {
            let p = &mut self.popped[k];
            release_focus(&ctx, &mut p.last_focus, &mut p.focus_by_key);
        }
        let busy = self.unsaved.is_some() || !self.recover.is_empty();
        let mut dock = false;
        let mut close = false;
        let mut new_file = false;
        self.with_module(m, |s| {
            if !s.touched && s.baseline.is_some() && super::acted(&ctx) {
                s.touched = true;
            }
            if !busy {
                for p in ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>()) {
                    s.drop_popped(m, p);
                }
            }
            let has_file = !m.ext.is_empty();
            let game_keys = tabs::raw_keys_focused(&ctx) || crate::ui::shortcuts_window::recording(&ctx);
            if !game_keys {
                crate::ui::keymap::answer_fullscreen(&ctx);
            }
            let (kss, ks, kf1) = if game_keys {
                (false, false, false)
            } else {
                (
                    has_file && take_key(&ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::S),
                    has_file && take_key(&ctx, egui::Modifiers::COMMAND, egui::Key::S),
                    take_key(&ctx, egui::Modifiers::NONE, egui::Key::F1),
                )
            };
            if !busy && has_file {
                if kss {
                    s.save_project(&ctx, true);
                } else if ks {
                    s.save_pressed(&ctx);
                }
            }
            if !game_keys && take_key(&ctx, egui::Modifiers::COMMAND, egui::Key::W) {
                close = true;
            }
            let claims_new = s.tabs_of(m).iter().any(|i| s.tabs[*i].claims_new_key());
            if !game_keys && shell_takes_new_key(has_file, claims_new) && take_key(&ctx, egui::Modifiers::COMMAND, egui::Key::N) {
                new_file = true;
            }
            if kf1 {
                s.toggle_help();
            }
            if !game_keys && take_key(&ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P) {
                dock = true;
            }
            crate::ui::files::place::window_for(&ctx, |asked| suite::base_id(m.id) == asked);
            let dirty = s.popped[k].dirty_shown;
            egui::Panel::top("pop_head")
                .exact_size(40.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::NONE.fill(HEADER).inner_margin(egui::Margin::symmetric(10, 0)))
                .show(ui, |ui| {
                    let full = ui.max_rect();
                    ui.painter().line_segment(
                        [full.left_bottom() - vec2(0.0, 0.5), full.right_bottom() - vec2(0.0, 0.5)],
                        egui::Stroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 60)),
                    );
                    ui.horizontal_centered(|ui| {
                        let (br, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        hearth::mark(ui.painter(), m.id, br.center(), 0.45, hearth::glaze(m.id));
                        ui.label(egui::RichText::new(m.title).strong().color(theme::TEXT));
                        let idx = s.tabs_of(m);
                        if idx.len() > 1 {
                            ui.add_space(10.0);
                            let titles: Vec<String> = idx.iter().map(|i| tab_title(s.tabs[*i].id()).to_string()).collect();
                            let items: Vec<(usize, &str, &str)> =
                                idx.iter().zip(titles.iter()).map(|(i, t)| (*i, t.as_str(), tab_blurb(s.tabs[*i].id()))).collect();
                            let mut cur = s.cur;
                            if theme::segmented(ui, &mut cur, &items) {
                                s.cur = cur;
                            }
                        }
                        // The module's menus live in the main window's top bar (Tab::menus); a popped-out module
                        // keeps them on this menu button.
                        let cur = s.cur;
                        if s.tabs[cur].loaded() {
                            ui.add_space(theme::size::GAP_M);
                            crate::ui::menu::icon(ui, "menu", &format!("{} menu", tab_title(s.tabs[cur].id())), |ui| {
                                let mut cx = cx!(s, 0.0);
                                if s.tabs[cur].has_file_items() {
                                    crate::ui::menu::sub(ui, "folder", "File", |ui| s.tabs[cur].file_items(ui, &mut cx));
                                }
                                s.edit_menu(ui, m, &ctx, busy);
                                let mut cx = cx!(s, 0.0);
                                s.tabs[cur].menus(ui, &mut cx);
                            });
                            let mut cx = cx!(s, 0.0);
                            s.tabs[cur].bar_middle(ui, &mut cx);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            // Its main action, as at the end of the main window's top bar.
                            let cur = s.cur;
                            if s.tabs[cur].loaded() {
                                let mut cx = cx!(s, 0.0);
                                s.tabs[cur].bar_end(ui, &mut cx);
                                ui.add_space(theme::size::GAP_M);
                            }
                            if theme::quiet_button(ui, "Dock back", "Put this module back into the main window").clicked() {
                                dock = true;
                            }
                            if theme::quiet_button(
                                ui,
                                "Close",
                                "Close this module (Ctrl+W); you are asked to save first if it has unsaved changes",
                            )
                            .clicked()
                            {
                                close = true;
                            }
                            if has_file {
                                ui.add_space(6.0);
                                if ui
                                    .add_enabled(!busy, crate::theme::kit::Button::new(egui::RichText::new("Save").strong()))
                                    .on_disabled_hover_text("Wait until the current job is done")
                                    .on_hover_text("Save this module's file (Ctrl+S here)")
                                    .clicked()
                                {
                                    s.save_pressed(&ctx);
                                }
                            }
                            // No tab stands in this window, so these words are its one unsaved mark.
                            let words = top_bar::file_words(s.project_path.as_deref(), has_file, dirty);
                            let place = top_bar::quiet_place(ui, top_bar::file_width(full.width()), &words);
                            if place.is_some_and(|r| r.clicked()) && has_file && !busy {
                                s.save_pressed(&ctx);
                            }
                        });
                    });
                });
            s.shared.sync_events();
            let cur = s.cur;
            let crashed = s.popped[k].crashed.clone();
            let (mut crash_now, mut card) = (false, 0u8);
            {
                let mut cx = cx!(s, dt);
                let all = &mut s.tabs;
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BACKGROUND)).show(ui, |ui| match &crashed {
                    Some(msg) => card = crash_card(ui, tab_title(all[cur].id()), msg),
                    None => {
                        let tab = &mut all[cur];
                        tabs::set_current_tab(tab.id());
                        crash_now =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::modules::show_tab(tab.as_mut(), ui, &mut cx)))
                                .is_err();
                    }
                });
            }
            if crashed.is_none() && !crash_now {
                s.shell_undo_tick(&ctx);
            }
            if crash_now {
                let msg = LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_else(|| "unknown error".into());
                s.popped[k].crashed = Some(msg);
                s.autosave_now(true);
                notify(
                    Level::Error,
                    format!(
                        "{} hit a problem. Your project was saved for recovery; the other workspaces keep working.",
                        tab_title(s.tabs[cur].id())
                    ),
                );
            }
            match card {
                1 => s.popped[k].crashed = None,
                2 => {
                    s.tabs[cur] = s.fresh_tab(cur);
                    s.popped[k].crashed = None;
                }
                _ => {}
            }
            s.shared.sync_events();
            tabs::set_current_tab("");
            if s.baseline.is_none() && s.frame >= s.baseline_frame {
                s.baseline = Some(s.current_fp(true));
            }
            if s.popped[k].dirty_at.elapsed() > Duration::from_millis(700) {
                s.popped[k].dirty_at = Instant::now();
                s.popped[k].dirty_shown = s.dirty(false);
            }
        });
        if close {
            self.request(Act::CloseTab(m.id), &ctx);
            ctx.request_repaint();
            return false;
        }
        if new_file && !busy {
            self.request(Act::NewIn(m.id), &ctx);
        }
        if self.unsaved_popped() == Some(m.id) {
            self.unsaved_window(&ctx);
        }
        self.toasts(&ctx);
        dock
    }
}
