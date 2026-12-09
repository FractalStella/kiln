use super::*;
use crate::{
    gfx::rig2d::rig::{phys, scene::*},
    theme,
};

#[derive(Default)]
pub struct State {
    pub cam_view: bool,
    pub rig_bone: Option<u32>,
}

pub fn dial(ui: &mut egui::Ui, deg: &mut f32, size: f32) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(size, size), egui::Sense::click_and_drag());
    let c = rect.center();
    let r = size / 2.0 - 3.0;
    let p = ui.painter();
    p.circle_filled(c, r, theme::BACKGROUND);
    p.circle_stroke(c, r, Stroke::new(1.0, if resp.hovered() || resp.dragged() { theme::ACCENT_FILL } else { theme::BORDER }));
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let (s, co) = a.sin_cos();
        p.line_segment([c + vec2(co, -s) * (r - 4.0), c + vec2(co, -s) * r], Stroke::new(1.0, theme::TEXT_MUTED));
    }
    let a = deg.to_radians();
    let tip = c + vec2(a.cos(), -a.sin()) * (r - 3.0);
    p.line_segment([c, tip], Stroke::new(2.0, theme::ACCENT));
    p.circle_filled(tip, 3.5, theme::ACCENT);
    p.circle_filled(c, 2.0, theme::TEXT_SECONDARY);
    if resp.dragged() || resp.clicked() {
        if let Some(m) = resp.interact_pointer_pos() {
            let d = m - c;
            if d.length() > 2.0 {
                let mut nd = (-d.y).atan2(d.x).to_degrees();
                if ui.input(|i| i.modifiers.shift) {
                    nd = (nd / 15.0).round() * 15.0;
                }
                if (nd - *deg).abs() > 1e-3 {
                    *deg = nd;
                    resp.mark_changed();
                }
            }
        }
    }
    resp.on_hover_text("Drag to set the direction (Shift snaps to 15 degrees). 0 = right, 90 = up.")
}

