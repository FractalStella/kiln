//! The Image and Filter menus and the settings of the adjustment or filter that is open (QA-0195, QA-0218), with a live
//! preview on the canvas; they are in the Filter panel (adjust_panel.rs). The preview is written into the layer as an
//! open stroke, so Apply makes it one undo step and Cancel puts every pixel back. Meanwhile the canvas still pans, zooms
//! and takes paint: a stroke goes on the layer without the preview, which is then made again from the new picture. The
//! preview stays out of the shared texture until Apply.
use super::adjust::{self, ADJUSTMENTS, FILTERS, Kind};
use super::adjust_form::{Picture, form};
use super::*;

pub(super) struct Live {
    pub kind: Kind,
    pub doc: u32,
    area: Rect,
    before: Img,
    guard: Option<lasso::Shape>,
    seed: u32,
    /// The settings the canvas shows now, None while it shows the picture as it was.
    shown: Option<adjust::Params>,
    pub preview: bool,
    pub target: String,
    hist: [[u32; 256]; 4],
    /// Set when the Filter panel was put in the docks for it: gone after that, the user closed it.
    pub placed: bool,
    /// The layer is being painted on: no preview is on it, and `before` is out of date.
    painting: bool,
    /// What was pressed in the panel: Some(true) for Apply, Some(false) for Cancel.
    pub act: Option<bool>,
}

