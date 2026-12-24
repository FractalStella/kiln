//! The Animation panel: keyframes of the picked figure, saved clips, and the settings of the exported files.
use super::*;
use crate::gfx::gfx3d::humanoid::clips::ClipState;

/// Runs `f` on the saved poses and clips, reading them from disk the first time.
pub(super) fn with_clips<R>(f: impl FnOnce(&mut ClipState) -> R) -> R {
    let mut held = clips::STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let st = held.get_or_insert_with(Default::default);
    if !st.loaded {
        (st.poses, st.clips) = clips::load_all();
        st.loaded = true;
        st.from = clips::library_folder();
    }
    f(st)
}

/// Writes the library to disk and says how it went.
pub(super) fn save_library(st: &mut ClipState, done: String) {
    st.msg = match clips::save_all(&st.poses, &st.clips) {
        Ok(()) => done,
        Err(why) => format!("{why:#}"),
    };
}

impl Pose {
    /// Plays the clip on the picked figure, whether or not the panel is in sight.
    pub(super) fn play(&mut self, ctx: &egui::Context) {
        let Some(k) = self.figure_picked() else { return };
        let Some(p) = self.sc_mut().props.get_mut(k) else { return };
        with_clips(|st| {
            // Stop is only offered for two keys or more.
            st.playing &= st.keys.len() > 1;
            if !st.playing {
                p.sway = [0.0; 3];
                return;
            }
            let length = st.keys.last().map_or(0.0, |k| k.0);
            st.t += ctx.input(|i| i.stable_dt).min(0.1);
            if st.t > length {
                st.t = 0.0;
            }
            if let Some(shown) = clips::pose_at(&st.keys, st.t) {
                p.pose = shown;
            }
            if let Some(h) = figures::body_of(p)
                && let Some(before) = clips::pose_at(&st.keys, (st.t - 0.09).max(0.0))
            {
                p.sway = look::detail::lag(p, h, &before);
            }
            ctx.request_repaint();
        });
    }