impl Rig2d {
    fn env_now(&self) -> Env {
        let Some(d) = &self.doc else { return Env::default() };
        d.ext.scene.env.at(if self.show_anim() { self.cur_anim() } else { None }, self.t)
    }
    fn env_keyed(&self, name: &str) -> bool {
        self.cur_anim().is_some_and(|a| a.params.get(name).is_some_and(|k| !k.is_empty()))
    }
    fn set_env(&mut self, key: &str, v: f32) {
        if self.mode == Mode::Animate {
            let Some(name) = ENV_KEYS.iter().find(|k| k.0 == key).map(|k| k.1) else { return };
            let Some(aid) = self.ensure_anim() else { return };
            let t = self.t;
            if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                set_key(a.params.entry(name.to_string()).or_default(), t, v);
            }
        } else if let Some(d) = self.doc.as_mut() {
            d.ext.scene.env.set(key, v);
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
    fn env_slider(&mut self, ui: &mut egui::Ui, key: &str, tip: &str, fmt: impl Fn(f64) -> String + 'static) {
        let Some((_, name, label, lo, hi)) = ENV_KEYS.iter().find(|k| k.0 == key).copied() else { return };
        let mut v = self.env_now().get(key);
        let keyed = self.env_keyed(name);
        let anim = self.mode == Mode::Animate;
        let (mut ch, mut done) = (false, false);
        ui.horizontal(|ui| {
            ui.add_sized(
                [108.0, 18.0],
                egui::Label::new(egui::RichText::new(label).color(if keyed { theme::ACCENT } else { theme::TEXT }).small()),
            )
            .on_hover_text(tip);
            ui.spacing_mut().slider_width = 110.0;
            let r = ui
                .add(
                    crate::theme::slider(&mut v, lo..=hi)
                        .custom_formatter(move |n, _| fmt(n))
                        .custom_parser(|s| s.trim().trim_end_matches(['%', '°']).parse::<f64>().ok()),
                )
                .on_hover_text(tip);
            ch = r.changed();
            done = r.drag_stopped() || r.lost_focus();
            if anim
                && crate::theme::small(ui, "Key")
                    .on_hover_text("Record a key for this value at the playhead (shows as a row in the timeline)")
                    .clicked()
            {
                ch = true;
                done = true;
            }
        });
        if ch {
            self.set_env(key, v);
        }
        if done {
            self.commit();
        }
    }
    fn env_dial(&mut self, ui: &mut egui::Ui, key: &str, label: &str) {
        let Some((_, name, _, _, _)) = ENV_KEYS.iter().find(|k| k.0 == key).copied() else { return };
        let mut v = self.env_now().get(key);
        let keyed = self.env_keyed(name);
        let anim = self.mode == Mode::Animate;
        let (mut ch, mut done) = (false, false);
        ui.horizontal(|ui| {
            ui.add_sized(
                [108.0, 18.0],
                egui::Label::new(egui::RichText::new(label).color(if keyed { theme::ACCENT } else { theme::TEXT }).small()),
            );
            let r = dial(ui, &mut v, 54.0);
            ch |= r.changed();
            done |= r.drag_stopped() || r.clicked();
            ui.vertical(|ui| {
                let r = ui.add(crate::theme::drag_value(&mut v).speed(1.0).range(-180.0..=180.0).suffix("°"));
                ch |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
                if anim && crate::theme::small(ui, "Key").on_hover_text("Record a key for this angle at the playhead").clicked() {
                    ch = true;
                    done = true;
                }
            });
        });
        if ch {
            self.set_env(key, v);
        }
        if done {
            self.commit();
        }
    }
    fn env_flag(&mut self, ui: &mut egui::Ui, text: &str, tip: &str, get: fn(&Env) -> bool, set: fn(&mut Env, bool)) {
        let Some(d) = &self.doc else { return };
        let mut on = get(&d.ext.scene.env);
        if ui.checkbox(&mut on, text).on_hover_text(tip).changed() {
            if let Some(d) = self.doc.as_mut() {
                set(&mut d.ext.scene.env, on);
            }
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
            self.commit();
        }
    }

    pub(super) fn wind_panel(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_none() {
            ui.weak("Open a file first.");
            return;
        }
        ui.set_min_width(330.0);
        ui.label(egui::RichText::new("Wind").size(crate::theme::text::SMALL).extra_letter_spacing(1.4).color(theme::TEXT_MUTED));
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Pushes every bone with Simulate on. Bone wind adds to it.");
        self.env_flag(
            ui,
            "Wind on",
            "Switch the global wind (and the global gravity below) off without losing the settings",
            |e| e.on,
            |e, v| e.on = v,
        );
        self.env_slider(ui, "strength", "Wind force. 0 = calm. Same units as a bone's own wind force.", |n| format!("{n:.0}"));
        self.env_dial(ui, "dir", "Direction");
        let mut sp = self.env_now().speed;
        let mut seed = self.env_now().seed;
        ui.horizontal(|ui| { ui.add_sized([108.0, 18.0], egui::Label::new(egui::RichText::new("Wind speed").small())).on_hover_text("Gusts per second (snapped to whole cycles per loop in looping clips so the loop is seamless). Not keyable: changing the pace mid-clip would jump the phase.");
            ui.spacing_mut().slider_width = 110.0; let r = ui.add(crate::theme::slider(&mut sp, 0.05..=4.0).custom_formatter(|n, _| format!("{n:.2} Hz")).custom_parser(|s| s.trim().trim_end_matches("Hz").trim().parse::<f64>().ok()));
            if r.changed() { if let Some(d) = self.doc.as_mut() { d.ext.scene.env.speed = sp; } bump_rev(); self.dirty = true; self.refresh_pose(); } if r.drag_stopped() || r.lost_focus() { self.commit(); } });
        self.env_slider(ui, "turbulence", "Irregularity of the gusting: 0 = steady sine, 1 = very uneven", |n| format!("{n:.2}"));
        self.env_slider(ui, "gust", "Occasional strong gust spikes on top of the base wind (0 = none)", |n| format!("{n:.2}"));
        ui.horizontal(|ui| {
            ui.add_sized([108.0, 18.0], egui::Label::new(egui::RichText::new("Seed").small()))
                .on_hover_text("Different seeds give a different but repeatable gust pattern");
            let r = ui.add(crate::theme::drag_value(&mut seed).speed(0.1).range(0.0..=1000.0).max_decimals(1));
            if r.changed() {
                if let Some(d) = self.doc.as_mut() {
                    d.ext.scene.env.seed = seed;
                }
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
            }
            if r.drag_stopped() || r.lost_focus() {
                self.commit();
            }
            if crate::theme::small(ui, "Random").clicked() {
                let n = (self.t * 977.0 + seed * 13.0 + 7.0) % 97.0;
                if let Some(d) = self.doc.as_mut() {
                    d.ext.scene.env.seed = (n * 10.0).round() / 10.0;
                }
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
                self.commit();
            }
        });
        ui.separator();
        ui.label(egui::RichText::new("Gravity").size(crate::theme::text::SMALL).extra_letter_spacing(1.4).color(theme::TEXT_MUTED));
        self.env_flag(
            ui,
            "Global gravity on",
            "Adds a pull in the chosen direction to every simulated bone",
            |e| e.gravity_on,
            |e, v| e.gravity_on = v,
        );
        self.env_slider(
            ui,
            "gravity",
            "Strength of the global pull added to every simulated bone (0 = none). Same units as a bone's own gravity.",
            |n| format!("{n:.0}"),
        );
        self.env_dial(ui, "gravity_dir", "Direction");
        self.env_slider(
            ui,
            "gravity_mul",
            "Multiplies the gravity set on each bone (1 = unchanged, 0 = bones ignore their own gravity)",
            |n| format!("x {n:.2}"),
        );
        ui.separator();
        let (on, total) = self.doc.as_ref().map_or((0, 0), |d| (d.bones.iter().filter(|b| b.phys.active()).count(), d.bones.len()));
        ui.label(
            egui::RichText::new(format!("{on} of {total} bones simulate and feel the wind. Exports bake it in."))
                .small()
                .color(if on > 0 { theme::TEXT_SECONDARY } else { theme::ACCENT }),
        );
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Simulate all bones").on_hover_text("Turn physics on for every bone that does not simulate yet (jiggle with default settings); bones already set up keep their settings").clicked() {
                if let Some(d) = self.doc.as_mut() { for b in d.bones.iter_mut().filter(|b| !b.phys.on) { b.phys = phys::BonePhys { on: true, ..Default::default() }; } }
                bump_rev(); self.dirty = true; self.refresh_pose(); self.commit(); }
            if crate::theme::btn(ui, "Preview wind").on_hover_text("Play the animation (a clip is created when there is none) to see the wind move the bones. Physics previews while playing or in Animate mode.").clicked() {
                self.x.phys_on = true; self.ensure_anim(); self.playing = true; self.dirty = true; }
            if self.cur_anim().is_some_and(|a| a.params.keys().any(|k| k.starts_with("env:"))) && crate::theme::btn_any(ui, crate::theme::danger("Clear wind keys")).on_hover_text("Remove the wind / gravity keys of the current clip").clicked() {
                if let Some(a) = self.anim_mut() { a.params.retain(|k, _| !k.starts_with("env:")); } bump_rev(); self.dirty = true; self.refresh_pose(); self.commit(); }
        });
        if self.mode == Mode::Animate {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Gold,
                "Animate: moving a slider records a key at the playhead; keyed values show as rows in the timeline.",
            );
        } else {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Gold,
                "Setup edits the base values. Switch to Animate (Tab) to key them over time.",
            );
        }
    }
}
