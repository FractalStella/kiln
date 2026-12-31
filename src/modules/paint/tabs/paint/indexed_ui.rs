//! The palette of an indexed canvas (`layers/indexed.rs`): the Palette section lists the canvas's own slots, and each
//! change of the list recolours the picture as one undo step. A canvas that takes its colours from a Palette node of the
//! board changes the node instead, and every canvas on it follows (`wires.rs`).
use super::links::End;
use super::slots::{Recolour, Slots};
use super::*;
use crate::gfx::retro;

/// Says how an indexed canvas works: on the "Indexed" line, where that shows.
const INDEXED_TIP: &str = "Change a colour and the picture changes. Soft edges, opacity and effects can show other colours";
/// What a palette file and the older programs that read one can hold.
const MOST: usize = 256;

impl Paint {
    /// Indexes canvas `d` in `to`, each pixel going to its nearest colour; None lets it use any colour again.
    pub(super) fn set_slots(d: &mut Doc, label: &'static str, to: Option<Arc<Slots>>) {
        d.stack.repaint(&mut d.buf, ("swatches", label), to.clone(), |i| {
            if let Some(l) = &to {
                l.snap(i);
            }
        });
        Self::mark_changed(d);
    }
    /// Puts canvas `d`, whose slots are `was`, into the slots `to`, its colours changing by `by`.
    pub(super) fn put_slots(d: &mut Doc, label: &'static str, was: &Slots, to: Slots, by: &Recolour) {
        d.stack.repaint(&mut d.buf, ("swatches", label), Some(Arc::new(to)), |i| {
            was.snap(i);
            by.run(&mut i.d);
        });
        Self::mark_changed(d);
    }
    /// The brush keeps the slot it paints with when that one changes its colour.
    pub(super) fn recolour_brush(&mut self, by: &Recolour) {
        (self.col.c1, self.col.c2) = (by.one(self.col.c1), by.one(self.col.c2));
    }
    /// Every colour in the layers of `d`; None when they are more than a palette holds.
    pub(super) fn own_colours(d: &Doc) -> Option<Vec<[u8; 3]>> {
        Some(d.stack.used_colours(&d.buf)).filter(|c| c.len() <= MOST)
    }

    /// The node of the board that canvas `d` takes its colours from.
    fn palette_node(&self, d: &Doc) -> Option<&nodes::Node> {
        let (from, _) = d.stack.colours.as_ref()?.from?;
        if let End::Node(id) = from { self.joined.links.node(id) } else { None }
    }
    /// The colours the Palette section lists: the canvas's own when it is indexed.
    pub(super) fn palette_shown(&self, doc: Option<&Doc>) -> Vec<[u8; 3]> {
        let Some((d, own)) = doc.and_then(|d| Some((d, d.stack.colours.as_ref()?))) else { return self.col.palette.clone() };
        // What was just changed in the node reaches the canvas some frames later, too late for a colour being dragged.
        let held = self.palette_node(d).filter(|n| n.holds()).and_then(|n| n.slots.as_ref());
        let soon = held.and_then(|h| own.following(h, || own.colours.iter().copied().collect()));
        soon.map_or_else(|| own.colours.clone(), |s| s.colours)
    }

    /// Changes the slots of the indexed canvas `d` by `f`, or those of the node it takes them from; `why` says what is in
    /// the way when `f` gives None. With `more` it is one undo step with the change before.
    fn edit_slots(&mut self, d: &mut Doc, label: &'static str, more: bool, why: &str, f: impl FnOnce(&Slots) -> Option<Slots>) {
        let Some(was) = d.stack.colours.clone() else { return };
        if let Some(node) = self.palette_node(d) {
            // These come from its picture, so one can't be added or taken out here.
            if self.joined.nodes.own(node.id).is_some() {
                self.status = format!("Change these colours in the {} node itself", node.label());
                return;
            }
            let (id, kind) = (node.id, node.kind.label());
            let Some(held) = self.joined.nodes.slots(node) else {
                self.status = format!("These colours are made by the {kind} node: change what goes into it, or cut its wire first");
                return;
            };
            match f(&held) {
                Some(to) => {
                    if let Some(n) = self.joined.edit().node_mut(id) {
                        n.hold(to);
                    }
                }
                None => self.status = why.into(),
            }
            return;
        }
        let Some(to) = f(&was) else {
            self.status = why.into();
            return;
        };
        self.settle(d);
        let by = was.changes(&to);
        if was.all_in(&to) {
            d.stack.recolour(&mut d.buf, ("swatches", label), Arc::new(to), more);
            Self::mark_changed(d);
        } else {
            Self::put_slots(d, label, &was, to, &by);
        }
        self.recolour_brush(&by);
    }

