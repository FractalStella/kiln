//! The Text tool (QA-0192): a click on the canvas starts a text layer, or reopens the one under the pointer, and the
//! words are typed right there on the canvas, several lines at a time. Font, size, alignment, line spacing and colour
//! stay settings of the layer (`layers::TextLayer`) until it is rasterized.
use super::layers::{self, TextLayer};
use super::{Doc, Paint, Tool};
use eframe::egui;

/// The egui family that draws a font of `layers::FONTS` in the picker and under the caret.
pub fn family(font: u8) -> egui::FontFamily {
    match font {
        0 => egui::FontFamily::Name("medium".into()),
        1 => egui::FontFamily::Proportional,
        2 => egui::FontFamily::Name("display".into()),
        3 => egui::FontFamily::Name("logo".into()),
        _ => egui::FontFamily::Monospace,
    }
}

fn halign(a: layers::Align) -> egui::Align {
    match a {
        layers::Align::Left => egui::Align::Min,
        layers::Align::Centre => egui::Align::Center,
        layers::Align::Right => egui::Align::Max,
    }
}

impl Paint {
    /// A press of the Text tool at (x, y): the text layer under it opens for editing, else a new one starts there.
    pub(super) fn text_press(&mut self, doc: &mut Doc, x: i32, y: i32, button: u8) {
        let hit = (0..doc.stack.list.len()).rev().find(|k| {
            let l = &doc.stack.list[*k];
            l.shown && l.text.as_ref().is_some_and(|t| layers::text_covers(t, x, y)) && !doc.stack.hidden_by_folder(*k)
        });
        if let Some(k) = hit {
            doc.stack.switch(&mut doc.buf, k);
            if doc.stack.list[k].lock_pixels {
                self.status = "This text layer's pixels are locked: unlock it in the Layers panel to change its words".into();
                return;
            }
        } else {
            if self.text.word_auto {
                self.text.word_size = layers::text_default_size(doc.buf.w, doc.buf.h) as f32;
            }
            let ink = self.paint_colour(if button == 2 { 2 } else { 1 });
            let mut t = TextLayer::new(x, y, self.text.word_size.round().max(1.0) as u32, ink);
            t.font = self.text.word_font;
            t.align = self.text.word_align;
            t.gap = self.text.word_gap;
            doc.stack.add_text(&mut doc.buf, t);
        }
        self.text.text_edit = Some(doc.stack.list[doc.stack.active].uid);
        self.text.text_synced = None;
        self.text.text_fresh = true;
        self.text.text_focus = true;
        Self::mark_changed(doc);
    }

    /// Leaves the layer `uid` that was being typed in: a text layer left with no words goes, and the layer `back` that
    /// is current stays current.
    fn text_leave(d: &mut Doc, uid: u32, back: u32) {
        let blank = d.stack.list.iter().find(|l| l.uid == uid).and_then(|l| l.text.as_ref()).is_some_and(|t| t.blank());
        if !blank {
            return;
        }
        if let Some(k) = d.stack.list.iter().position(|l| l.uid == uid) {
            d.stack.switch(&mut d.buf, k);
            d.stack.remove(&mut d.buf);
        }
        if let Some(k) = d.stack.list.iter().position(|l| l.uid == back) {
            d.stack.switch(&mut d.buf, k);
        }
    }

