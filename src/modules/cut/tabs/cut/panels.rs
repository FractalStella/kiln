use super::*;
use egui::{Pos2, Stroke};

fn num(ui: &mut egui::Ui, l: &str, v: &mut f32, lo: f32, hi: f32, sp: f32, suf: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(l).color(theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(theme::drag_value(v).range(lo..=hi).speed(sp).suffix(suf).max_decimals(2));
        });
    });
}
fn resp_wheel_zoom(ui: &egui::Ui, rect: Rect) -> f32 {
    ui.input(|i| if i.pointer.hover_pos().is_some_and(|q| rect.contains(q)) { i.zoom_delta() } else { 1.0 })
}
fn head(ui: &mut egui::Ui, t: &str) {
    ui.add(
        egui::Label::new(egui::RichText::new(t).font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())).color(theme::TEXT))
            .truncate(),
    );
    ui.add_space(4.0);
}

impl Cut {
    pub(super) fn sel_active(&self) -> Option<(usize, f32)> {
        match self.sel {
            Sel::Clip(i) if self.doc.clips.get(i).is_some_and(|c| c.track == 0) => Some((i, self.doc.clips[i].start)),
            _ => None,
        }
    }
    fn snap(&self) -> f32 {
        0.5 / self.doc.fps.max(1) as f32
    }
    fn drop_item(&mut self, i: usize, item: &str) {
        match self.doc.clips[i].apply(item) {
            Ok(()) => {
                self.sel = Sel::Clip(i);
                self.insp = match item.split(':').next() {
                    Some("fx") => 1,
                    Some("anim") => 2,
                    Some("key") => 3,
                    Some("mask") => 4,
                    _ => 0,
                };
                if item == "anim:zoomon" {
                    self.tool = Tool::Zoom;
                    self.kb_start = None;
                }
            }
            Err(e) => notify(Level::Warn, e.to_string()),
        }
    }