impl Paint {
    /// The Image menu: the adjustments, then what changes the whole canvas.
    pub(super) fn image_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        crate::ui::menu::named(ui, "image", "Image", |ui| {
            for kind in ADJUSTMENTS {
                let label = match kind {
                    Kind::Levels => actions::menu_label(&actions::LEVELS),
                    Kind::Curves => actions::menu_label(&actions::CURVES),
                    Kind::HueSat => actions::menu_label(&actions::HUE_SAT),
                    Kind::Balance => actions::menu_label(&actions::BALANCE),
                    k => format!("{}…", k.name()),
                };
                if crate::ui::menu::item(ui, kind.icon(), &label).on_hover_text(kind.tip()).clicked() {
                    self.adjust_open(d, kind);
                    ui.close();
                }
            }
            ui.separator();
            let label = if self.recording(d.id) { "Timelapse (recording)…" } else { "Timelapse…" };
            if crate::ui::menu::item(ui, "record", label)
                .on_hover_text("Record this canvas as you paint, play it back and export it")
                .clicked()
            {
                self.open_timelapse();
                ui.close();
            }
            if crate::ui::menu::item(ui, "scale", "Resize canvas…").clicked() {
                self.dialog = Some(Dialog::Resize { w: d.buf.w, h: d.buf.h, mode: ResizeMode::Smooth, anchor: (1, 1), keep_shape: true });
                ui.close();
            }
            if crate::ui::menu::item(ui, "crop", "Trim edges").on_hover_text("Cut off the see-through edges, on every layer").clicked() {
                self.trim(d);
                ui.close();
            }
            crate::ui::menu::sub(ui, "rotate", "Turn and flip", |ui| {
                // With a selection a flip mirrors that part of the current layer; without one, the whole canvas.
                let part = self.pick.sel.is_some();
                let flip_tip =
                    |what: &str| if part { format!("Mirror the selection {what}") } else { format!("Mirror every layer {what}") };
                if crate::ui::menu::item(ui, "mirror", "Flip horizontal").on_hover_text(flip_tip("left to right")).clicked() {
                    if part {
                        // A filter on a hidden layer would change what can't be seen (F18).
                        if self.refuse(d, layers::Edit::Filter) {
                            ui.close();
                            return;
                        }
                        self.filter(d, false, |mut i| {
                            ops::flip_h(&mut i);
                            i
                        });
                    } else {
                        self.reshape_canvas(d, ("mirror", "Flip horizontal"), layers::Remap::flip_h(d.buf.w), |i| {
                            let mut o = i.clone();
                            ops::flip_h(&mut o);
                            o
                        });
                    }
                    ui.close();
                }
                if crate::ui::menu::item(ui, "mirror_h", "Flip vertical").on_hover_text(flip_tip("top to bottom")).clicked() {
                    if part {
                        if !self.refuse(d, layers::Edit::Filter) {
                            self.filter(d, false, |i| ops::flip_v(&i));
                        }
                    } else {
                        self.reshape_canvas(d, ("mirror_h", "Flip vertical"), layers::Remap::flip_v(d.buf.h), ops::flip_v);
                    }
                    ui.close();
                }
                if crate::ui::menu::item(ui, "rotate", "Rotate 90°")
                    .on_hover_text("Turn the whole canvas, every layer, a quarter")
                    .clicked()
                {
                    self.reshape_canvas(d, ("rotate", "Rotate 90°"), layers::Remap::quarter(d.buf.h), ops::rot90);
                    ui.close();
                }
            });
            ui.separator();
            let mut linear = d.stack.blend == layers::BlendSpace::Linear;
            if crate::ui::menu::check(ui, &mut linear, "Linear blending")
                .on_hover_text("Mix colours as light, so saturated blends stay bright. Off mixes the sRGB numbers, as older canvases did")
                .changed()
            {
                // A transform still open is a step of its own, before this one, and an adjustment's preview goes.
                self.settle(d);
                d.stack.set_blend(&mut d.buf, if linear { layers::BlendSpace::Linear } else { layers::BlendSpace::Gamma });
                Self::mark_changed(d);
            }
            if crate::ui::menu::item(ui, "duplicate", "Duplicate canvas").clicked() {
                self.canvases.copy_wanted = true;
                ui.close();
            }
        });
    }

    /// The Filter menu, in groups: the filters with settings open the Filter panel, the others run at once.
    pub(super) fn filter_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        crate::ui::menu::named(ui, "filter", "Filter", |ui| {
            for (group, (icon, name)) in adjust::GROUPS.into_iter().enumerate() {
                crate::ui::menu::sub(ui, icon, name, |ui| {
                    for kind in FILTERS.into_iter().filter(|k| k.group() == group) {
                        if crate::ui::menu::item(ui, kind.icon(), &format!("{}…", kind.name())).on_hover_text(kind.tip()).clicked() {
                            self.adjust_open(d, kind);
                            ui.close();
                        }
                    }
                    if group == adjust::COLOURS {
                        ui.separator();
                        self.colour_filters(ui, d);
                    }
                });
            }
        });
    }

    /// The colour filters that have no settings.
    fn colour_filters(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        if crate::ui::menu::item(ui, "invert", "Invert colours").on_hover_text("Swap every colour for its opposite").clicked()
            && !self.refuse(d, layers::Edit::Filter)
        {
            self.filter(d, false, |i| adjust::run(Kind::Invert, &adjust::Params::default(), i, 0, [0, 0]));
            ui.close();
        }
        if crate::ui::menu::item(ui, "rows", "15-bit colour")
            .on_hover_text("Cut colours to 5 bits per channel, like a PlayStation")
            .clicked()
            && !self.refuse(d, layers::Edit::Filter)
        {
            self.filter(d, false, |mut i| {
                ops::psx15(&mut i);
                i
            });
            ui.close();
        }
        if crate::ui::menu::item(ui, "paint", "Snap to palette").on_hover_text("Move every colour to the nearest palette colour").clicked()
        {
            self.snap_to_palette(d);
            ui.close();
        }
    }

    /// Filter > Snap to palette: every colour of the current layer (or the selection) moves to the nearest palette
    /// colour. When nothing would change it says why instead of doing nothing.
    pub(super) fn snap_to_palette(&mut self, d: &mut Doc) {
        // The layer checks come first, so a locked layer or a folder says so rather than "nothing to change".
        if self.refuse(d, layers::Edit::Filter) {
            return;
        }
        if self.col.palette.is_empty() {
            self.status = "The palette is empty: add colours to it first".into();
            return;
        }
        let r = self.pick.sel.map_or(d.buf.full(), |s| s.clip(d.buf.w, d.buf.h));
        let before = d.buf.crop(r);
        let mut after = before.clone();
        ops::quantize_palette(&mut after, &self.col.palette);
        // With a lasso, only the pixels inside it count.
        let shape = self.active_shape();
        let inside = |i: usize| shape.as_ref().is_none_or(|s| s.holds(r.x + (i % r.w as usize) as i32, r.y + (i / r.w as usize) as i32));
        let px =
            |img: &Img| img.d.chunks(4).enumerate().filter(|(i, _)| inside(*i)).map(|(_, p)| [p[0], p[1], p[2], p[3]]).collect::<Vec<_>>();
        let (was, now) = (px(&before), px(&after));
        if was == now {
            self.status = if was.iter().all(|p| p[3] == 0) {
                "This layer is empty: pick the layer to snap".into()
            } else {
                "Every colour here is already in the palette".into()
            };
            return;
        }
        self.filter(d, false, move |_| after);
    }

    /// Opens one adjustment on the current layer (the selection only, for those that allow it).
    pub(super) fn adjust_open(&mut self, doc: &mut Doc, kind: Kind) {
        self.adjust_cancel(doc);
        if self.refuse(doc, layers::Edit::Filter) {
            return;
        }
        // A transform still open would be drawn over the preview: it stays first, as its own step.
        self.xform_commit(doc);
        doc.buf.end();
        let area = if kind.whole() { doc.buf.full() } else { self.pick.sel.unwrap_or(doc.buf.full()) }.clip(doc.buf.w, doc.buf.h);
        if area.is_empty() {
            return;
        }
        if kind.starts_neutral() {
            self.adjust.reset(kind);
        }
        let before = doc.buf.crop(area);
        let hist = [0, 1, 2, 3].map(|c| adjust::histogram(&before, c));
        let target = doc.stack.list.get(doc.stack.active).map_or(String::new(), |l| l.name.clone());
        self.live = Some(Live {
            kind,
            doc: doc.id,
            area,
            before,
            guard: if kind.whole() { None } else { self.active_shape() },
            seed: (self.start.elapsed().as_micros() & 0xffff_ffff) as u32,
            shown: None,
            preview: true,
            target,
            hist,
            placed: false,
            painting: false,
            act: None,
        });
    }

    /// Puts the layer back as it was and closes the panel. The preview was never published, so nothing is marked.
    pub(super) fn adjust_cancel(&mut self, doc: &mut Doc) {
        let Some(live) = self.live.take() else { return };
        if live.painting {
            return;
        }
        if live.doc == doc.id {
            doc.buf.cancel();
        } else if let Some(other) = self.canvases.docs.get_mut(&live.doc) {
            other.buf.cancel();
        }
    }

    /// `doc`'s layer as it was before the open adjustment's preview, for a save while it is open; None when
    /// no preview is on it.
    pub(super) fn unpreviewed(&self, doc: &Doc) -> Option<PixBuf> {
        let live = self.live.as_ref().filter(|l| l.doc == doc.id && !l.painting)?;
        let (a, b) = (live.area, &doc.buf);
        let mut px = b.px.clone();
        let row = a.w as usize * 4;
        for y in 0..a.h {
            let to = ((a.y + y) * b.w + a.x) as usize * 4;
            px[to..to + row].copy_from_slice(&live.before.d[y as usize * row..(y as usize + 1) * row]);
        }
        let mut out = PixBuf::new(b.w, b.h, px);
        out.drawn = b.drawn_on();
        Some(out)
    }

    /// Canvas `doc`'s picture without an open adjustment's preview.
    pub(super) fn settled_flat(&self, doc: &Doc) -> Vec<u8> {
        match self.unpreviewed(doc) {
            Some(b) => doc.stack.flat(&b),
            None => doc.stack.flat(&doc.buf),
        }
    }

    /// Makes way for a drag of the current tool on the canvas: a tool that paints gets the layer without the preview,
    /// and `adjust_tick` makes the preview again from what it painted. False when the tool has to wait.
    pub(super) fn adjust_yield(&mut self, doc: &mut Doc) -> bool {
        let Some(live) = self.live.as_mut().filter(|l| l.doc == doc.id) else { return true };
        if !self.tool.kind().paints() {
            self.status = format!("Apply or cancel {} first", live.kind.name());
            return false;
        }
        if !live.painting {
            doc.buf.cancel();
            live.painting = true;
            live.shown = None;
        }
        true
    }

    fn adjust_show(&mut self, doc: &mut Doc, params: Option<adjust::Params>) {
        let Some(live) = self.live.as_mut() else { return };
        let out = match &params {
            Some(p) => {
                // A blur reads past the selection's edge, so it runs on a wider piece and keeps the middle (QA F9).
                let (a, pad) = (live.area, adjust::reach(live.kind, p));
                let src = Rect::new(a.x - pad, a.y - pad, a.w + 2 * pad, a.h + 2 * pad).clip(doc.buf.w, doc.buf.h);
                let out = if src == a {
                    adjust::run(live.kind, p, live.before.clone(), live.seed, [a.x, a.y])
                } else {
                    // The buffer holds the last preview inside the area: the picture as it was goes back under it.
                    let mut wide = doc.buf.crop(src);
                    adjust::put(&mut wide, a.x - src.x, a.y - src.y, &live.before);
                    let full = adjust::run(live.kind, p, wide, live.seed, [src.x, src.y]);
                    if (full.w, full.h) != (src.w, src.h) {
                        return;
                    }
                    adjust::part(&full, a.x - src.x, a.y - src.y, a.w, a.h)
                };
                let w = a.w as usize;
                match &live.guard {
                    Some(g) => adjust::masked(&live.before, out, |i| g.cover(a.x + (i % w) as i32, a.y + (i / w) as i32)),
                    None => out,
                }
            }
            None => live.before.clone(),
        };
        if out.w != live.area.w || out.h != live.area.h {
            return;
        }
        doc.buf.begin();
        doc.buf.write_img(live.area.x, live.area.y, &out);
        live.shown = params;
    }

    fn adjust_apply(&mut self, doc: &mut Doc) {
        let Some(kind) = self.live.as_ref().map(|l| l.kind) else { return };
        let want = Some(self.adjust.clone());
        if self.live.as_ref().is_some_and(|l| l.shown != want) {
            self.adjust_show(doc, want);
        }
        self.live = None;
        doc.buf.guard = None;
        if doc.buf.end() {
            doc.stack.wrote();
        }
        // Marked even when nothing changed: a change from before it opened was held back while it was open.
        Self::mark_changed(doc);
        self.note(format!("{} applied", kind.name()));
    }

    /// Once a frame: what was pressed for the open adjustment, and its preview.
    pub(super) fn adjust_tick(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        let Some(live) = self.live.as_mut() else { return };
        let Some(d) = doc.as_mut().filter(|d| d.id == live.doc) else {
            if let Some(d) = doc.as_mut() {
                self.adjust_cancel(d);
            } else {
                self.live = None;
            }
            return;
        };
        if live.painting {
            if self.drag.is_some() {
                return;
            }
            live.painting = false;
            live.before = d.buf.crop(live.area);
            live.hist = [0, 1, 2, 3].map(|c| adjust::histogram(&live.before, c));
        }
        let mut act = live.act.take();
        // A field or menu that had the keys took this Esc or Enter.
        let ours = !self.keys_were.field && !self.keys_were.popup;
        // Only Esc or Cancel cancels: a press on the canvas does not (QA F14).
        if ours && crate::theme::esc(ctx) {
            act = Some(false);
        }
        if ours && !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            act = Some(true);
        }
        match act {
            Some(true) => return self.adjust_apply(d),
            Some(false) => return self.adjust_cancel(d),
            None => {}
        }
        let settled = !(live.kind.heavy() && ctx.input(|i| i.pointer.any_down()));
        let want = live.preview.then(|| self.adjust.clone());
        if want != live.shown && settled {
            self.adjust_show(d, want);
        }
    }

    pub(super) fn adjust_body(&mut self, ui: &mut egui::Ui, kind: Kind) {
        let picture = Picture {
            hist: self.live.as_ref().map_or([[0; 256]; 4], |l| l.hist),
            size: self.live.as_ref().map_or([1.0; 2], |l| [l.area.w as f32, l.area.h as f32]),
            brush: [self.col.c2, self.col.c1],
        };
        form(ui, kind, &mut self.adjust, &picture);
        if !kind.whole() && self.pick.sel.is_some() {
            ui.label(egui::RichText::new("Only the selection changes").color(crate::theme::TEXT_MUTED).size(crate::theme::text::SMALL));
        }
    }
}

/// Adjustments share one colour, filters another, the way the menus group them.
pub(super) fn kind_tint(kind: Kind) -> Color32 {
    match kind {
        Kind::Offset | Kind::Seamless => crate::theme::GROUP_8,
        Kind::Quantize | Kind::Dither | Kind::Posterize | Kind::Invert => crate::theme::GROUP_7,
        Kind::Pixelate | Kind::Emboss | Kind::Edges | Kind::Glow | Kind::Vignette | Kind::Chromatic | Kind::Halftone => {
            crate::theme::GROUP_5
        }
        Kind::Rays | Kind::Stars | Kind::Bend => crate::theme::GROUP_5,
        k if ADJUSTMENTS.contains(&k) => crate::theme::GROUP_2,
        _ => crate::theme::GROUP_6,
    }
}