    /// Every frame: keeps the tool bar's font, size, alignment and spacing in step with the current text layer, and
    /// puts the typing box on the canvas while one is being edited.
    pub(super) fn text_ui(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        let Some(d) = doc.as_mut() else {
            self.text.text_edit = None;
            return;
        };
        let now = d.stack.list[d.stack.active].uid;
        if let Some(u) = self.text.text_edit
            && (self.tool != Tool::Text || u != now)
        {
            Self::text_leave(d, u, now);
            self.text.text_edit = None;
        }
        if self.tool != Tool::Text {
            self.text.text_synced = None;
            return;
        }
        let Some(mut t) = d.stack.list[d.stack.active].text.clone() else {
            self.text.text_synced = None;
            return;
        };
        let before = t.clone();
        let editing = self.text.text_edit == Some(now);
        if self.text.text_synced != Some(now) {
            self.text.word_font = t.font;
            self.text.word_size = t.size as f32;
            self.text.word_align = t.align;
            self.text.word_gap = t.gap;
            self.text.word_auto = false;
            self.text.text_synced = Some(now);
            self.text.text_c1 = self.paint_colour(1);
        } else if self.text.text_dirty {
            t.font = self.text.word_font;
            t.size = (self.text.word_size.round().max(1.0) as u32).min(layers::TEXT_MAX);
            t.align = self.text.word_align;
            t.gap = self.text.word_gap.clamp(*layers::TEXT_GAP.start(), *layers::TEXT_GAP.end());
        }
        self.text.text_dirty = false;
        let c1 = self.paint_colour(1);
        if c1 != self.text.text_c1 {
            self.text.text_c1 = c1;
            if editing && c1[3] != 0 {
                t.ink = c1;
            }
        }
        if editing {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                Self::text_leave(d, now, now);
                self.text.text_edit = None;
            } else {
                self.text_box(ctx, &mut t);
            }
        }
        if t != before && d.stack.list.get(d.stack.active).is_some_and(|l| l.uid == now) {
            d.stack.retext(&mut d.buf, t, std::mem::take(&mut self.text.text_fresh));
            Self::mark_changed(d);
        }
    }

    /// The typing box over the text: transparent letters (the layer's own pixels show through) with the caret and
    /// selection drawn by the editor, laid out in the layer's font, size, alignment and line spacing at the canvas zoom.
    /// A turned or flipped view cannot lay letters over the layer's own, so the box then shows its letters upright on
    /// a card at the text's top-left corner on screen.
    fn text_box(&mut self, ctx: &egui::Context, t: &mut TextLayer) {
        let z = self.view.zoom;
        let (w, h) = layers::text_measure(t);
        let w = w.max(t.size as i32);
        let turned = self.view.rot != 0.0 || self.view.flip_w.is_some();
        let at = if turned {
            let corners = [(0, 0), (w, 0), (0, h), (w, h)].map(|(dx, dy)| self.to_screen((t.x + dx) as f32, (t.y + dy) as f32));
            corners.iter().fold(corners[0], |m, p| m.min(*p))
        } else {
            self.to_screen(t.x as f32, t.y as f32)
        };
        let width = w as f32 * z + 2.0;
        let font = egui::FontId::new(t.size as f32 * z, family(t.font));
        let line_height = Some(layers::text_line_step(t) * z);
        let ink = if turned { egui::Color32::from_rgb(t.ink[0], t.ink[1], t.ink[2]) } else { egui::Color32::TRANSPARENT };
        let align = halign(t.align);
        let mut words = t.words.clone();
        let focus = std::mem::take(&mut self.text.text_focus);
        let mut moved = egui::Vec2::ZERO;
        egui::Area::new(egui::Id::unique("paint_text_edit")).order(egui::Order::Middle).fixed_pos(at).show(ctx, |ui| {
            let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                let mut job = egui::text::LayoutJob::simple(text.as_str().to_string(), font.clone(), ink, f32::INFINITY);
                job.halign = align;
                for s in &mut job.sections {
                    s.format.line_height = line_height;
                }
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let out = crate::theme::kit::TextEdit::multiline(&mut words)
                .id(egui::Id::unique("paint_text_box"))
                .font(font.clone())
                .frame(if turned { crate::theme::card() } else { egui::Frame::NONE })
                .margin(egui::Margin::ZERO)
                .desired_width(width)
                .desired_rows(1)
                .lock_focus(true)
                .layouter(&mut layouter)
                .show(ui);
            if focus {
                out.response.request_focus();
            }
            ui.painter().rect_stroke(
                out.response.rect.expand(3.0),
                2.0,
                egui::Stroke::new(1.0, crate::theme::ACCENT),
                egui::StrokeKind::Outside,
            );
            if !turned {
                // The grip at the box's corner: drag it to move the text.
                let grip = egui::Rect::from_center_size(out.response.rect.left_top() - egui::vec2(11.0, 11.0), egui::vec2(16.0, 16.0));
                let r = ui.interact(grip, egui::Id::unique("paint_text_grip"), egui::Sense::drag()).on_hover_text("Drag to move the text");
                ui.painter().rect_filled(grip, 3.0, crate::theme::DOCK);
                crate::theme::glyph(ui.painter(), "move", grip.center(), crate::theme::GROUP_7);
                if r.dragged() {
                    moved += r.drag_delta();
                }
            }
        });
        if moved != egui::Vec2::ZERO {
            let id = egui::Id::unique("paint_text_move");
            let rest: egui::Vec2 = ctx.data(|d| d.get_temp::<egui::Vec2>(id)).unwrap_or_default() + moved / z;
            let whole = egui::vec2(rest.x.round(), rest.y.round());
            ctx.data_mut(|d| d.insert_temp(id, rest - whole));
            t.x += whole.x as i32;
            t.y += whole.y as i32;
        }
        if words != t.words {
            t.words = words.replace('\r', "");
        }
    }

    /// The Text tool's values (QA-0192), for the tool bar: font picker, size, alignment
    /// and line spacing. They change the current text layer, or the next one when none is current.
    pub(super) fn text_values(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{BarSlider, GROUP_7, size};
        let mut changed = false;
        let (icon, _) = ui.allocate_exact_size(egui::vec2(18.0, size::CONTROL), egui::Sense::hover());
        crate::theme::glyph(ui.painter(), "font", icon.center(), GROUP_7);
        let name = layers::FONTS[usize::from(self.text.word_font).min(layers::FONTS.len() - 1)].0;
        let shown = egui::RichText::new(name).font(egui::FontId::new(crate::theme::text::BODY, family(self.text.word_font)));
        crate::theme::kit::ComboBox::from_id_salt("paint_text_font").width(150.0).selected_text(shown).show_ui(ui, |ui| {
            for (i, (label, _)) in layers::FONTS.iter().enumerate() {
                let i = i as u8;
                let item = egui::RichText::new(*label).font(egui::FontId::new(crate::theme::text::BODY, family(i)));
                if crate::theme::kit::selectable_label(ui, self.text.word_font == i, item).clicked() {
                    self.text.word_font = i;
                    changed = true;
                }
            }
        });
        let size_changed = ui
            .add_sized(
                [150.0, size::CONTROL],
                BarSlider::new(&mut self.text.word_size, 6.0..=layers::TEXT_MAX as f32, "Size")
                    .suffix(" px")
                    .logarithmic()
                    .icon("text", GROUP_7),
            )
            .on_hover_text("Size of the letters")
            .changed();
        if size_changed {
            self.text.word_auto = false;
            changed = true;
        }
        for (a, icon) in layers::ALIGNS.iter().zip(["left", "fit", "right"]) {
            let on = self.text.word_align == *a;
            if crate::theme::icon_text_button(ui, icon, a.name(), on, "How the lines of the text sit against each other").clicked() && !on {
                self.text.word_align = *a;
                changed = true;
            }
        }
        let mut gap = self.text.word_gap as f32;
        let gap_changed = ui
            .add_sized(
                [150.0, size::CONTROL],
                BarSlider::new(&mut gap, *layers::TEXT_GAP.start() as f32..=*layers::TEXT_GAP.end() as f32, "Lines")
                    .suffix(" %")
                    .icon("rows", GROUP_7),
            )
            .on_hover_text("Space between lines")
            .changed();
        if gap_changed {
            self.text.word_gap = gap.round() as u32;
            changed = true;
        }
        self.text.text_dirty |= changed;
    }
}
