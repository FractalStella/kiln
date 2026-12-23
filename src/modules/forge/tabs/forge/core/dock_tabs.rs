use super::*;
use eframe::egui::Color32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Family {
    Files,
    Animate,
    Tiles,
    Audio,
    Output,
    Changes,
}

pub(super) const FAMILIES: [(Family, &str, &str); 6] = [
    (Family::Files, "Files", "Scenes, pictures, models, sounds, scripts, cast and moments  Ctrl+Space"),
    (Family::Animate, "Animate", "Timelines, state maps and sprite frames"),
    (Family::Tiles, "Tiles", "Make a tile set from a picture and paint tiles"),
    (Family::Audio, "Audio", "Buses, volume and effects"),
    (Family::Output, "Output", "Messages, problems, the debugger and speed"),
    (Family::Changes, "Changes", "Changes and commits"),
];

pub(super) fn family_of(bottom: Bottom) -> Family {
    match bottom {
        Bottom::Library => Family::Files,
        Bottom::Anim | Bottom::States | Bottom::Frames => Family::Animate,
        Bottom::Tiles => Family::Tiles,
        Bottom::Audio => Family::Audio,
        Bottom::Output | Bottom::Problems | Bottom::Debug | Bottom::Profiler => Family::Output,
        Bottom::Git => Family::Changes,
    }
}

pub(super) fn members(family: Family) -> &'static [(Bottom, &'static str, &'static str)] {
    match family {
        Family::Animate => &[
            (Bottom::Anim, "Timeline", "AnimationPlayer timelines and curves"),
            (Bottom::States, "States", "Edit the states of an AnimationTree"),
            (Bottom::Frames, "Sprite frames", "Sprite animations from a sprite sheet"),
        ],
        Family::Output => &[
            (Bottom::Output, "Messages", "Engine and game output"),
            (Bottom::Problems, "Problems", "Script errors and warnings"),
            (Bottom::Debug, "Debugger", "Breakpoints, call stack, variables, the running game"),
            (Bottom::Profiler, "Speed", "Frame time, draw calls, memory and watches while the game runs"),
        ],
        _ => &[],
    }
}

pub(super) fn open(family: Family, current: Bottom, last: &[Bottom; 2]) -> Bottom {
    if family_of(current) == family {
        return current;
    }
    match family {
        Family::Files => Bottom::Library,
        Family::Animate => {
            if family_of(last[0]) == family {
                last[0]
            } else {
                Bottom::Anim
            }
        }
        Family::Tiles => Bottom::Tiles,
        Family::Audio => Bottom::Audio,
        Family::Output => {
            if family_of(last[1]) == family {
                last[1]
            } else {
                Bottom::Output
            }
        }
        Family::Changes => Bottom::Git,
    }
}

fn family_tint(family: Family) -> Color32 {
    match family {
        Family::Files => crate::theme::WARNING,
        Family::Animate => crate::theme::GROUP_4,
        Family::Tiles => crate::theme::GROUP_7,
        Family::Audio => crate::theme::INFO,
        Family::Output => crate::theme::GROUP_6,
        Family::Changes => crate::theme::GROUP_2,
    }
}

pub(super) fn family_glyph(family: Family) -> (&'static str, Color32) {
    let glyph = match family {
        Family::Files => "folder",
        Family::Animate => "animate",
        Family::Tiles => "grid",
        Family::Audio => "music",
        Family::Output => "rows_compact",
        Family::Changes => "git",
    };
    (glyph, family_tint(family))
}

impl Engine {
    pub(super) fn error_count(&self) -> usize {
        let checked: usize = self.project_diags.iter().filter(|(_, d)| !d.warn).count();
        let logged: usize = self
            .host
            .as_ref()
            .and_then(|host| host.log.lock().ok().map(|log| log.iter().filter(|line| line.contains("SCRIPT ERROR")).count()))
            .unwrap_or(0);
        checked + logged
    }

    pub(super) fn dock_tabs(&mut self, ui: &mut egui::Ui) {
        let errors = self.error_count();
        let active = family_of(self.bottom);
        let mut picked: Option<Family> = None;
        crate::ui::tabs::strip(ui, |ui| {
            let tabs = FAMILIES.map(|(family, name, tip)| {
                let count = if family == Family::Output { errors } else { 0 };
                crate::ui::tabs::Panel { name, count, alert: true, tip }
            });
            let at = FAMILIES.iter().position(|(family, _, _)| *family == active).unwrap_or(0);
            if let Some(i) = crate::ui::tabs::panel_tabs(ui, &tabs, at) {
                picked = Some(FAMILIES[i].0);
            }
            if active == Family::Animate {
                let spare = ui.available_size_before_wrap().x - 372.0;
                if spare > 8.0 {
                    ui.add_space(spare);
                    self.anim_modes(ui);
                } else {
                    self.anim_modes_short(ui);
                }
            }
        });
        ui.add_space(4.0);
        if let Some(family) = picked {
            self.bottom = open(family, self.bottom, &self.xf.x.dock_last);
        }
        self.remember_family();
    }

    pub(super) fn remember_family(&mut self) {
        match family_of(self.bottom) {
            Family::Animate => self.xf.x.dock_last[0] = self.bottom,
            Family::Output => self.xf.x.dock_last[1] = self.bottom,
            _ => {}
        }
    }

    pub(super) fn sub_tabs(&mut self, ui: &mut egui::Ui) {
        let list = members(family_of(self.bottom));
        if list.is_empty() {
            return;
        }
        let mut chosen = self.bottom;
        theme::segmented(ui, &mut chosen, list);
        self.bottom = chosen;
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/dock_tabs/tests.rs"]
mod tests;