    pub(super) fn animation_panel(&mut self, ui: &mut egui::Ui) {
        let Some(k) = self.figure_picked() else {
            theme::empty_note(ui, "pose", "No figure picked", "Pick a figure to key its pose");
            return;
        };
        let mut todo = vec![];
        let p = &mut self.sc_mut().props[k];
        with_clips(|st| {
            if ui
                .add(crate::theme::kit::Button::new("Take clips from a model…"))
                .on_hover_text("Moves another character's animations (.glb, .vrm) onto this figure")
                .clicked()
            {
                todo.push("clip_from_model");
            }
            let length = st.keys.last().map_or(0.0, |k| k.0);
            if st.keys.len() > 1 {
                ui.horizontal(|ui| {
                    if crate::theme::btn_any(ui, if st.playing { "Stop" } else { "Play clip" }).clicked() {
                        st.playing = !st.playing;
                        if st.playing {
                            st.t = 0.0;
                        }
                    }
                    let scrub = ui.add(theme::slider(&mut st.t, 0.0..=length).text("Time"));
                    if scrub.changed() {
                        st.playing = false;
                        if let Some(shown) = clips::pose_at(&st.keys, st.t) {
                            p.pose = shown;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add(theme::drag_value(&mut st.t).range(0.0..=600.0).speed(0.05).suffix(" s"));
                if crate::theme::btn(ui, "Key this pose").on_hover_text("Add a keyframe at this time").clicked() {
                    let mut v = p.pose.clone();
                    v.resize(17, [0.0; 3]);
                    st.keys.retain(|k| (k.0 - st.t).abs() > 1e-4);
                    st.keys.push((st.t, v));
                    st.keys = clips::clean(&st.keys);
                    st.t += 0.5;
                }
            });
            let mut kdel: Option<usize> = None;
            for (i, (t, pose)) in st.keys.clone().iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{t:.2} s")).monospace().size(crate::theme::text::BODY));
                    if crate::theme::small(ui, "Go").on_hover_text("Show this key").clicked() {
                        p.pose = pose.clone();
                    }
                    if crate::theme::icon_btn(ui, "delete", "Delete this key").clicked() {
                        kdel = Some(i);
                    }
                });
            }
            if let Some(i) = kdel {
                st.keys.remove(i);
            }
            ui.horizontal(|ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut st.clip_name).hint_text("Clip name").desired_width(160.0));
                if crate::theme::btn(ui, "Save clip").clicked() && !st.clip_name.trim().is_empty() && !st.keys.is_empty() {
                    st.clips.insert(st.clip_name.trim().to_string(), st.keys.clone());
                    let done = format!("Saved clip {}", st.clip_name.trim());
                    save_library(st, done);
                }
            });
            let names: Vec<String> = st.clips.keys().cloned().collect();
            ui.horizontal_wrapped(|ui| {
                for n in &names {
                    if crate::theme::small(ui, n).on_hover_text("Load this clip").clicked()
                        && let Some(k) = st.clips.get(n)
                    {
                        st.keys = k.clone();
                        st.clip_name = n.clone();
                    }
                }
            });
            crate::theme::kit::Fold::new("Export settings").id_salt("pose_export_settings").show(ui, |ui| {
                let mut o = glbfig::options();
                let before = o.clone();
                crate::theme::kit::switch(
                    ui,
                    &mut o.bake,
                    "Bake every frame",
                    "Samples the animation at a fixed frame rate instead of only the keys",
                );
                if o.bake {
                    ui.horizontal(|ui| {
                        ui.label("Frames per second");
                        ui.add(crate::theme::kit::DragValue::new(&mut o.fps).range(5..=120));
                    });
                    crate::theme::kit::switch(ui, &mut o.smooth, "Ease in and out between keys", "");
                }
                crate::theme::kit::switch(
                    ui,
                    &mut o.collision,
                    "Collision capsule",
                    "Adds a capsule the engine turns into a collision shape",
                );
                ui.separator();
                ui.label(egui::RichText::new("VRM details").small().color(theme::TEXT_MUTED));
                ui.horizontal(|ui| {
                    ui.label("Author");
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut o.author).desired_width(140.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Licence link");
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut o.licence_url)
                            .hint_text("https://vrm.dev/licenses/1.0/")
                            .desired_width(160.0),
                    );
                });
                for (label, value, choices) in [
                    ("Who may use it", &mut o.avatar, &["onlyAuthor", "onlySeparatelyLicensedPerson", "everyone"][..]),
                    ("Commercial use", &mut o.commercial, &["personalNonProfit", "personalProfit", "corporation"][..]),
                    ("Changes", &mut o.modification, &["prohibited", "allowModification", "allowModificationRedistribution"][..]),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        crate::theme::kit::ComboBox::from_id_salt(("vrm_meta", label)).selected_text(value.as_str()).show_ui(ui, |ui| {
                            for c in choices {
                                if crate::theme::kit::selectable_label(ui, value == c, *c).clicked() {
                                    *value = c.to_string();
                                }
                            }
                        });
                    });
                }
                crate::theme::kit::switch(ui, &mut o.credit, "Credit required", "");
                crate::theme::kit::switch(ui, &mut o.redistribute, "Others may share the file", "");
                if o != before {
                    glbfig::set_options(&o);
                }
            });
            if ui
                .add_enabled(!st.keys.is_empty(), crate::theme::kit::Button::new("Send to Animate"))
                .on_hover_text("Opens this figure with the clip in Model, ready to animate")
                .on_disabled_hover_text("Add keyframes first")
                .clicked()
            {
                todo.push("clip_animate");
            }
            if !st.msg.is_empty() {
                ui.label(egui::RichText::new(&st.msg).small().color(theme::TEXT_MUTED));
            }
        });
        self.todo.extend(todo);
    }
}