    /// Makes `new` the palette: Paint's (kept for its Undo button), or on an indexed canvas the colours of its slots, the
    /// first slot getting the first.
    pub(super) fn replace_palette(&mut self, doc: Option<&mut Doc>, new: Vec<[u8; 3]>) {
        match doc.filter(|d| d.stack.colours.is_some()) {
            Some(d) => self.edit_slots(d, "Change palette", false, "An indexed canvas keeps at least one colour", |s| s.placed(&new)),
            None if new != self.col.palette => self.col.palette_before = Some(std::mem::replace(&mut self.col.palette, new)),
            None => {}
        }
    }
    /// Makes `new`, found in the picture of `d`, the palette: an indexed canvas goes to the nearest of them.
    pub(super) fn found_palette(&mut self, d: &mut Doc, new: Vec<[u8; 3]>) {
        let Some(was) = d.stack.colours.clone() else { return self.replace_palette(Some(d), new) };
        self.settle(d);
        Self::set_slots(d, "Extract palette", Slots::new(&new, was.machine()));
    }
    /// Adds the brush colour to the palette.
    pub(super) fn add_to_palette(&mut self, doc: Option<&mut Doc>) {
        let c = self.col.c1;
        match doc.filter(|d| d.stack.colours.is_some()) {
            Some(d) => self.edit_slots(d, "Add a colour", false, "That colour is already in the palette", |s| s.added(c)),
            None if !self.col.palette.contains(&c) => self.col.palette.push(c),
            None => {}
        }
    }
    /// Gives colour `k` of the palette another colour, and the picture of an indexed canvas with it. `more` says that the
    /// change before was of this colour too, in the same drag.
    pub(super) fn change_colour(&mut self, doc: Option<&mut Doc>, k: usize, c: [u8; 3], more: bool) {
        const WHY: &str =
            "This colour cannot be changed to that one: its old hardware has it already, or its Palette node no longer has it";
        match doc.filter(|d| d.stack.colours.is_some()) {
            Some(d) => self.edit_slots(d, "Change a colour", more, WHY, |s| s.with_colour(k, c)),
            None => {
                if let Some(old) = self.col.palette.get_mut(k) {
                    *old = c;
                }
            }
        }
    }
    pub(super) fn remove_colour(&mut self, doc: Option<&mut Doc>, k: usize) {
        match doc.filter(|d| d.stack.colours.is_some()) {
            Some(d) => self.edit_slots(d, "Remove a colour", false, "An indexed canvas keeps the colours it still needs", |s| s.without(k)),
            None if k < self.col.palette.len() => _ = self.col.palette.remove(k),
            None => {}
        }
    }
    pub(super) fn move_colour(&mut self, doc: Option<&mut Doc>, k: usize, to: usize) {
        match doc.filter(|d| d.stack.colours.is_some()) {
            Some(d) => self.edit_slots(d, "Move a colour", false, "Only the colours of the Palette node can be moved", |s| s.moved(k, to)),
            None if k.max(to) < self.col.palette.len() => {
                let c = self.col.palette.remove(k);
                self.col.palette.insert(to, c);
            }
            None => {}
        }
    }

    /// The line over an indexed canvas's swatches: that it is, where its colours come from, for which machine and what
    /// that machine could not show, and the way back.
    pub(super) fn indexed_row(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let Some(l) = d.stack.colours.clone() else { return };
        let small = |s: String, c: Color32| egui::RichText::new(s).size(crate::theme::text::SMALL).color(c);
        ui.horizontal_wrapped(|ui| {
            let name = match (l.machine(), self.palette_node(d)) {
                (Some(m), _) => format!("Indexed for {}", m.name),
                (None, Some(n)) => format!("Indexed by the {} node", n.kind.label()),
                (None, None) => "Indexed".to_string(),
            };
            ui.label(small(name, crate::theme::TEXT_SECONDARY)).on_hover_text(INDEXED_TIP);
            let tip = "Let this canvas use any colour again; the picture stays as it is";
            if crate::theme::quiet_button(ui, "Stop indexing", tip).clicked() {
                self.settle(d);
                Self::set_slots(d, "Stop indexing", None);
            }
        });
        if let Some(m) = l.machine() {
            let used: Vec<([u8; 4], usize)> = l.colours.iter().map(|c| (rgba(*c), 1)).collect();
            for p in retro::problems(m, (d.buf.w as u32, d.buf.h as u32), &used) {
                ui.label(small(p, crate::theme::WARNING));
            }
        }
    }

    /// The palette menu's entries that index the canvas: in the palette, in the picture's own colours, or in what old
    /// hardware shows.
    pub(super) fn index_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let is = d.stack.colours.clone();
        if is.is_some() {
            crate::ui::menu::item_if(ui, false, "swatches", "Index the canvas's colours")
                .on_disabled_hover_text("It is indexed already: Stop indexing is above the swatches");
        } else {
            crate::ui::menu::sub(ui, "swatches", "Index the canvas's colours", |ui| {
                let palette = crate::ui::menu::item(ui, "swatches", "With this palette");
                if palette.on_hover_text("Every pixel takes the nearest of these colours, and changes when that colour does").clicked() {
                    match Slots::new(&self.col.palette, None) {
                        Some(l) => {
                            self.settle(d);
                            Self::set_slots(d, "Index colours", Some(l));
                        }
                        None => self.status = "The palette is empty: add colours to it first".into(),
                    }
                    ui.close();
                }
                let own = crate::ui::menu::item(ui, "image", "With the picture's own colours");
                if own.on_hover_text("The picture stays as it is, and its colours become the palette").clicked() {
                    self.settle(d);
                    match Self::own_colours(d) {
                        Some(c) if !c.is_empty() => Self::set_slots(d, "Index colours", Slots::new(&c, None)),
                        Some(_) => self.status = "Nothing is painted yet: index the canvas with a palette".into(),
                        None => self.status = format!("The picture has more than {MOST} colours: extract a palette from it first"),
                    }
                    ui.close();
                }
            });
        }
        crate::ui::menu::sub(ui, "chip", "Old hardware", |ui| {
            for m in &retro::MACHINES {
                let on = is.as_ref().is_some_and(|l| l.machine.as_deref() == Some(m.name));
                if crate::ui::menu::choice(ui, on, m.name).on_hover_text(m.note).clicked() {
                    self.settle(d);
                    if let Some(l) = d.stack.fitted(&d.buf, &self.col.palette, m) {
                        Self::set_slots(d, "Fit to old hardware", Some(l));
                    }
                    ui.close();
                }
            }
        });
    }
}
