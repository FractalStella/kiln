//! The Palette section of a locked canvas (`layers::Locked`): it lists the canvas's own colours, and each change of the
//! list recolours the picture as one undo step.
use super::layers::{Locked, swap_colour};
use super::*;
use crate::gfx::retro;

/// Says how a locked palette's colour is changed: on the "Locked" line, where the lock shows.
const LOCKED_TIP: &str =
    "Everything drawn here uses these colours. Ctrl+click a colour to change it to the brush colour, wherever the picture has it";

impl Paint {
    /// Locks canvas `d` to `to` (None unlocks it) and snaps the picture to it.
    pub(super) fn lock_colours(&mut self, d: &mut Doc, label: &'static str, to: Option<Arc<Locked>>) {
        self.settle(d);
        d.stack.repaint(&mut d.buf, ("lock", label), to.clone(), |i| {
            if let Some(l) = &to {
                l.snap(i);
            }
        });
        Self::mark_changed(d);
    }

    /// The colours the Palette section lists: the canvas's own when it is locked.
    pub(super) fn palette_shown(&self, doc: Option<&Doc>) -> Vec<[u8; 3]> {
        doc.and_then(|d| d.stack.colours.as_ref()).map_or_else(|| self.col.palette.clone(), |l| l.colours.clone())
    }

    /// Makes `new` the palette: the canvas's own when it is locked, else Paint's (kept for its Undo button).
    pub(super) fn replace_palette(&mut self, doc: Option<&mut Doc>, new: Vec<[u8; 3]>) {
        let locked = doc.and_then(|d| d.stack.colours.clone().map(|l| (d, l)));
        let Some((d, was)) = locked else {
            if new != self.col.palette {
                self.col.palette_before = Some(std::mem::replace(&mut self.col.palette, new));
            }
            return;
        };
        match Locked::new(&new, was.machine()) {
            None => self.status = "A locked canvas keeps at least one colour: unlock it first".into(),
            Some(to) if to == was => {}
            Some(to) => self.lock_colours(d, "Change palette", Some(to)),
        }
    }

    /// Turns colour `k` of a locked canvas into the brush colour, in the list and in the picture.
    pub(super) fn recolour(&mut self, d: &mut Doc, k: usize) {
        let Some(was) = d.stack.colours.clone() else { return };
        let Some(&from) = was.colours.get(k) else { return };
        if self.col.clear[0] {
            self.status = "A transparent colour cannot go in the palette".into();
            return;
        }
        let mut colours = was.colours.clone();
        colours[k] = self.col.c1;
        let Some(to) = Locked::new(&colours, was.machine()) else { return };
        // One colour fewer means it is there already: the two could never be told apart again.
        if to.colours.len() < was.colours.len() {
            self.status = "That colour is already in the palette".into();
            return;
        }
        let new = to.colours[k];
        self.settle(d);
        d.stack.repaint(&mut d.buf, ("lock", "Change a colour"), Some(to), |i| swap_colour(i, from, new));
        Self::mark_changed(d);
    }

    /// The line over a locked canvas's swatches: that it is locked, for which machine and what that machine could not
    /// show, and Unlock.
    pub(super) fn locked_row(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let Some(l) = d.stack.colours.clone() else { return };
        let small = |s: String, c: Color32| egui::RichText::new(s).size(crate::theme::text::SMALL).color(c);
        ui.horizontal_wrapped(|ui| {
            let name = l.machine().map_or_else(|| "Locked".to_string(), |m| format!("Locked to {}", m.name));
            ui.label(small(name, crate::theme::TEXT_SECONDARY)).on_hover_text(LOCKED_TIP);
            if crate::theme::quiet_button(ui, "Unlock", "Let this canvas use any colour again; the picture stays as it is").clicked() {
                self.lock_colours(d, "Unlock palette", None);
            }
        });
        if let Some(m) = l.machine() {
            let used: Vec<([u8; 4], usize)> = l.colours.iter().map(|c| (rgba(*c), 1)).collect();
            for p in retro::problems(m, (d.buf.w as u32, d.buf.h as u32), &used) {
                ui.label(small(p, crate::theme::WARNING));
            }
        }
    }

    /// The palette menu's entries that lock the canvas: to the palette, or to old hardware.
    pub(super) fn lock_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let is = d.stack.colours.clone();
        if is.is_none()
            && crate::theme::btn(ui, "Lock canvas to palette")
                .on_hover_text("The canvas uses only these colours: the picture snaps to them, and changing one recolours it")
                .clicked()
        {
            match Locked::new(&self.col.palette, None) {
                Some(l) => self.lock_colours(d, "Lock palette", Some(l)),
                None => self.status = "The palette is empty: add colours to it first".into(),
            }
            ui.close();
        }
        crate::theme::sub_menu(ui, "Old hardware", "gear", |ui| {
            for m in &retro::MACHINES {
                let on = is.as_ref().is_some_and(|l| l.machine.as_deref() == Some(m.name));
                if crate::theme::kit::selectable_label(ui, on, m.name).on_hover_text(m.note).clicked() {
                    if let Some(l) = d.stack.fitted(&d.buf, &self.col.palette, m) {
                        self.lock_colours(d, "Fit to old hardware", Some(l));
                    }
                    ui.close();
                }
            }
        });
    }
}