    pub(super) fn timeline(&mut self, ui: &mut egui::Ui) {
        let th = (ui.available_height() * 0.36).clamp(200.0, 380.0);
        egui::Panel::bottom("cut_timeline").default_size(th).size_range(170.0..=560.0).resizable(true).frame(theme::card()).show(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    let has = matches!(self.sel, Sel::Clip(_));
                    if ui
                        .add_enabled(has, crate::theme::kit::Button::new("✂ Split").min_size(vec2(0.0, crate::theme::size::CONTROL)))
                        .on_disabled_hover_text("Pick a clip on the timeline first")
                        .on_hover_text("S - cut the selected clip at the playhead")
                        .clicked()
                    {
                        self.todo.push("split");
                    }
                    if crate::theme::btn_if(ui, !matches!(self.sel, Sel::None), crate::theme::danger("Delete"))
                        .on_disabled_hover_text("Select something first")
                        .on_hover_text("Delete - remove the selected clip or title")
                        .clicked()
                    {
                        self.todo.push("delete");
                    }
                    if ui
                        .add_enabled(
                            self.sel_active().is_some(),
                            crate::theme::kit::Button::new("◆ Keyframe").min_size(vec2(0.0, crate::theme::size::CONTROL)),
                        )
                        .on_disabled_hover_text("Pick a clip or title first")
                        .on_hover_text("K - keep the selected clip's position, size and turn at the playhead (animate between keyframes)")
                        .clicked()
                    {
                        if let Some((i, s)) = self.sel_active() {
                            let sn = self.snap();
                            self.doc.clips[i].add_key(self.head - s, sn);
                            self.insp = 2;
                        }
                    }
                    if ui
                        .add(crate::theme::kit::Button::new("Close gaps").min_size(vec2(0.0, crate::theme::size::CONTROL)))
                        .on_hover_text("Move the V1 clips together so nothing black shows between them")
                        .clicked()
                    {
                        self.todo.push("pack");
                    }
                    ui.separator();
                    crate::theme::kit::toggle_value(ui, &mut self.snapping, "Snap")
                        .on_hover_text("N - edges stick to other edges and the playhead");
                    ui.label(egui::RichText::new(clock(self.head)).monospace().size(crate::theme::text::BODY).color(theme::ACCENT))
                        .on_hover_text("Where the playhead is");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::btn(ui, "Fit").on_hover_text("Show the whole timeline").clicked() {
                            self.pps = ((ui.ctx().content_rect().width() - 160.0) / (self.doc.end() + 2.0)).clamp(8.0, 240.0);
                        }
                        ui.spacing_mut().slider_width = 100.0;
                        ui.add(theme::slider(&mut self.pps, 8.0..=240.0).show_value(false))
                            .on_hover_text("Zoom the timeline (+ and -, or Ctrl+wheel)");
                        ui.label(egui::RichText::new("Zoom").color(theme::TEXT_MUTED));
                    });
                });
                ui.add_space(4.0);
                let nl = self.doc.layers() + 1;
                let rows: Vec<(String, u8, u8)> = std::iter::once(("FX".to_string(), 4u8, 0u8))
                    .chain((0..nl).rev().map(|l| (format!("V{}", l + 1), 0u8, l as u8)))
                    .chain([("Sound 1".to_string(), 1, 0), ("Sound 2".to_string(), 2, 0), ("Titles".to_string(), 3, 0)])
                    .collect();
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    let (lab, ruler) = (64.0, 20.0);
                    let row = ((ui.available_height() - ruler - 8.0) / rows.len() as f32).clamp(28.0, 56.0);
                    let width = (lab + (self.doc.end() + 20.0) * self.pps).max(ui.available_width());
                    let (rect, bg) =
                        ui.allocate_exact_size(vec2(width, ruler + row * rows.len() as f32 + 8.0), egui::Sense::click_and_drag());
                    let p = ui.painter_at(rect);
                    let x0 = rect.left() + lab;
                    let pps = self.pps;
                    let step = [0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0].into_iter().find(|s| s * pps >= 56.0).unwrap_or(120.0);
                    let mut t = 0.0;
                    while x0 + t * pps < rect.right() {
                        let x = x0 + t * pps;
                        p.line_segment([pos2(x, rect.top()), pos2(x, rect.top() + ruler)], Stroke::new(1.0, theme::SEPARATOR));
                        p.text(
                            pos2(x + 4.0, rect.top() + 2.0),
                            egui::Align2::LEFT_TOP,
                            clock(t),
                            egui::FontId::proportional(crate::theme::text::SMALL),
                            theme::TEXT_MUTED,
                        );
                        t += step;
                    }
                    let row_y = |k: usize| rect.top() + ruler + 4.0 + k as f32 * row;
                    let row_of = |track: u8, layer: u8| rows.iter().position(|r| r.1 == track && (track != 0 || r.2 == layer)).unwrap_or(1);
                    for (k, (n, _, _)) in rows.iter().enumerate() {
                        let r = Rect::from_min_size(pos2(rect.left(), row_y(k)), vec2(rect.width(), row - 3.0));
                        p.rect_filled(r, 3.0, theme::DOCK);
                        p.text(
                            pos2(rect.left() + 6.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            n,
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::TEXT_MUTED,
                        );
                    }
                    if (bg.clicked() || bg.dragged())
                        && let Some(q) = bg.interact_pointer_pos()
                    {
                        if q.y < rect.top() + ruler + 4.0 || bg.clicked() {
                            self.head = ((q.x - x0) / pps).max(0.0);
                            if bg.clicked() && q.y > rect.top() + ruler {
                                self.sel = Sel::None;
                            }
                        }
                    }
                    let (mut pick, mut moved, mut dropped): (Option<Sel>, Option<(Sel, f32, Option<u8>)>, Option<(usize, String)>) =
                        (None, None, None);
                    for (i, c) in self.doc.clips.iter().enumerate() {
                        let k = row_of(c.track.min(2), c.layer);
                        let r = Rect::from_min_size(pos2(x0 + c.start * pps, row_y(k)), vec2((c.len * pps).max(4.0), row - 3.0));
                        let resp = ui.interact(r, ui.scope_id().with(("cut_clip", i)), egui::Sense::click_and_drag());
                        let on = self.sel == Sel::Clip(i);
                        let hov = resp.dnd_hover_payload::<Item>().is_some();
                        p.rect_filled(
                            r,
                            4.0,
                            if c.track == 0 { crate::theme::GROUP_6 } else { crate::theme::GROUP_4 }
                                .gamma_multiply(if c.mute && c.track > 0 { 0.5 } else { 1.0 }),
                        );
                        if on || hov {
                            p.rect_stroke(r, 4.0, Stroke::new(if hov { 2.5 } else { 1.5 }, theme::ACCENT), egui::StrokeKind::Inside);
                        }
                        let mut label = self.doc.media.get(c.media).map_or_else(|| "missing".to_string(), name);
                        let badges: Vec<&str> = [
                            (!c.fx.is_empty(), "fx"),
                            (c.key.mode > 0, "key"),
                            (!c.masks.is_empty(), "mask"),
                            ((c.speed() - 1.0).abs() > 0.01 || c.reverse, "speed"),
                        ]
                        .iter()
                        .filter(|b| b.0)
                        .map(|b| b.1)
                        .collect();
                        if !badges.is_empty() {
                            label = format!("{label}  · {}", badges.join(" · "));
                        }
                        p.with_clip_rect(r.shrink(3.0)).text(
                            r.left_center() + vec2(6.0 + c.trans.as_ref().map_or(0.0, |tr| (tr.dur * pps).max(6.0)), -4.0),
                            egui::Align2::LEFT_CENTER,
                            label,
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::BACKGROUND, // dark text on a group-coloured fill
                        );
                        for kf in &c.keys {
                            let kx = r.left() + kf.t * pps;
                            let kc = pos2(kx, r.bottom() - 7.0);
                            p.add(egui::Shape::convex_polygon(
                                vec![kc + vec2(0.0, -4.5), kc + vec2(4.5, 0.0), kc + vec2(0.0, 4.5), kc + vec2(-4.5, 0.0)],
                                theme::DECORATION,
                                Stroke::NONE,
                            ));
                        }
                        if let Some(tr) = &c.trans {
                            let w = (tr.dur * pps).max(6.0);
                            let tr_r = Rect::from_min_size(r.min, vec2(w, r.height()));
                            p.rect_filled(tr_r, 4.0, crate::theme::a(crate::theme::TEXT, 40));
                            p.text(
                                tr_r.center_top() + vec2(0.0, 2.0),
                                egui::Align2::CENTER_TOP,
                                "⋈",
                                egui::FontId::proportional(crate::theme::text::SMALL),
                                theme::BACKGROUND, // dark text on a group-coloured fill
                            );
                        }
                        if c.fin > 0.0 {
                            p.line_segment(
                                [r.left_bottom(), pos2(r.left() + c.fin * pps, r.top())],
                                Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 90)),
                            );
                        }
                        if c.fout > 0.0 {
                            p.line_segment(
                                [pos2(r.right() - c.fout * pps, r.top()), r.right_bottom()],
                                Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 90)),
                            );
                        }
                        if let Some(it) = resp.dnd_release_payload::<Item>() {
                            dropped = Some((i, it.0.clone()));
                        }
                        if resp.clicked() {
                            pick = Some(Sel::Clip(i));
                        }
                        if resp.dragged() {
                            pick = Some(Sel::Clip(i));
                            let layer = if c.track == 0 {
                                ui.ctx().pointer_interact_pos().and_then(|q| {
                                    let k = ((q.y - row_y(0)) / row).floor();
                                    (k >= 0.0 && (k as usize) < nl).then(|| rows[k as usize].2)
                                })
                            } else {
                                None
                            };
                            moved = Some((Sel::Clip(i), resp.drag_delta().x / pps, layer));
                        }
                        let near_edge = resp.hover_pos().is_some_and(|q| (q.x - r.left()).abs() < 7.0 || (q.x - r.right()).abs() < 7.0)
                            && r.width() > 18.0;
                        if near_edge || self.trimming.is_some_and(|t| t.0 == i) {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if resp.drag_started()
                            && let Some(q) = ui.input(|x| x.pointer.press_origin())
                            && r.width() > 18.0
                        {
                            if (q.x - r.left()).abs() < 7.0 {
                                self.trimming = Some((i, true));
                            } else if (q.x - r.right()).abs() < 7.0 {
                                self.trimming = Some((i, false));
                            }
                        }
                        crate::ui::menu::right_click(&resp, |ui| {
                            pick = Some(Sel::Clip(i));
                            for (what, icon, label, keys) in [
                                ("split", "", "Split at the playhead", "S"),
                                ("duplicate", "duplicate", "Duplicate", "Ctrl+D"),
                                ("delete", "delete", "Delete", "Del"),
                                ("ripple", "delete", "Delete and close the gap", "Shift+Del"),
                            ] {
                                if crate::ui::menu::item(ui, icon, &format!("{label}  {keys}")).clicked() {
                                    self.todo.push(what);
                                    ui.close();
                                }
                            }
                        });
                    }
                    if let Some((i, left)) = self.trimming {
                        if let (Some(q), true) = (ui.ctx().pointer_interact_pos(), ui.input(|x| x.pointer.primary_down()))
                            && i < self.doc.clips.len()
                        {
                            let mut at = ((q.x - x0) / pps).max(0.0);
                            if self.snapping {
                                at = editing::snapped(&self.doc, Sel::Clip(i), self.head, at, 0.0, 8.0 / pps);
                            }
                            let media = self.doc.media.get(self.doc.clips[i].media).cloned().unwrap_or_default();
                            editing::trim(&mut self.doc.clips[i], &media, left, at);
                            moved = None;
                        } else {
                            self.trimming = None;
                        }
                    }
                    for (i, a) in self.doc.adjust.iter().enumerate() {
                        let r = Rect::from_min_size(pos2(x0 + a.start * pps, row_y(0)), vec2((a.len * pps).max(8.0), row - 3.0));
                        let resp = ui.interact(r, ui.scope_id().with(("cut_adjust", i)), egui::Sense::click_and_drag());
                        p.rect_filled(r, 4.0, crate::theme::GROUP_8.gamma_multiply(if a.fx.on { 1.0 } else { 0.4 }));
                        if self.sel == Sel::Adjust(i) {
                            p.rect_stroke(r, 4.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                        }
                        p.with_clip_rect(r.shrink(3.0)).text(
                            r.left_center() + vec2(6.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            fx_def(&a.fx.kind).map_or("Effect", |d| d.name),
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::BACKGROUND, // dark text on a group-coloured fill
                        );
                        if resp.clicked() {
                            pick = Some(Sel::Adjust(i));
                        }
                        if resp.dragged() {
                            pick = Some(Sel::Adjust(i));
                            moved = Some((Sel::Adjust(i), resp.drag_delta().x / pps, None));
                        }
                        crate::ui::menu::right_click(&resp, |ui| {
                            pick = Some(Sel::Adjust(i));
                            for (what, label) in [("duplicate", "Duplicate"), ("delete", "Delete")] {
                                if crate::ui::menu::item(ui, what, label).clicked() {
                                    self.todo.push(what);
                                    ui.close();
                                }
                            }
                        });
                    }
                    let fx_lane = Rect::from_min_size(pos2(x0, row_y(0)), vec2(rect.right() - x0, row - 3.0));
                    if self.doc.adjust.is_empty() {
                        p.text(
                            fx_lane.left_center() + vec2(8.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            "Drag an effect here to apply it to everything for a stretch of time",
                            egui::FontId::proportional(crate::theme::text::SMALL),
                            theme::TEXT_MUTED,
                        );
                    }
                    let lane = ui.interact(fx_lane, ui.scope_id().with("cut_fx_lane"), egui::Sense::hover());
                    if lane.dnd_hover_payload::<Item>().is_some() {
                        p.rect_stroke(fx_lane, 4.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside);
                    }
                    let mut lane_drop = lane
                        .dnd_release_payload::<Item>()
                        .zip(ui.ctx().pointer_interact_pos())
                        .map(|(it, q)| (it.0.clone(), (q.x - x0) / pps));
                    let wheel = resp_wheel_zoom(ui, rect);
                    if wheel != 1.0 {
                        self.pps = (self.pps * wheel).clamp(8.0, 240.0);
                    }
                    if let Some((item, at)) = lane_drop.take() {
                        match item.strip_prefix("fx:") {
                            Some(effect) => self.add_adjust(effect, at),
                            None => notify(Level::Info, "Only effects go on the FX row".to_string()),
                        }
                    }
                    for (i, t) in self.doc.titles.iter().enumerate() {
                        let r =
                            Rect::from_min_size(pos2(x0 + t.start * pps, row_y(rows.len() - 1)), vec2((t.len * pps).max(4.0), row - 3.0));
                        let resp = ui.interact(r, ui.scope_id().with(("cut_title", i)), egui::Sense::click_and_drag());
                        p.rect_filled(r, 4.0, crate::theme::GROUP_2);
                        if self.sel == Sel::Title(i) {
                            p.rect_stroke(r, 4.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                        }
                        p.with_clip_rect(r.shrink(3.0)).text(
                            r.left_center() + vec2(6.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            &t.text,
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::BACKGROUND, // dark text on a group-coloured fill
                        );
                        if resp.clicked() {
                            pick = Some(Sel::Title(i));
                        }
                        if resp.dragged() {
                            pick = Some(Sel::Title(i));
                            moved = Some((Sel::Title(i), resp.drag_delta().x / pps, None));
                        }
                    }
                    if let Some(s) = pick {
                        self.sel = s;
                    }
                    if !ui.input(|x| x.pointer.any_down()) {
                        self.grabbed = None;
                    }
                    if let Some((what, d, layer)) = moved
                        && self.trimming.is_none()
                    {
                        let now = match what {
                            Sel::Clip(i) => self.doc.clips.get(i).map(|c| (c.start, c.len)),
                            Sel::Title(i) => self.doc.titles.get(i).map(|t| (t.start, t.len)),
                            Sel::Adjust(i) => self.doc.adjust.get(i).map(|a| (a.start, a.len)),
                            Sel::None => None,
                        };
                        if let Some((start, len)) = now {
                            let free = (self.grabbed.filter(|g| g.0 == what).map_or(start, |g| g.1) + d).max(0.0);
                            self.grabbed = Some((what, free));
                            let to = if self.snapping { editing::snapped(&self.doc, what, self.head, free, len, 8.0 / pps) } else { free };
                            match what {
                                Sel::Clip(i) => {
                                    let c = &mut self.doc.clips[i];
                                    c.start = to;
                                    if let Some(l) = layer {
                                        c.layer = l;
                                    }
                                }
                                Sel::Title(i) => self.doc.titles[i].start = to,
                                Sel::Adjust(i) => self.doc.adjust[i].start = to,
                                Sel::None => {}
                            }
                        }
                    }
                    if let Some((i, it)) = dropped {
                        self.drop_item(i, &it);
                    }
                    let hx = x0 + self.head * pps;
                    let strip = ui.interact(
                        Rect::from_min_max(pos2(x0, rect.top()), pos2(rect.right(), rect.top() + ruler + 2.0)),
                        ui.scope_id().with("cut_ruler"),
                        egui::Sense::click_and_drag(),
                    );
                    let grab = ui.interact(
                        Rect::from_min_max(pos2(hx - 6.0, rect.top()), pos2(hx + 6.0, rect.bottom())),
                        ui.scope_id().with("cut_playhead"),
                        egui::Sense::click_and_drag(),
                    );
                    if grab.hovered() || grab.dragged() || strip.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    for r in [&strip, &grab] {
                        if (r.dragged() || r.clicked())
                            && let Some(q) = r.interact_pointer_pos()
                        {
                            self.head = ((q.x - x0) / pps).max(0.0);
                        }
                    }
                    p.line_segment(
                        [pos2(hx, rect.top()), pos2(hx, rect.bottom())],
                        Stroke::new(if grab.hovered() || grab.dragged() { 3.0 } else { 2.0 }, theme::ACCENT),
                    );
                    p.add(egui::Shape::convex_polygon(
                        vec![pos2(hx - 7.0, rect.top()), pos2(hx + 7.0, rect.top()), pos2(hx, rect.top() + 11.0)],
                        theme::ACCENT,
                        Stroke::NONE,
                    ));
                });
            },
        );
    }

    pub(super) fn bin(&mut self, ui: &mut egui::Ui) {
        let bw = (ui.available_width() * 0.2).clamp(210.0, 300.0);
        let bmax = (ui.available_width() * 0.3).max(210.0);
        egui::Panel::left("cut_bin").default_size(bw).size_range(190.0..=bmax).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                theme::segmented(
                    ui,
                    &mut self.bin_tab,
                    &[
                        (0, "Media", "Your video, sound and pictures"),
                        (1, "Effects", "Looks, keying and masks: drag onto a clip"),
                        (2, "Transitions", "Drag onto the second of two clips"),
                        (3, "Animate", "Zooms and pans: drag onto a clip"),
                    ],
                );
                ui.add_space(6.0);
                let target = self.sel_active().map(|s| s.0);
                let mut apply: Option<String> = None;
                if self.bin_tab != 0 {
                    self.thumbs.tick(ui.ctx());
                }
                let thumbs = std::mem::take(&mut self.thumbs);
                let mut adjust: Option<String> = None;
                let mut row = |ui: &mut egui::Ui, id: String, label: &str, tip: &str, col: Color32| {
                    let hot_id = egui::Id::unique(("cut_item_hot", id.as_str()));
                    let hot: bool = ui.data(|d| d.get_temp(hot_id)).unwrap_or(false);
                    let r = ui
                        .dnd_drag_source(egui::Id::unique(("cut_item", id.as_str())), Item(id.clone()), |ui| {
                            egui::Frame::new().fill(theme::DOCK).corner_radius(6.0).inner_margin(egui::Margin::symmetric(6, 4)).show(
                                ui,
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (d, _) = ui.allocate_exact_size(vec2(68.0, 38.0), egui::Sense::hover());
                                        thumbs.paint(ui, d, &id, hot);
                                        ui.painter().rect_stroke(d, 3.0, Stroke::new(1.5, col), egui::StrokeKind::Outside);
                                        ui.add(egui::Label::new(egui::RichText::new(label).color(theme::TEXT)).truncate());
                                    });
                                },
                            );
                        })
                        .response
                        .on_hover_text(format!("{tip}\nDrag onto a clip, or double-click to use it on the selected clip"));
                    ui.data_mut(|d| d.insert_temp(hot_id, r.contains_pointer()));
                    if let Some(effect) = id.strip_prefix("fx:") {
                        crate::ui::menu::right_click(&r, |ui| {
                            if crate::ui::menu::item(ui, "plus", "Add to the FX row at the playhead").clicked() {
                                adjust = Some(effect.to_string());
                                ui.close();
                            }
                        });
                    }
                    if r.double_clicked() {
                        apply = Some(id);
                    }
                    ui.add_space(2.0);
                };
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.bin_tab {
                    1 => {
                        let mut g = "";
                        for d in FX {
                            if d.group != g {
                                g = d.group;
                                theme::section(ui, g);
                            }
                            row(ui, format!("fx:{}", d.id), d.name, d.tip, crate::theme::GROUP_8);
                        }
                        theme::section(ui, "Keying");
                        row(
                            ui,
                            "key:chroma".into(),
                            "Green / blue screen",
                            "Chroma key: one colour turns see-through (pick it on the viewer)",
                            crate::theme::GROUP_4,
                        );
                        row(ui, "key:luma".into(), "Luma key", "Dark (or bright) parts turn see-through", crate::theme::TEXT_SECONDARY);
                        theme::section(ui, "Masks");
                        for s in ["rectangle", "ellipse", "freehand"] {
                            row(
                                ui,
                                format!("mask:{s}"),
                                &format!("{} mask", s[..1].to_uppercase() + &s[1..]),
                                "Show only part of the clip; edit its shape on the viewer",
                                crate::theme::GROUP_2,
                            );
                        }
                    }
                    2 => {
                        for (id, n) in TRANSITIONS {
                            row(ui, format!("tr:{id}"), n, "Blends in from the clip before it on the same track", crate::theme::GROUP_6);
                        }
                    }
                    3 => {
                        for (id, n, tip) in ANIMS {
                            row(ui, format!("anim:{id}"), n, tip, theme::DECORATION);
                        }
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("K keyframes position, size and rotation.").small().color(theme::TEXT_MUTED));
                    }
                    _ => {
                        if self.doc.media.is_empty() {
                            ui.label(
                                egui::RichText::new(if self.probing.is_empty() {
                                    "Your video, audio and pictures appear here."
                                } else {
                                    "Reading your files…"
                                })
                                .color(theme::TEXT_SECONDARY),
                            );
                            ui.add_space(6.0);
                            if ui.add(crate::theme::kit::Button::new("Add media…").min_size(vec2(0.0, 28.0))).clicked() {
                                self.todo.push("import");
                            }
                            return;
                        }
                        ui.add_space(4.0);
                        let mut add = None;
                        let used: Vec<usize> = self.doc.clips.iter().map(|c| c.media).collect();
                        for (i, m) in self.doc.media.iter().enumerate() {
                            let (r, resp) =
                                crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 44.0), egui::Sense::click(), "Media clip");
                            let p = ui.painter();
                            p.rect_filled(r, 6.0, if resp.hovered() { theme::HOVER } else { theme::BAR });
                            let col = if m.still {
                                crate::theme::GROUP_2
                            } else if m.video {
                                crate::theme::GROUP_6
                            } else {
                                crate::theme::GROUP_4
                            };
                            let thr = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(48.0, 32.0));
                            p.rect_filled(thr, 4.0, col);
                            p.text(
                                thr.center(),
                                egui::Align2::CENTER_CENTER,
                                if m.still {
                                    "PIC"
                                } else if m.video {
                                    "VIDEO"
                                } else {
                                    "AUDIO"
                                },
                                egui::FontId::proportional(crate::theme::text::SMALL),
                                theme::BACKGROUND, // dark text on a group-coloured fill
                            );
                            let c = p.with_clip_rect(Rect::from_min_max(pos2(thr.right() + 8.0, r.top()), r.max - vec2(30.0, 0.0)));
                            c.text(
                                pos2(thr.right() + 8.0, r.top() + 14.0),
                                egui::Align2::LEFT_CENTER,
                                name(m),
                                egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                                theme::TEXT,
                            );
                            c.text(
                                pos2(thr.right() + 8.0, r.top() + 31.0),
                                egui::Align2::LEFT_CENTER,
                                format!(
                                    "{}{}",
                                    if m.still { "picture".to_string() } else { clock(m.dur) },
                                    if used.contains(&i) { "  · on the timeline" } else { "" }
                                ),
                                egui::FontId::proportional(crate::theme::text::SMALL),
                                theme::TEXT_MUTED,
                            );
                            let br = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(24.0, 24.0));
                            if ui.put(br, crate::theme::kit::Button::new("+")).on_hover_text("Put at the end of the timeline").clicked()
                                || resp.double_clicked()
                            {
                                add = Some(i);
                            }
                            resp.on_hover_text(&m.path);
                            ui.add_space(3.0);
                        }
                        if let Some(i) = add {
                            self.add_clip(i);
                        }
                    }
                });
                drop(row);
                self.thumbs = thumbs;
                if let Some(effect) = adjust {
                    let at = self.head;
                    self.add_adjust(&effect, at);
                }
                if let Some(id) = apply {
                    match target {
                        Some(i) => self.drop_item(i, &id),
                        None => notify(Level::Info, "Select a video clip first (or drag the effect onto it)".to_string()),
                    }
                }
            })
        });
    }

    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        if matches!(self.sel, Sel::None) {
            return;
        }
        let iw = (ui.available_width() * 0.24).clamp(230.0, 320.0);
        let (head_t, snap) = (self.head, self.snap());
        egui::Panel::right("cut_props").default_size(iw).size_range(210.0..=380.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| match self.sel {
                Sel::Clip(i) if i < self.doc.clips.len() => {
                    let m = self.doc.media.get(self.doc.clips[i].media).cloned().unwrap_or_default();
                    head(ui, &name(&m));
                    let video = self.doc.clips[i].track == 0;
                    if video {
                        theme::segmented(
                            ui,
                            &mut self.insp,
                            &[
                                (0, "Clip", "Timing, speed, fades, sound"),
                                (1, "Effects", "Looks on this clip"),
                                (2, "Motion", "Position, size, turn, crop and keyframes"),
                                (3, "Key", "Green screen / luma key"),
                                (4, "Masks", "Show only part of the clip"),
                            ],
                        );
                        ui.add_space(4.0);
                    } else {
                        self.insp = 0;
                    }
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let local = head_t - self.doc.clips[i].start;
                        let c = &mut self.doc.clips[i];
                        match self.insp {
                            1 => {
                                if c.fx.is_empty() {
                                    crate::forge_ui::empty(ui, "plus", "No effects yet", "Drag one from Effects (left) onto the clip.");
                                }
                                let mut del = None;
                                let mut up = None;
                                for (k, f) in c.fx.iter_mut().enumerate() {
                                    let Some(d) = fx_def(&f.kind) else { continue };
                                    ui.horizontal(|ui| {
                                        crate::theme::kit::checkbox(ui, &mut f.on, egui::RichText::new(d.name).strong())
                                            .on_hover_text("On / off");
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if crate::theme::icon_btn(ui, "close", "").on_hover_text("Remove").clicked() {
                                                del = Some(k);
                                            }
                                            if k > 0 && crate::theme::icon_btn(ui, "up", "").on_hover_text("Apply earlier").clicked() {
                                                up = Some(k);
                                            }
                                        });
                                    });
                                    if f.v.len() < d.params.len() {
                                        f.v = (0..d.params.len()).map(|j| f.val(j)).collect();
                                    }
                                    for (j, (pn, lo, hi, _)) in d.params.iter().enumerate() {
                                        num(ui, pn, &mut f.v[j], *lo, *hi, (hi - lo) / 200.0, "");
                                    }
                                    ui.separator();
                                }
                                if let Some(k) = del {
                                    c.fx.remove(k);
                                }
                                if let Some(k) = up {
                                    c.fx.swap(k, k - 1);
                                }
                                crate::theme::kit::menu_button(ui, "+ Add effect", |ui| {
                                    for d in FX {
                                        if crate::ui::menu::item(ui, "", &d.name).on_hover_text(d.tip).clicked() {
                                            c.fx.push(Fx::new(d.id));
                                            ui.close();
                                        }
                                    }
                                });
                                theme::section(ui, "Transition in");
                                let mut has = c.trans.is_some();
                                if crate::forge_ui::toggle(ui, &mut has, "Blend in from the clip before", "") {
                                    c.trans = has.then(|| Trans { kind: "fade".into(), dur: 0.8f32.min(c.len * 0.5) });
                                }
                                if let Some(t) = &mut c.trans {
                                    crate::theme::kit::ComboBox::from_id_salt("cut_tr").selected_text(trans_name(&t.kind)).show_ui(
                                        ui,
                                        |ui| {
                                            for (id, n) in TRANSITIONS {
                                                crate::theme::kit::selectable_value(ui, &mut t.kind, id.to_string(), n);
                                            }
                                        },
                                    );
                                    num(ui, "Length", &mut t.dur, 0.1, 5.0, 0.02, " s");
                                }
                            }
                            2 => {
                                let xf_now = c.xf_at(local.clamp(0.0, c.len));
                                let mut xf = xf_now;
                                theme::section(ui, if c.keys.is_empty() { "Position and size" } else { "At the playhead" });
                                num(ui, "Left / right", &mut xf.x, -2.0, 2.0, 0.002, "");
                                num(ui, "Up / down", &mut xf.y, -2.0, 2.0, 0.002, "");
                                num(ui, "Size", &mut xf.s, 0.05, 10.0, 0.005, "x");
                                num(ui, "Turn", &mut xf.r, -360.0, 360.0, 0.5, "°");
                                theme::section(ui, "Crop");
                                for (k, l) in ["Left", "Top", "Right", "Bottom"].iter().enumerate() {
                                    num(ui, l, &mut xf.crop[k], 0.0, 0.9, 0.002, "");
                                }
                                if xf != xf_now {
                                    c.set_xf_at(local.clamp(0.0, c.len), xf, snap);
                                }
                                theme::section(ui, "Keyframes");
                                ui.horizontal(|ui| {
                                    if crate::theme::btn(ui, "◆ Add at playhead").on_hover_text("K").clicked() {
                                        c.add_key(local.clamp(0.0, c.len), snap);
                                    }
                                    if !c.keys.is_empty()
                                        && crate::theme::btn_any(ui, crate::theme::danger("Clear"))
                                            .on_hover_text("Remove all keyframes (keeps the first look)")
                                            .clicked()
                                    {
                                        c.xf = c.keys[0].xf;
                                        c.keys.clear();
                                    }
                                });
                                let mut del = None;
                                for (k, kf) in c.keys.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(format!("◆ {}", clock(kf.t))).color(theme::DECORATION));
                                        crate::theme::kit::ComboBox::from_id_salt(("cut_ease", k))
                                            .width(110.0)
                                            .selected_text(EASES[kf.ease as usize % 4])
                                            .show_ui(ui, |ui| {
                                                for (e, n) in EASES.iter().enumerate() {
                                                    crate::theme::kit::selectable_value(ui, &mut kf.ease, e as u8, *n);
                                                }
                                            });
                                        if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                            del = Some(k);
                                        }
                                    });
                                }
                                if let Some(k) = del {
                                    c.keys.remove(k);
                                }
                                ui.add_space(4.0);
                                if crate::theme::btn_any(ui, "Zoom in on… (draw on the viewer)")
                                    .on_hover_text("Draw the starting frame, then the ending frame (Ken Burns)")
                                    .clicked()
                                {
                                    self.tool = Tool::Zoom;
                                    self.kb_start = None;
                                }
                            }
                            3 => {
                                theme::segmented(
                                    ui,
                                    &mut c.key.mode,
                                    &[
                                        (0, "Off", "No keying"),
                                        (1, "Colour", "Chroma key: a colour turns see-through"),
                                        (2, "Brightness", "Luma key: dark parts turn see-through"),
                                    ],
                                );
                                if c.key.mode == 1 {
                                    ui.horizontal(|ui| {
                                        ui.label("Colour");
                                        let mut col = Color32::from_rgb(c.key.color[0], c.key.color[1], c.key.color[2]);
                                        if crate::theme::kit::color_edit_button_srgba(ui, &mut col).changed() {
                                            c.key.color = [col.r(), col.g(), col.b()];
                                        }
                                        if crate::theme::btn(ui, "Pick on viewer").clicked() {
                                            self.tool = Tool::Pick;
                                        }
                                    });
                                    num(ui, "Similarity", &mut c.key.sim, 0.01, 1.0, 0.002, "");
                                    num(ui, "Edge blend", &mut c.key.blend, 0.0, 1.0, 0.002, "");
                                    num(ui, "Spill removal", &mut c.key.spill, 0.0, 1.0, 0.005, "");
                                }
                                if c.key.mode == 2 {
                                    num(ui, "Threshold", &mut c.key.luma, 0.0, 1.0, 0.002, "");
                                    num(ui, "Tolerance", &mut c.key.tol, 0.0, 1.0, 0.002, "");
                                    num(ui, "Softness", &mut c.key.soft, 0.0, 1.0, 0.002, "");
                                }
                                ui.label(
                                    egui::RichText::new(
                                        "Put the keyed clip on V2 above a background clip on V1 (drag it up on the timeline).",
                                    )
                                    .small()
                                    .color(theme::TEXT_MUTED),
                                );
                            }
                            4 => {
                                ui.horizontal(|ui| {
                                    for (k, s) in SHAPES.iter().enumerate() {
                                        if crate::theme::btn_any(ui, format!("+ {s}")).on_hover_text("Draw it on the viewer").clicked() {
                                            self.tool = Tool::Mask;
                                            self.new_mask = Some(k as u8);
                                            self.draft.clear();
                                        }
                                    }
                                });
                                let mut del = None;
                                for (k, mk) in c.masks.iter_mut().enumerate() {
                                    let on = self.mask_sel == Some(k);
                                    ui.horizontal(|ui| {
                                        if crate::theme::kit::selectable_label(
                                            ui,
                                            on,
                                            format!("{} mask {}", SHAPES[mk.shape as usize % 3], k + 1),
                                        )
                                        .clicked()
                                        {
                                            self.mask_sel = Some(k);
                                            self.tool = Tool::Mask;
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                                del = Some(k);
                                            }
                                        });
                                    });
                                    if on {
                                        num(ui, "Feather", &mut mk.feather, 0.0, 0.3, 0.001, "");
                                        crate::forge_ui::toggle(ui, &mut mk.invert, "Invert (hide the inside)", "");
                                        ui.horizontal(|ui| {
                                            if crate::theme::btn_any(ui, "◆ Key shape here")
                                                .on_hover_text("Animate the mask: keep its shape at the playhead")
                                                .clicked()
                                            {
                                                let pts = mk.pts_at(local);
                                                if mk.keys.is_empty() {
                                                    mk.keys.push(MaskKey { t: 0.0, pts: pts.clone() });
                                                }
                                                if !mk.keys.iter().any(|q| (q.t - local).abs() <= snap) {
                                                    mk.keys.push(MaskKey { t: local.max(0.0), pts });
                                                    mk.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
                                                }
                                            }
                                            if !mk.keys.is_empty()
                                                && crate::theme::btn_any(ui, crate::theme::danger("Clear keys")).clicked()
                                            {
                                                mk.pts = mk.pts_at(local);
                                                mk.keys.clear();
                                            }
                                        });
                                        if !mk.keys.is_empty() {
                                            ui.label(
                                                egui::RichText::new(format!("{} shape keyframes", mk.keys.len()))
                                                    .small()
                                                    .color(theme::DECORATION),
                                            );
                                        }
                                    }
                                }
                                if let Some(k) = del {
                                    c.masks.remove(k);
                                    self.mask_sel = None;
                                }
                                if c.masks.is_empty() {
                                    ui.label(
                                        egui::RichText::new(
                                            "Add a shape, then drag on the viewer to draw it. Drag its points to change it.",
                                        )
                                        .small()
                                        .color(theme::TEXT_MUTED),
                                    );
                                }
                            }
                            _ => {
                                theme::section(ui, "Timing");
                                num(ui, "Starts at", &mut c.start, 0.0, 36000.0, 0.05, " s");
                                let room = if m.still { 3600.0 } else { m.dur };
                                if !m.still {
                                    num(ui, "Begins in the file at", &mut c.off, 0.0, (room - 0.1).max(0.0), 0.05, " s");
                                }
                                let maxl = if m.still { 3600.0 } else { ((room - c.off) / c.speed()).max(0.1) };
                                num(ui, "Length", &mut c.len, 0.1, maxl, 0.05, " s");
                                if !m.still {
                                    theme::section(ui, "Speed");
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        ui.spacing_mut().button_padding.x = 2.0;
                                        let each = ((ui.available_width() - 12.0) / 5.0).floor().max(24.0);
                                        for (v, l) in [(0.25, "¼x"), (0.5, "½x"), (1.0, "1x"), (2.0, "2x"), (4.0, "4x")] {
                                            let on = (c.speed - v).abs() < 0.001;
                                            if ui.add_sized(egui::vec2(each, 22.0), crate::theme::kit::Button::selectable(on, l)).clicked()
                                            {
                                                c.speed = v;
                                            }
                                        }
                                    });
                                    num(ui, "Speed", &mut c.speed, 0.1, 16.0, 0.01, "x");
                                    crate::forge_ui::toggle(ui, &mut c.reverse, "Play backwards", "");
                                }
                                theme::section(ui, "Look and sound");
                                num(ui, "Fade in", &mut c.fin, 0.0, 10.0, 0.02, " s");
                                num(ui, "Fade out", &mut c.fout, 0.0, 10.0, 0.02, " s");
                                if video {
                                    num(ui, "Opacity", &mut c.opacity, 0.0, 1.0, 0.005, "");
                                    crate::theme::kit::ComboBox::from_id_salt("cut_layer")
                                        .selected_text(format!("Track V{}", c.layer + 1))
                                        .show_ui(ui, |ui| {
                                            for l in 0..6u8 {
                                                crate::theme::kit::selectable_value(ui, &mut c.layer, l, format!("V{}", l + 1));
                                            }
                                        });
                                }
                                if m.audio {
                                    num(ui, "Volume", &mut c.vol, 0.0, 4.0, 0.01, "x");
                                    crate::forge_ui::toggle(ui, &mut c.mute, "Mute its sound", "");
                                }
                            }
                        }
                    });
                }
                Sel::Adjust(i) if i < self.doc.adjust.len() => {
                    let a = &mut self.doc.adjust[i];
                    head(ui, fx_def(&a.fx.kind).map_or("Effect", |d| d.name));
                    ui.label(
                        egui::RichText::new("On the FX row: it changes everything underneath while it lasts")
                            .small()
                            .color(theme::TEXT_MUTED),
                    );
                    crate::theme::kit::checkbox(ui, &mut a.fx.on, "On");
                    crate::theme::kit::ComboBox::from_id_salt("cut_adjust_kind")
                        .selected_text(fx_def(&a.fx.kind).map_or("Effect", |d| d.name))
                        .show_ui(ui, |ui| {
                            for d in FX {
                                if crate::theme::kit::selectable_label(ui, a.fx.kind == d.id, d.name).clicked() && a.fx.kind != d.id {
                                    a.fx = Fx::new(d.id);
                                }
                            }
                        });
                    if let Some(d) = fx_def(&a.fx.kind) {
                        if a.fx.v.len() < d.params.len() {
                            a.fx.v = (0..d.params.len()).map(|j| a.fx.val(j)).collect();
                        }
                        for (j, (pn, lo, hi, _)) in d.params.iter().enumerate() {
                            num(ui, pn, &mut a.fx.v[j], *lo, *hi, (hi - lo) / 200.0, "");
                        }
                    }
                    theme::section(ui, "Timing");
                    num(ui, "Starts at", &mut a.start, 0.0, 36000.0, 0.05, " s");
                    num(ui, "Length", &mut a.len, 0.1, 36000.0, 0.05, " s");
                }
                Sel::Title(i) if i < self.doc.titles.len() => {
                    let t = &mut self.doc.titles[i];
                    head(ui, "Title");
                    ui.add(crate::theme::kit::TextEdit::multiline(&mut t.text).desired_rows(2).desired_width(f32::INFINITY));
                    theme::section(ui, "Timing");
                    num(ui, "Starts at", &mut t.start, 0.0, 36000.0, 0.05, " s");
                    num(ui, "Length", &mut t.len, 0.2, 600.0, 0.05, " s");
                    theme::section(ui, "Look");
                    num(ui, "Text size", &mut t.size, 12.0, 300.0, 0.5, "");
                    num(ui, "Height on screen", &mut t.y, 0.0, 1.0, 0.005, "");
                }
                _ => {}
            })
        });
    }

    pub(super) fn viewer(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
            let full = ui.max_rect();
            let (bar_h, tools_h) = (40.0, 34.0);
            let all = Rect::from_min_max(pos2(full.min.x, full.min.y + tools_h), pos2(full.max.x, full.max.y - bar_h)).shrink(12.0);
            let ar = self.doc.w as f32 / self.doc.h.max(1) as f32;
            let w = all.width().min(all.height() * ar);
            let r = Rect::from_center_size(all.center(), vec2(w, w / ar));
            crate::wallpaper::exclude(r);
            ui.painter().rect_filled(r, 2.0, crate::theme::BACKGROUND);
            match &self.frame {
                Some(t) => {
                    let s = t.size_vec2();
                    let k = (r.width() / s.x).min(r.height() / s.y);
                    ui.painter().image(
                        t.id(),
                        Rect::from_center_size(r.center(), s * k),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        crate::theme::TEXT,
                    );
                }
                None => {
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        if self.doc.clips.is_empty() {
                            "Add media, then put clips on the timeline"
                        } else {
                            "Nothing on the video tracks here"
                        },
                        egui::FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT_MUTED,
                    );
                }
            }
            for t in self.doc.titles.iter().filter(|t| self.head >= t.start && self.head < t.start + t.len) {
                ui.painter().text(
                    pos2(r.center().x, r.top() + r.height() * t.y.clamp(0.0, 1.0)),
                    egui::Align2::CENTER_CENTER,
                    &t.text,
                    egui::FontId::new(t.size * r.height() / 1080.0, theme::semibold()),
                    crate::theme::TEXT,
                );
            }
            let strip = Rect::from_min_size(pos2(full.center().x - 210.0, full.min.y + 4.0), vec2(420.0, tools_h - 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(strip).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                let en = self.sel_active().is_some();
                for (t, l, tip) in [
                    (Tool::Off, "Select", "Esc - no on-viewer tool"),
                    (Tool::Move, "Move", "Drag to move the clip, wheel to resize, drag the dot to turn"),
                    (Tool::Crop, "Crop", "Drag the picture's edges"),
                    (Tool::Mask, "Mask", "Draw and edit masks"),
                    (Tool::Zoom, "Zoom in on…", "Draw where the shot starts, then where it ends"),
                    (Tool::Pick, "Pick key colour", "Click the colour to turn see-through"),
                ] {
                    if ui
                        .add_enabled(
                            en || t == Tool::Off,
                            crate::theme::kit::Button::new(l).selected(self.tool == t).min_size(vec2(0.0, 24.0)),
                        )
                        .on_disabled_hover_text("Pick a clip or title first")
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.tool = t;
                        self.kb_start = None;
                        self.new_mask = None;
                        if t == Tool::Pick {
                            self.insp = 3;
                        }
                        if t == Tool::Mask {
                            self.insp = 4;
                        }
                    }
                }
            });
            if self.sel_active().is_none() && self.tool != Tool::Off {
                self.tool = Tool::Off;
            }
            self.viewer_tools(ui, r);
            let tr = Rect::from_min_max(pos2(full.min.x + 12.0, full.max.y - bar_h), full.max - vec2(12.0, 4.0));
            let fps = self.doc.fps.max(1) as f32;
            let end = self.doc.end();
            ui.scope_builder(egui::UiBuilder::new().max_rect(tr).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                let cw = 5.0 * 36.0 + 200.0;
                ui.add_space(((ui.available_width() - cw) / 2.0).max(0.0));
                let b = |ui: &mut egui::Ui, t: &str, tip: &str| {
                    ui.add_sized(
                        [32.0, 28.0],
                        crate::theme::kit::Button::new(t).wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(32.0, 28.0)),
                    )
                    .on_hover_text(tip)
                    .clicked()
                };
                if b(ui, "|◀", "Home - to the start") {
                    self.head = 0.0;
                }
                if b(ui, "‹", "Left arrow - one frame back") {
                    self.head = (self.head - 1.0 / fps).max(0.0);
                }
                let playing = self.playing.is_some();
                if ui
                    .add_sized(
                        [40.0, 30.0],
                        crate::theme::kit::Button::new(
                            egui::RichText::new(if playing { "⏸" } else { "▶" }).size(crate::theme::text::ICON).color(crate::theme::TEXT),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .min_size(vec2(40.0, 30.0)),
                    )
                    .on_hover_text(if playing { "Pause (Space)" } else { "Play (Space)" })
                    .clicked()
                {
                    self.toggle_play(ui.ctx());
                }
                let (lr, _) = ui.allocate_exact_size(vec2(180.0, 30.0), egui::Sense::hover());
                ui.painter().rect_filled(lr, 6.0, theme::BAR);
                ui.painter().rect_stroke(lr, 6.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
                ui.painter().text(
                    lr.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{}  /  {}", clock(self.head), clock(end)),
                    egui::FontId::monospace(crate::theme::text::BODY),
                    theme::DECORATION,
                );
                if b(ui, "›", "Right arrow - one frame on") {
                    self.head += 1.0 / fps;
                }
                if b(ui, "▶|", "End - to the end") {
                    self.head = end;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.available_width() < 130.0 {
                        return;
                    }
                    if ui
                        .add(
                            crate::theme::kit::Button::new(
                                egui::RichText::new(format!("{}x{} · {} fps", self.doc.w, self.doc.h, self.doc.fps))
                                    .small()
                                    .color(theme::TEXT_MUTED),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Video size and frame rate (set in Export)")
                        .clicked()
                    {
                        self.export_open = true;
                    }
                });
            });
        });
    }

    fn viewer_tools(&mut self, ui: &mut egui::Ui, r: Rect) {
        let Some((i, start)) = self.sel_active() else { return };
        let snap = self.snap();
        let local = (self.head - start).clamp(0.0, self.doc.clips[i].len);
        let plane = self.doc.plane(i);
        let xf = self.doc.clips[i].xf_at(local);
        let to_frame = |u: [f32; 2]| -> [f32; 2] {
            let fx = plane[0] + u[0] * plane[2];
            let fy = plane[1] + u[1] * plane[3];
            [0.5 + (fx - 0.5) * xf.s + xf.x, 0.5 + (fy - 0.5) * xf.s + xf.y]
        };
        let to_screen = |f: [f32; 2]| pos2(r.left() + f[0] * r.width(), r.top() + f[1] * r.height());
        let from_screen_pic = |p: Pos2| -> [f32; 2] {
            let f = [(p.x - r.left()) / r.width(), (p.y - r.top()) / r.height()];
            let fx = (f[0] - 0.5 - xf.x) / xf.s.max(0.01) + 0.5;
            let fy = (f[1] - 0.5 - xf.y) / xf.s.max(0.01) + 0.5;
            [((fx - plane[0]) / plane[2].max(1e-3)).clamp(-0.5, 1.5), ((fy - plane[1]) / plane[3].max(1e-3)).clamp(-0.5, 1.5)]
        };
        let pic = Rect::from_two_pos(to_screen(to_frame([0.0, 0.0])), to_screen(to_frame([1.0, 1.0])));
        let resp = ui.interact(r.expand(40.0), ui.scope_id().with("cut_viewer_tool"), egui::Sense::click_and_drag());
        let p = ui.painter_at(r.expand(40.0));
        let pointer = resp.interact_pointer_pos();
        let ember = Stroke::new(1.5, theme::ACCENT);
        match self.tool {
            Tool::Move => {
                p.rect_stroke(pic, 0.0, ember, egui::StrokeKind::Outside);
                let knob = pic.center_top() - vec2(0.0, 18.0);
                p.line_segment([pic.center_top(), knob], ember);
                p.circle_filled(knob, 5.0, theme::ACCENT);
                if resp.drag_started()
                    && let Some(q) = pointer
                {
                    self.vdrag = Some(VDrag { kind: if q.distance(knob) < 10.0 { 2 } else { 0 }, from: q, xf, pts: vec![] });
                }
                if let (Some(d), Some(q)) = (&self.vdrag, pointer) {
                    let mut n = d.xf;
                    if d.kind == 2 {
                        let c = to_screen([0.5 + xf.x, 0.5 + xf.y]);
                        let a0 = (d.from - c).angle();
                        let a1 = (q - c).angle();
                        n.r = d.xf.r + (a1 - a0).to_degrees();
                    } else {
                        n.x = d.xf.x + (q.x - d.from.x) / r.width();
                        n.y = d.xf.y + (q.y - d.from.y) / r.height();
                    }
                    if resp.dragged() {
                        self.doc.clips[i].set_xf_at(local, n, snap);
                    }
                }
                if resp.hovered() {
                    let z = ui.input(|i| i.smooth_scroll_delta.y);
                    if z != 0.0 {
                        let mut n = xf;
                        n.s = (n.s * (1.0 + z * 0.002)).clamp(0.05, 10.0);
                        self.doc.clips[i].set_xf_at(local, n, snap);
                    }
                }
            }
            Tool::Crop => {
                let cr = xf.crop;
                let inner = Rect::from_min_max(
                    pic.min + vec2(cr[0] * pic.width(), cr[1] * pic.height()),
                    pic.max - vec2(cr[2] * pic.width(), cr[3] * pic.height()),
                );
                p.rect_stroke(pic, 0.0, Stroke::new(1.0, theme::TEXT_MUTED), egui::StrokeKind::Outside);
                p.rect_stroke(inner, 0.0, ember, egui::StrokeKind::Outside);
                let edges = [
                    pos2(inner.left(), inner.center().y),
                    pos2(inner.center().x, inner.top()),
                    pos2(inner.right(), inner.center().y),
                    pos2(inner.center().x, inner.bottom()),
                ];
                for e in edges {
                    p.rect_filled(Rect::from_center_size(e, vec2(9.0, 9.0)), 1.0, theme::ACCENT);
                }
                if resp.drag_started()
                    && let Some(q) = pointer
                {
                    if let Some(k) = edges.iter().position(|e| e.distance(q) < 14.0) {
                        self.vdrag = Some(VDrag { kind: 3 + k, from: q, xf, pts: vec![] });
                    }
                }
                if let (Some(d), Some(q)) = (&self.vdrag, pointer)
                    && resp.dragged()
                    && d.kind >= 3
                {
                    let k = d.kind - 3;
                    let mut n = d.xf;
                    let dv = if k % 2 == 0 { (q.x - d.from.x) / pic.width() } else { (q.y - d.from.y) / pic.height() };
                    n.crop[k] = (d.xf.crop[k] + if k < 2 { dv } else { -dv }).clamp(0.0, 0.9);
                    self.doc.clips[i].set_xf_at(local, n, snap);
                }
            }
            Tool::Mask => {
                let c = &mut self.doc.clips[i];
                for (k, m) in c.masks.iter().enumerate() {
                    let pts = Mask::poly(m.shape, &m.pts_at(local));
                    let sp: Vec<Pos2> = pts.iter().map(|u| to_screen(to_frame(*u))).collect();
                    if sp.len() > 1 {
                        p.add(egui::Shape::closed_line(
                            sp,
                            Stroke::new(
                                if self.mask_sel == Some(k) { 2.0 } else { 1.0 },
                                if self.mask_sel == Some(k) { theme::ACCENT } else { theme::TEXT_SECONDARY },
                            ),
                        ));
                    }
                }
                if let Some(shape) = self.new_mask {
                    if shape < 2 {
                        if resp.drag_started()
                            && let Some(q) = pointer
                        {
                            self.draft = vec![from_screen_pic(q), from_screen_pic(q)];
                        }
                        if resp.dragged()
                            && let Some(q) = pointer
                            && self.draft.len() == 2
                        {
                            self.draft[1] = from_screen_pic(q);
                        }
                        if !self.draft.is_empty() {
                            let d = Mask::poly(shape, &self.draft);
                            p.add(egui::Shape::closed_line(d.iter().map(|u| to_screen(to_frame(*u))).collect(), ember));
                        }
                        if resp.drag_stopped() && self.draft.len() == 2 {
                            c.masks.push(Mask { shape, pts: std::mem::take(&mut self.draft), ..Mask::default() });
                            self.mask_sel = Some(c.masks.len() - 1);
                            self.new_mask = None;
                        }
                    } else {
                        if resp.clicked()
                            && let Some(q) = pointer
                        {
                            self.draft.push(from_screen_pic(q));
                        }
                        let sp: Vec<Pos2> = self.draft.iter().map(|u| to_screen(to_frame(*u))).collect();
                        for s in &sp {
                            p.circle_filled(*s, 3.5, theme::ACCENT);
                        }
                        if sp.len() > 1 {
                            p.add(egui::Shape::line(sp, ember));
                        }
                        if (resp.double_clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter))) && self.draft.len() >= 3 {
                            c.masks.push(Mask { shape: 2, pts: std::mem::take(&mut self.draft), ..Mask::default() });
                            self.mask_sel = Some(c.masks.len() - 1);
                            self.new_mask = None;
                        }
                    }
                } else if let Some(k) = self.mask_sel.filter(|k| *k < c.masks.len()) {
                    let m = &mut c.masks[k];
                    let pts = m.pts_at(local);
                    let hs: Vec<Pos2> = pts.iter().map(|u| to_screen(to_frame(*u))).collect();
                    for h in &hs {
                        p.rect_filled(Rect::from_center_size(*h, vec2(8.0, 8.0)), 1.0, theme::ACCENT);
                    }
                    if resp.drag_started()
                        && let Some(q) = pointer
                    {
                        let hit = hs.iter().position(|h| h.distance(q) < 10.0);
                        self.vdrag = Some(VDrag { kind: hit.map_or(10, |h| 11 + h), from: q, xf, pts: pts.clone() });
                    }
                    if resp.dragged()
                        && let (Some(d), Some(q)) = (&self.vdrag, pointer)
                        && d.kind >= 10
                    {
                        let a = from_screen_pic(d.from);
                        let b = from_screen_pic(q);
                        let dv = [b[0] - a[0], b[1] - a[1]];
                        let n: Vec<[f32; 2]> = d
                            .pts
                            .iter()
                            .enumerate()
                            .map(|(j, u)| if d.kind == 10 || d.kind == 11 + j { [u[0] + dv[0], u[1] + dv[1]] } else { *u })
                            .collect();
                        m.set_pts_at(local, n, snap);
                    }
                }
            }
            Tool::Zoom => {
                let fr = |a: Pos2, b: Pos2| -> [f32; 4] {
                    let (x0, y0) = ((a.x.min(b.x) - r.left()) / r.width(), (a.y.min(b.y) - r.top()) / r.height());
                    let w = ((a.x - b.x).abs() / r.width()).max((a.y - b.y).abs() / r.height()).clamp(0.05, 1.0);
                    [x0.clamp(0.0, 1.0 - w), y0.clamp(0.0, 1.0 - w), w, w]
                };
                let show = |f: [f32; 4], col: Color32, t: &str| {
                    let rr = Rect::from_min_size(
                        pos2(r.left() + f[0] * r.width(), r.top() + f[1] * r.height()),
                        vec2(f[2] * r.width(), f[3] * r.height()),
                    );
                    p.rect_stroke(rr, 0.0, Stroke::new(2.0, col), egui::StrokeKind::Inside);
                    p.text(
                        rr.left_top() + vec2(4.0, 4.0),
                        egui::Align2::LEFT_TOP,
                        t,
                        egui::FontId::proportional(crate::theme::text::BODY),
                        col,
                    );
                };
                if let Some(s) = self.kb_start {
                    show(s, theme::SUCCESS, "Start");
                }
                p.text(
                    r.center_bottom() - vec2(0.0, 10.0),
                    egui::Align2::CENTER_BOTTOM,
                    if self.kb_start.is_none() { "Drag the frame the shot starts on" } else { "Now drag the frame it ends on" },
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT,
                );
                if resp.drag_started()
                    && let Some(q) = pointer
                {
                    self.vdrag = Some(VDrag { kind: 20, from: q, xf, pts: vec![] });
                }
                if let (Some(d), Some(q)) = (&self.vdrag, pointer)
                    && d.kind == 20
                {
                    let f = fr(d.from, q);
                    show(f, theme::ACCENT, if self.kb_start.is_none() { "Start" } else { "End" });
                    if resp.drag_stopped() {
                        match self.kb_start.take() {
                            None => self.kb_start = Some(f),
                            Some(a) => {
                                let c = &mut self.doc.clips[i];
                                let crop = c.xf.crop;
                                c.keys = vec![
                                    Key { t: 0.0, xf: Xf::framing(a, crop), ease: 3 },
                                    Key { t: c.len, xf: Xf::framing(f, crop), ease: 3 },
                                ];
                                self.tool = Tool::Off;
                                self.insp = 2;
                            }
                        }
                    }
                }
            }
            Tool::Pick => {
                p.text(
                    r.center_bottom() - vec2(0.0, 10.0),
                    egui::Align2::CENTER_BOTTOM,
                    "Click the colour that should turn see-through",
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT,
                );
                if resp.clicked()
                    && let (Some(q), Some((w, h, px))) = (pointer, &self.px)
                {
                    let (x, y) =
                        ((((q.x - r.left()) / r.width()) * *w as f32) as usize, (((q.y - r.top()) / r.height()) * *h as f32) as usize);
                    if x < *w && y < *h {
                        let o = (y * w + x) * 4;
                        let c = &mut self.doc.clips[i];
                        c.key.color = [px[o], px[o + 1], px[o + 2]];
                        if c.key.mode == 0 {
                            c.key.mode = 1;
                        }
                        self.tool = Tool::Off;
                        self.insp = 3;
                    }
                }
            }
            Tool::Off => {}
        }
        if resp.drag_stopped() {
            self.vdrag = None;
        }
    }
}
