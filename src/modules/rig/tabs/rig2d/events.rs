//! The Events panel: the clip's sound events as a list (the same events as the timeline's Sounds lane, and what exports
//! carry as the clip's events). Rig has no other kind of event.
use super::*;
use crate::sfx::ui::{LaneOut, add_rows, event_settings, poll_import};
use crate::theme::{self, size, text};
use crate::ui::{menu, tree_list};

const LOCKED: &str = "Setup edits the rest pose. Press Tab to animate";

/// The frame and time an event plays at, as its row says it.
pub(super) fn when(t: f32, fps: f32) -> String {
    format!("frame {} \u{b7} {t:.2} s", (t * fps.max(1.0)).round() as i64)
}

/// The places in `events` in the order they play.
pub(super) fn in_order(events: &[crate::sfx::SfxEvent]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..events.len()).collect();
    order.sort_by(|a, b| events[*a].t.total_cmp(&events[*b].t));
    order
}

impl Rig2d {
    /// Keeps what a list or the lane did to the clip's sounds, as one undo step once it is finished.
    pub(super) fn set_sounds(&mut self, sounds: Vec<crate::sfx::SfxEvent>, out: LaneOut) {
        if out.changed {
            if let Some(a) = self.anim_mut() {
                a.sfx = sounds;
            }
            self.dirty = true;
        }
        if out.commit {
            self.commit();
        }
    }

    pub(super) fn events_panel(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_none() {
            theme::empty_note(ui, "volume", "No rig open", "Open a file first");
            return;
        }
        let Some((mut sounds, length, fps)) = self.cur_anim().map(|a| (a.sfx.clone(), a.length, a.fps)) else {
            theme::empty_note(ui, "volume", "No animation yet", "Events belong to a clip. Make one in the timeline");
            return;
        };
        let locked = self.mode == Mode::Setup;
        let names = crate::sfx::bank().names();
        let mut out = LaneOut::default();
        let mut go_to = None;
        poll_import(&mut sounds, length, fps, &mut self.x.sfx_lane, &mut out);
        let t = self.t;
        let lane = &mut self.x.sfx_lane;
        theme::enabled_group(ui, !locked, LOCKED, |ui| {
            menu::named(ui, "plus", "Add a sound", |ui| {
                ui.label(egui::RichText::new(format!("At {}", when(t, fps))).small().weak());
                if add_rows(ui, &mut sounds, t, &names, lane, &mut out) {
                    ui.close();
                }
            });
        });
        ui.add_space(size::GAP_S);
        if sounds.is_empty() {
            theme::empty_note(
                ui,
                "volume",
                "No events in this clip",
                "An event plays a sound at a frame, here and in the exported Godot scene. Videos and pictures have no sound.",
            );
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in in_order(&sounds) {
                // A row above may have deleted one.
                let Some(e) = sounds.get(i) else { break };
                let (id, at) = (e.id, e.t);
                let name = names.iter().find(|n| n.0 == e.sound).map_or("(missing)", |n| n.1.as_str());
                let chosen = lane.sel == Some(id);
                let row = tree_list::Row::new(egui::Id::unique(("rig_event", id)), name).selected(chosen);
                let shown = row.show(ui, |ui, part| match part {
                    tree_list::Part::Picture => {
                        let (r, _) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), egui::Sense::hover());
                        theme::glyph(ui.painter(), "volume", r.center(), theme::TEXT_MUTED);
                    }
                    tree_list::Part::Marks => {
                        ui.label(egui::RichText::new(when(at, fps)).size(text::SMALL).color(theme::TEXT_MUTED));
                    }
                    tree_list::Part::Eye | tree_list::Part::Name => {}
                });
                if shown.row.clicked() {
                    lane.sel = Some(id);
                    crate::sfx::play::event(&sounds[i]);
                    go_to = (!locked).then_some(at);
                }
                if chosen {
                    egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = size::GAP_S;
                        theme::enabled_group(ui, !locked, LOCKED, |ui| {
                            event_settings(ui, &mut sounds, i, &names, length, fps, lane, &mut out);
                        });
                    });
                }
            }
        });
        self.set_sounds(sounds, out);
        if let Some(t) = go_to {
            self.set_playhead(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/events/tests.rs"]
mod tests;
