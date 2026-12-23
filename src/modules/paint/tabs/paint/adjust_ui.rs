//! The Image and Filter menus and the adjustment window (QA-0195, QA-0218): one window per adjustment or filter, with a
//! live preview on the canvas. The preview is written into the layer as an open stroke, so Apply makes it one undo
//! step and Cancel puts every pixel back. While the window is open the canvas still pans and zooms, but takes no paint,
//! and the preview stays out of the shared texture until Apply.
use super::adjust::{self, ADJUSTMENTS, FILTERS, Kind};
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
    preview: bool,
    target: String,
    hist: [[u32; 256]; 4],
}

/// The Levels, Threshold and Curves pictures.
const GRAPH_H: f32 = 96.0;
const CURVE_SIDE: f32 = 220.0;
/// Levels' Auto leaves out this share of the darkest and of the lightest pixels, so a few stray ones do not hold the
/// stretch back.
const AUTO_CLIP: f32 = 0.001;

impl Paint {
    /// The Image menu: the adjustments, then turning and flipping the picture.
    pub(super) fn image_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        use crate::theme::GROUP_5;
        crate::theme::menu_text(ui, "portrait", "Image", |ui| {
            crate::theme::sub_menu(ui, "Adjustments", "curve", |ui| {
                for kind in ADJUSTMENTS {
                    let label = match kind {
                        Kind::Levels => actions::menu_label(&actions::LEVELS),
                        Kind::Curves => actions::menu_label(&actions::CURVES),
                        Kind::HueSat => actions::menu_label(&actions::HUE_SAT),
                        Kind::Balance => actions::menu_label(&actions::BALANCE),
                        k => format!("{}…", k.name()),
                    };
                    if crate::theme::menu_item_icon(ui, kind.icon(), kind_tint(kind), &label).on_hover_text(kind.tip()).clicked() {
                        self.adjust_open(d, kind);
                        ui.close();
                    }
                }
            });
            if crate::theme::menu_item_icon(ui, "fit", GROUP_5, "Trim edges")
                .on_hover_text("Cut off the see-through edges, on every layer")
                .clicked()
            {
                self.trim(d);
                ui.close();
            }
            crate::theme::sub_menu(ui, "Turn and flip", "rotate", |ui| {
                // With a selection a flip mirrors that part of the current layer; without one, the whole canvas.
                let part = self.pick.sel.is_some();
                let flip_tip =
                    |what: &str| if part { format!("Mirror the selection {what}") } else { format!("Mirror every layer {what}") };
                if crate::theme::menu_item_icon(ui, "mirror", GROUP_5, "Flip horizontal").on_hover_text(flip_tip("left to right")).clicked()
                {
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
                        self.reshape_canvas(d, ("mirror", "Flip horizontal"), None, |i| {
                            let mut o = i.clone();
                            ops::flip_h(&mut o);
                            o
                        });
                    }
                    ui.close();
                }
                if crate::theme::menu_item_icon(ui, "mirror_h", GROUP_5, "Flip vertical").on_hover_text(flip_tip("top to bottom")).clicked()
                {
                    if part {
                        if !self.refuse(d, layers::Edit::Filter) {
                            self.filter(d, false, |i| ops::flip_v(&i));
                        }
                    } else {
                        self.reshape_canvas(d, ("mirror", "Flip vertical"), None, ops::flip_v);
                    }
                    ui.close();
                }
                if crate::theme::menu_item_icon(ui, "rotate", GROUP_5, "Rotate 90°")
                    .on_hover_text("Turn the whole canvas, every layer, a quarter")
                    .clicked()
                {
                    self.reshape_canvas(d, ("rotate", "Rotate 90°"), None, ops::rot90);
                    ui.close();
                }
            });
        });
    }

    /// The Filter menu: the filters with settings open a window, the others run at once.
    pub(super) fn filter_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        use crate::theme::{GROUP_6, GROUP_7};
        crate::theme::menu_text(ui, "filter", "Filter", |ui| {
            for (i, kind) in FILTERS.into_iter().enumerate() {
                if i > 0 && kind.section() != FILTERS[i - 1].section() {
                    ui.separator();
                }
                if crate::theme::menu_item_icon(ui, kind.icon(), kind_tint(kind), &format!("{}…", kind.name()))
                    .on_hover_text(kind.tip())
                    .clicked()
                {
                    self.adjust_open(d, kind);
                    ui.close();
                }
            }
            ui.separator();
            if crate::theme::menu_item_icon(ui, "invert", GROUP_6, "Invert colours")
                .on_hover_text("Swap every colour for its opposite")
                .clicked()
                && !self.refuse(d, layers::Edit::Filter)
            {
                self.filter(d, false, |mut i| {
                    ops::invert(&mut i);
                    i
                });
                ui.close();
            }
            if crate::theme::menu_item_icon(ui, "rows", GROUP_6, "PSX 15-bit")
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
            if crate::theme::menu_item_icon(ui, "assets", GROUP_7, "Snap to palette")
                .on_hover_text("Move every colour to the nearest palette colour")
                .clicked()
            {
                self.snap_to_palette(d);
                ui.close();
            }
            if crate::theme::menu_item_icon(ui, "wrap", crate::theme::GROUP_8, "Offset by half")
                .on_hover_text("Slide by half and wrap round, to see seams")
                .clicked()
                && !self.refuse(d, layers::Edit::Filter)
            {
                self.filter(d, true, |i| ops::offset_wrap(&i, i.w >> 1, i.h >> 1));
                ui.close();
            }
        });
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

    /// Opens one adjustment's window on the current layer (the selection only, for those that allow it).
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
        });
    }

    /// Puts the layer back as it was and closes the window. The preview was never published, so nothing is marked.
    pub(super) fn adjust_cancel(&mut self, doc: &mut Doc) {
        let Some(live) = self.live.take() else { return };
        if live.doc == doc.id {
            doc.buf.cancel();
        } else if let Some(other) = self.canvases.docs.get_mut(&live.doc) {
            other.buf.cancel();
        }
    }

    /// `doc`'s layer as it was before the open adjustment's preview, for a save while the window is open; None when
    /// no preview is on it.
    pub(super) fn unpreviewed(&self, doc: &Doc) -> Option<PixBuf> {
        let live = self.live.as_ref().filter(|l| l.doc == doc.id)?;
        let (a, b) = (live.area, &doc.buf);
        let mut px = b.px.clone();
        let row = a.w as usize * 4;
        for y in 0..a.h {
            let to = ((a.y + y) * b.w + a.x) as usize * 4;
            px[to..to + row].copy_from_slice(&live.before.d[y as usize * row..(y as usize + 1) * row]);
        }
        Some(PixBuf::new(b.w, b.h, px))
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
        // Marked even when nothing changed: a change from before the window opened was held back while it was open.
        Self::mark_changed(doc);
        self.note(format!("{} applied", kind.name()));
    }

    /// The open adjustment's window beside the canvas, and its preview.
    pub(super) fn adjust_window(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        let Some(live) = self.live.as_ref() else { return };
        let Some(d) = doc.as_mut().filter(|d| d.id == live.doc) else {
            if let Some(d) = doc.as_mut() {
                self.adjust_cancel(d);
            } else {
                self.live = None;
            }
            return;
        };
        let (kind, target) = (live.kind, live.target.clone());
        let r = self.view.canvas_rect;
        let w = crate::theme::size::WINDOW_NARROW_W.min(r.width() - 2.0 * crate::theme::size::INSET).max(200.0);
        let at = pos2(r.right() - w - crate::theme::size::INSET, r.top() + crate::theme::size::INSET + crate::theme::size::RULER);
        let mut act = None;
        // A floating card, not a modal: the canvas behind it still pans and zooms (QA F14); only Esc or Cancel cancels.
        egui::Area::new(egui::Id::unique("paint_adjust_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain_to(r)
            .pivot(egui::Align2::LEFT_TOP)
            .show(ctx, |ui| {
                crate::theme::card().show(ui, |ui| self.adjust_card(ui, w, kind, &target, &mut act));
            });
        if crate::theme::esc(ctx) {
            act = Some(false);
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            act = Some(true);
        }
        match act {
            Some(true) => return self.adjust_apply(d),
            Some(false) => return self.adjust_cancel(d),
            None => {}
        }
        let Some(live) = self.live.as_ref() else { return };
        let settled = !(live.kind.heavy() && ctx.input(|i| i.pointer.any_down()));
        let want = live.preview.then(|| self.adjust.clone());
        if want != live.shown && settled {
            self.adjust_show(d, want);
        }
    }

    /// The adjustment card's contents: title, settings, Reset, Apply and Cancel. `act` is Some(true) for Apply.
    fn adjust_card(&mut self, ui: &mut egui::Ui, w: f32, kind: Kind, target: &str, act: &mut Option<bool>) {
        ui.set_width(w - 2.0 * crate::theme::size::INSET);
        ui.spacing_mut().item_spacing = vec2(crate::theme::size::GAP_S, crate::theme::size::GAP_M);
        // The Preview chip is laid out first, from the right, so the title takes what is left and the layer name shortens to fit.
        // Fixed height: a bare right_to_left layout takes all the height there is and pushes the settings off the card.
        let row = vec2(ui.available_width(), crate::theme::size::HEADER);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(l) = self.live.as_mut() {
                crate::theme::kit::switch(ui, &mut l.preview, "Preview", "")
                    .on_hover_text("Show the change on the canvas while the window is open");
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let at = pos2(ui.cursor().min.x + 8.0, ui.max_rect().center().y);
                crate::theme::glyph(ui.painter(), kind.icon(), at, kind_tint(kind));
                ui.add_space(crate::theme::size::ICON + crate::theme::size::GAP_S);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(kind.name())
                            .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                            .color(crate::theme::TEXT),
                    )
                    .truncate(),
                );
                ui.add(egui::Label::new(egui::RichText::new(format!("on {target}")).color(crate::theme::TEXT_MUTED)).truncate())
                    .on_hover_text(target);
            });
        });
        self.adjust_body(ui, kind);
        // One row left to right, Apply last: a right-to-left group drew Cancel over Reset in a narrow window.
        ui.horizontal(|ui| {
            if crate::theme::btn_icon(ui, "undo", crate::theme::TEXT_SECONDARY, "Reset")
                .on_hover_text("Put this window's settings back to doing nothing")
                .clicked()
            {
                self.adjust.reset(kind);
            }
            ui.add_space(crate::theme::size::GAP_L);
            if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel  Esc")
                .on_hover_text("Close and put every pixel back")
                .clicked()
            {
                *act = Some(false);
            }
            let apply = format!("Apply to {}  Enter", if target.is_empty() { "layer" } else { target });
            if crate::theme::primary_button(ui, "check", &apply, "Bake the change into the layer, as one undo step").clicked() {
                *act = Some(true);
            }
        });
    }

    fn adjust_body(&mut self, ui: &mut egui::Ui, kind: Kind) {
        use crate::theme::BarSlider;
        let tint = kind_tint(kind);
        let hist = self.live.as_ref().map(|l| l.hist).unwrap_or([[0; 256]; 4]);
        let (w, h) = self.live.as_ref().map_or((1.0, 1.0), |l| (l.area.w as f32, l.area.h as f32));
        let brush = [self.col.c2, self.col.c1];
        let p = &mut self.adjust;
        let channels = [(0usize, "RGB", "All channels"), (1, "R", "Red"), (2, "G", "Green"), (3, "B", "Blue")];
        match kind {
            Kind::Levels => {
                ui.horizontal(|ui| {
                    crate::theme::segmented(ui, &mut p.channel, &channels);
                    if crate::theme::btn_icon(ui, "sparkle", tint, "Auto")
                        .on_hover_text("Set the black and white points from the picture, so its tones fill the whole range")
                        .clicked()
                        && let Some((lo, hi)) = adjust::auto_levels(&hist[p.channel], AUTO_CLIP)
                    {
                        let l = &mut p.levels[p.channel];
                        (l[0], l[1], l[2]) = (lo, 1.0, hi);
                    }
                });
                let l = &mut p.levels[p.channel];
                histogram_picture(ui, &hist[p.channel], &[l[0], gamma_point(l), l[2]]);
                let [lo, g, hi, olo, ohi] = l;
                ui.add(BarSlider::new(lo, 0.0..=254.0, "In black").icon("filter", tint).in_row());
                ui.add(BarSlider::new(g, 0.1..=9.99, "Middle").icon("filter", tint).decimals(2).logarithmic().in_row());
                ui.add(BarSlider::new(hi, 1.0..=255.0, "In white").icon("filter", tint).in_row());
                ui.add(BarSlider::new(olo, 0.0..=255.0, "Out black").icon("light", tint).in_row());
                ui.add(BarSlider::new(ohi, 0.0..=255.0, "Out white").icon("light", tint).in_row());
                if *hi <= *lo {
                    *hi = *lo + 1.0;
                }
            }
            Kind::Curves => {
                crate::theme::segmented(ui, &mut p.channel, &channels);
                ui.horizontal_wrapped(|ui| {
                    for (name, icon, tip, points) in adjust::CURVE_PRESETS {
                        if crate::theme::icon_text_button(ui, icon, "", p.curves[p.channel] == points, &format!("{name}: {tip}")).clicked()
                        {
                            p.curves[p.channel] = points.to_vec();
                        }
                    }
                });
                curve_editor(ui, &mut p.curves[p.channel], &hist[p.channel], channel_colour(p.channel));
            }
            Kind::HueSat => {
                let tip = "Colorize: every pixel takes the one hue and saturation, keeping how light it is (a tinted picture)";
                if crate::theme::icon_text_button(ui, "paint", "Colorize", p.colorize, tip).clicked() {
                    p.colorize = !p.colorize;
                }
                let hue_tip = if p.colorize { "The one hue every colour takes" } else { "Turn every colour round the wheel" };
                for (i, (l, icon, tip, lo, hi, suffix)) in [
                    ("Hue", "sparkle", hue_tip, -180.0, 180.0, "°"),
                    ("Saturation", "fog", "How vivid the colours are", -100.0, 100.0, ""),
                    ("Brightness", "light", "Lighter or darker", -100.0, 100.0, ""),
                    ("Contrast", "mask", "Pull light and dark apart", -100.0, 100.0, ""),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.add(BarSlider::new(&mut p.hsbc[i], lo..=hi, l).icon(icon, tint).suffix(suffix).in_row()).on_hover_text(tip);
                }
            }
            Kind::Balance => {
                crate::theme::segmented(
                    ui,
                    &mut p.tone,
                    &[(0usize, "Shadows", "The dark tones"), (1, "Middle", "The middle tones"), (2, "Highlights", "The light tones")],
                );
                let b = &mut p.balance[p.tone];
                ui.add(BarSlider::new(&mut b[0], -100.0..=100.0, "Cyan to red").icon("blend", crate::theme::GROUP_1).in_row());
                ui.add(BarSlider::new(&mut b[1], -100.0..=100.0, "Magenta to green").icon("blend", crate::theme::GROUP_4).in_row());
                ui.add(BarSlider::new(&mut b[2], -100.0..=100.0, "Yellow to blue").icon("blend", crate::theme::GROUP_6).in_row());
                crate::theme::kit::switch(ui, &mut p.balance_luma, "Preserve luminosity", "")
                    .on_hover_text("Keep each pixel as light as it was, so only its colour moves");
            }
            Kind::GradientMap => {
                super::gradient::editor(ui, &mut p.gmap, egui::Id::unique("paint_gradient_map"));
                for s in p.gmap.iter_mut() {
                    s.col[3] = 255;
                }
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Brush colours")
                        .on_hover_text("Dark from the second colour, light from the brush colour")
                        .clicked()
                    {
                        p.gmap = super::gradient::two(brush[0], brush[1]);
                    }
                });
                super::gradient::preset_row(ui, &mut p.gmap);
            }
            Kind::Threshold => {
                histogram_picture(ui, &hist[0], &[p.threshold]);
                ui.add(BarSlider::new(&mut p.threshold, 1.0..=255.0, "Level").icon("mask", tint).in_row());
            }
            Kind::Blur => {
                ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
            }
            Kind::Lens => {
                let l = &mut p.lens;
                ui.add(BarSlider::new(&mut l.radius, 1.0..=60.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
                let mut blades = l.blades.max(2) as f32;
                ui.add(BarSlider::new(&mut blades, 2.0..=10.0, "Blades").icon("scatter", tint).in_row())
                    .on_hover_text("Corners of the iris; 2 is a round opening");
                l.blades = blades.round() as i32;
                ui.add(BarSlider::new(&mut l.turn, 0.0..=180.0, "Turn").icon("rotate", tint).suffix("°").in_row());
                ui.add(BarSlider::new(&mut l.boost, 0.0..=100.0, "Highlights").icon("sparkle", tint).suffix(" %").in_row())
                    .on_hover_text("Bright spots bloom into the shape of the iris");
            }
            Kind::Motion => {
                ui.add(BarSlider::new(&mut p.motion[0], 0.0..=180.0, "Angle").icon("rotate", tint).suffix("°").in_row());
                ui.add(BarSlider::new(&mut p.motion[1], 1.0..=200.0, "Distance").icon("move", tint).suffix(" px").in_row());
            }
            Kind::Radial => {
                use super::blurs::Radial;
                crate::theme::segmented(
                    ui,
                    &mut p.radial,
                    &[(Radial::Spin, "Spin", "Turn round the centre"), (Radial::Zoom, "Zoom", "Streak away from the centre")],
                );
                let (max, suffix) = if p.radial == Radial::Spin { (90.0, "°") } else { (50.0, " %") };
                p.radial_amt = p.radial_amt.min(max);
                ui.add(BarSlider::new(&mut p.radial_amt, 0.0..=max, "Amount").icon("move", tint).suffix(suffix).in_row());
            }
            Kind::Sharpen => {
                ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
                ui.add(BarSlider::new(&mut p.sharp_amt, 0.0..=500.0, "Amount").icon("nib", tint).suffix(" %").in_row());
            }
            Kind::HighPass => {
                ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, "Radius").icon("curve", tint).suffix(" px").decimals(1).in_row());
            }
            Kind::Pixelate => {
                ui.add(BarSlider::new(&mut p.pixel_cell, 2.0..=128.0, "Size").icon("grid", tint).suffix(" px").logarithmic().in_row());
            }
            Kind::Emboss => {
                ui.add(BarSlider::new(&mut p.emboss[0], 0.0..=360.0, "Light").icon("rotate", tint).suffix("°").in_row());
                ui.add(BarSlider::new(&mut p.emboss[1], 0.0..=100.0, "Depth").icon("layers", tint).suffix(" %").in_row());
            }
            Kind::Edges => {
                ui.add(BarSlider::new(&mut p.edge_amt, 0.0..=100.0, "Strength").icon("mask", tint).suffix(" %").in_row());
            }
            Kind::Glow => {
                ui.add(BarSlider::new(&mut p.glow[0], 1.0..=60.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
                ui.add(BarSlider::new(&mut p.glow[1], 0.0..=200.0, "Amount").icon("sparkle", tint).suffix(" %").in_row());
                ui.add(BarSlider::new(&mut p.glow[2], 0.0..=99.0, "Threshold").icon("mask", tint).suffix(" %").in_row())
                    .on_hover_text("Only parts lighter than this glow");
            }
            Kind::Vignette => {
                ui.add(BarSlider::new(&mut p.vignette[0], -100.0..=100.0, "Amount").icon("fog", tint).suffix(" %").in_row())
                    .on_hover_text("Below zero lightens the corners");
                ui.add(BarSlider::new(&mut p.vignette[1], 5.0..=100.0, "Reach").icon("fit", tint).suffix(" %").in_row());
            }
            Kind::Chromatic => {
                ui.add(BarSlider::new(&mut p.fringe, 0.0..=40.0, "Amount").icon("blend", tint).suffix(" px").decimals(1).in_row());
            }
            Kind::Noise => {
                ui.add(BarSlider::new(&mut p.noise_amt, 0.0..=100.0, "Amount").icon("sparkle", tint).suffix(" %").in_row());
            }
            Kind::Quantize => {
                let mut n = p.quant_cols as f32;
                ui.add(BarSlider::new(&mut n, 2.0..=256.0, "Colours").icon("paint", tint).logarithmic().in_row());
                p.quant_cols = n.round() as i32;
            }
            Kind::Dither | Kind::Posterize => {
                let mut n = p.steps as f32;
                ui.add(BarSlider::new(&mut n, 2.0..=16.0, "Levels").icon(kind.icon(), tint).in_row());
                p.steps = n.round() as i32;
            }
            Kind::Halftone => {
                use super::ops::{Dot, ToneInk};
                let h = &mut p.halftone;
                h.colour = brush[1];
                crate::theme::segmented(
                    ui,
                    &mut h.ink,
                    &[
                        (ToneInk::Tone, "Tone", "Dots in the brush colour on a clear layer"),
                        (ToneInk::Mono, "Black and white", "Black dots on white"),
                        (ToneInk::Rgb, "Colour", "One screen each for red, green and blue"),
                    ],
                );
                crate::theme::segmented(
                    ui,
                    &mut h.dot,
                    &[
                        (Dot::Round, "Round", "Round dots"),
                        (Dot::Square, "Square", "Square dots"),
                        (Dot::Diamond, "Diamond", "Diamond dots"),
                        (Dot::Line, "Lines", "Parallel lines that thicken with the tone"),
                    ],
                );
                ui.add(BarSlider::new(&mut h.cell, 3.0..=64.0, "Cell size").icon("grid", tint).suffix(" px").decimals(1).in_row())
                    .on_hover_text("Distance between dots: smaller makes a finer screen");
                ui.add(BarSlider::new(&mut h.angle, 0.0..=180.0, "Angle").icon("rotate", tint).suffix("°").in_row());
                crate::theme::segmented(
                    ui,
                    &mut h.flat,
                    &[
                        (false, "From picture", "Darker parts get bigger dots"),
                        (true, "Even tone", "Fill with one screentone at this density"),
                    ],
                );
                if h.flat {
                    ui.add(BarSlider::new(&mut h.density, 0.0..=100.0, "Density").icon("scatter", tint).suffix(" %").in_row());
                }
            }
            Kind::Offset => {
                let mut xy = p.off_xy.map(|v| v as f32);
                ui.add(BarSlider::new(&mut xy[0], -w..=w, "X").icon("move", tint).suffix(" px").in_row());
                ui.add(BarSlider::new(&mut xy[1], -h..=h, "Y").icon("move", tint).suffix(" px").in_row());
                p.off_xy = xy.map(|v| v.round() as i32);
            }
            Kind::Seamless => {
                ui.add(BarSlider::new(&mut p.seam_blend, 0.02..=0.5, "Blend").icon("patterns", tint).decimals(2).in_row());
            }
        }
        if !kind.whole() && self.pick.sel.is_some() {
            ui.label(egui::RichText::new("Only the selection changes").color(crate::theme::TEXT_MUTED).size(crate::theme::text::SMALL));
        }
    }
}

/// Adjustments share one colour, filters another, the way the menus group them.
fn kind_tint(kind: Kind) -> Color32 {
    match kind {
        Kind::Offset | Kind::Seamless => crate::theme::GROUP_8,
        Kind::Quantize | Kind::Dither | Kind::Posterize => crate::theme::GROUP_7,
        Kind::Pixelate | Kind::Emboss | Kind::Edges | Kind::Glow | Kind::Vignette | Kind::Chromatic | Kind::Halftone => {
            crate::theme::GROUP_5
        }
        k if ADJUSTMENTS.contains(&k) => crate::theme::GROUP_2,
        _ => crate::theme::GROUP_6,
    }
}

fn channel_colour(c: usize) -> Color32 {
    [crate::theme::TEXT, crate::theme::GROUP_1, crate::theme::GROUP_4, crate::theme::GROUP_6][c.min(3)]
}

/// Where Levels' middle grey sits between black and white, on the 0 to 255 scale.
fn gamma_point(l: &[f32; 5]) -> f32 {
    l[0] + (l[2] - l[0]) * 0.5f32.powf(l[1].clamp(0.1, 9.99))
}

fn histogram_picture(ui: &mut egui::Ui, hist: &[u32; 256], marks: &[f32]) {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), GRAPH_H), Sense::hover()).0;
    crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Preview);
    let p = ui.painter();
    p.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
    let top = hist.iter().copied().max().unwrap_or(0).max(1) as f32;
    let bar = rect.width() / 256.0;
    for (i, &n) in hist.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let h = (n as f32 / top).sqrt() * (rect.height() - 2.0);
        let x = rect.left() + i as f32 * bar;
        p.rect_filled(
            ERect::from_min_max(pos2(x, rect.bottom() - h), pos2(x + bar.max(1.0), rect.bottom())),
            0.0,
            crate::theme::TEXT_MUTED,
        );
    }
    for &m in marks {
        let x = rect.left() + m / 255.0 * rect.width();
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], EStroke::new(1.0, crate::theme::TEXT));
    }
}

/// The Curves picture: drag a point, click to add one, right-click a point to take it away (the two ends stay).
fn curve_editor(ui: &mut egui::Ui, pts: &mut Vec<[f32; 2]>, hist: &[u32; 256], ink: Color32) {
    let side = CURVE_SIDE.min(ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::click_and_drag());
    let rect = ERect::from_center_size(rect.center(), vec2(side, side));
    crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Preview);
    let to_screen = |q: [f32; 2]| pos2(rect.left() + q[0] / 255.0 * side, rect.bottom() - q[1] / 255.0 * side);
    let to_value =
        |s: Pos2| [((s.x - rect.left()) / side * 255.0).clamp(0.0, 255.0), ((rect.bottom() - s.y) / side * 255.0).clamp(0.0, 255.0)];
    let grab_id = resp.id.with("grab");
    let reach = crate::theme::size::SNAP_REACH;
    let near = |s: Pos2, pts: &[[f32; 2]]| pts.iter().position(|q| to_screen(*q).distance(s) <= reach);
    if resp.drag_started()
        && let Some(s) = resp.interact_pointer_pos()
    {
        let i = near(s, pts).unwrap_or_else(|| {
            pts.push(to_value(s));
            pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
            near(s, pts).unwrap_or(0)
        });
        ui.data_mut(|m| m.insert_temp(grab_id, i));
    }
    if resp.dragged()
        && let (Some(i), Some(s)) = (ui.data(|m| m.get_temp::<usize>(grab_id)), resp.interact_pointer_pos())
        && i < pts.len()
    {
        let mut v = to_value(s);
        let lo = if i == 0 { 0.0 } else { pts[i - 1][0] + 1.0 };
        let hi = if i + 1 == pts.len() { 255.0 } else { pts[i + 1][0] - 1.0 };
        v[0] = v[0].clamp(lo, hi.max(lo));
        pts[i] = v;
    }
    if resp.clicked()
        && let Some(s) = resp.interact_pointer_pos()
        && near(s, pts).is_none()
    {
        pts.push(to_value(s));
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    }
    if resp.secondary_clicked()
        && let Some(s) = resp.interact_pointer_pos()
        && let Some(i) = near(s, pts)
        && i > 0
        && i + 1 < pts.len()
    {
        pts.remove(i);
    }
    let p = ui.painter();
    p.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
    let top = hist.iter().copied().max().unwrap_or(0).max(1) as f32;
    for (i, &n) in hist.iter().enumerate() {
        if n > 0 {
            let x = rect.left() + i as f32 / 255.0 * side;
            let h = (n as f32 / top).sqrt() * side * 0.5;
            p.line_segment(
                [pos2(x, rect.bottom()), pos2(x, rect.bottom() - h)],
                EStroke::new(1.0, crate::theme::a(crate::theme::TEXT_MUTED, 60)),
            );
        }
    }
    let faint = EStroke::new(1.0, crate::theme::a(crate::theme::TEXT_MUTED, 50));
    for k in 1..4 {
        let t = k as f32 / 4.0 * side;
        p.line_segment([pos2(rect.left() + t, rect.top()), pos2(rect.left() + t, rect.bottom())], faint);
        p.line_segment([pos2(rect.left(), rect.top() + t), pos2(rect.right(), rect.top() + t)], faint);
    }
    p.line_segment([rect.left_bottom(), rect.right_top()], faint);
    let lut = adjust::curve_lut(pts);
    let line: Vec<Pos2> = lut.iter().enumerate().map(|(x, y)| to_screen([x as f32, *y as f32])).collect();
    p.add(egui::Shape::line(line, EStroke::new(1.5, ink)));
    for q in pts.iter() {
        p.circle_filled(to_screen(*q), 3.5, ink);
        p.circle_stroke(to_screen(*q), 3.5, EStroke::new(1.0, crate::theme::BACKGROUND));
    }
}
