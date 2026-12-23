//! Print and scan: three steps in one column beside a picture of the first page.
use super::*;
use theme::size;

/// From this width the steps and the page stand side by side; narrower, the page goes under them.
const SIDE_BY_SIDE: f32 = 640.0;
const STEPS: f32 = 320.0;

fn note(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::TEXT_SECONDARY)).wrap());
}

impl FontTab {
    pub(super) fn paper_view(&mut self, ui: &mut egui::Ui) {
        let wide = ui.available_width() >= SIDE_BY_SIDE;
        let height = ui.available_height();
        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(STEPS, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("font_steps").auto_shrink([false, false]).show(ui, |ui| self.steps(ui));
                });
                ui.add_space(size::GAP_L);
                let room = vec2(ui.available_width(), height);
                self.page_preview(ui, room);
            });
        } else {
            egui::ScrollArea::vertical().id_salt("font_steps").auto_shrink([false, false]).show(ui, |ui| {
                self.steps(ui);
                ui.add_space(size::GAP_L);
                let room = vec2(ui.available_width(), height.max(240.0));
                self.page_preview(ui, room);
            });
        }
    }

    /// The characters that go on the pages.
    fn to_print(&self) -> Vec<char> {
        self.list.iter().copied().filter(|c| !self.only_missing || !self.masks.contains_key(c)).collect()
    }

    fn steps(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "1. Choose the pages");
        theme::kit::prop_row(ui, "Paper", "", |ui| {
            theme::segmented(ui, &mut self.doc.paper, &[(0, "A4", "A4 paper"), (1, "US Letter", "US Letter paper")]);
        });
        theme::kit::prop_row(ui, "Boxes", "", |ui| {
            theme::segmented(
                ui,
                &mut self.doc.box_size,
                &[(0, "Small", sheet::BOXES[0].0), (1, "Medium", sheet::BOXES[1].0), (2, "Large", sheet::BOXES[2].0)],
            );
        });
        theme::kit::switch(ui, &mut self.only_missing, "Only characters not drawn yet", "");
        theme::kit::switch(
            ui,
            &mut self.faint,
            "Faint guide letters to trace",
            "A very pale copy of each character in its box. It is too pale to be picked up when the page is read back",
        );
        let cell = sheet::BOXES[(self.doc.box_size as usize).min(2)].1;
        let per = sheet::grid(self.doc.paper, cell).per_page().max(1);
        let n = self.to_print().len();
        let pages = n.div_ceil(per);
        note(ui, &crate::util::text::pl(format!("{n} character(s), {per} per page, {pages} page(s)")));

        theme::section(ui, "2. Print and fill them in");
        note(
            ui,
            "Print at 100%. Use a dark pen and sit each letter on the baseline. With no printer, draw on the PNGs in a paint program.",
        );
        if theme::btn(ui, "Save template pages…").on_hover_text("PNG pages at 300 dpi, kept together in one new folder").clicked() {
            self.todo.push("template");
        }

        theme::section(ui, "3. Bring them back");
        note(ui, "Scan or photograph the filled pages (flat, in good light), then import them or drop them on the window.");
        if theme::btn_if(ui, !self.doc.layouts.is_empty(), "Import filled pages…")
            .on_hover_text("Scans, photos or edited PNGs of pages saved from this project. Ctrl+Z undoes an import")
            .on_disabled_hover_text("Save template pages first (step 2)")
            .clicked()
        {
            self.todo.push("import");
        }
        let ink = theme::slider(&mut self.threshold, 0.3..=0.7).fixed_decimals(2);
        let tip = "Raise it for pencil or a pale scan; lower it if smudges and paper texture come through";
        theme::slider_row(ui, "Faint ink", tip, false, ink);
    }

    /// The first page as it will print, as large as fits in `room`.
    fn page_preview(&self, ui: &mut egui::Ui, room: egui::Vec2) {
        let cell = sheet::BOXES[(self.doc.box_size as usize).min(2)].1;
        let g = sheet::grid(self.doc.paper, cell);
        let list = self.to_print();
        let per = g.per_page().max(1);
        let k = (room.x / g.w as f32).min(room.y / g.h as f32).max(0.0);
        let (r, _) = ui.allocate_exact_size(vec2(g.w as f32 * k, g.h as f32 * k), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 2.0, theme::TEXT);
        for i in 0..per.min(list.len().max(1)) {
            let (x, y) = g.at(i);
            let b = Rect::from_min_size(r.min + vec2(x as f32 * k, y as f32 * k), vec2(g.cell as f32 * k, g.cell as f32 * k));
            p.rect_stroke(b, 0.0, Stroke::new(0.8, theme::TEXT_MUTED), StrokeKind::Inside);
            if let Some(c) = list.get(i) {
                // A picture of the printed page: its letters scale with the page.
                let font = egui::FontId::proportional((b.height() * 0.22).max(5.0).min(14.0));
                p.text(b.center_top() - vec2(0.0, 1.0), egui::Align2::CENTER_BOTTOM, self.label(*c), font, theme::SEPARATOR);
            }
        }
        for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let c = pos2(r.min.x + (100.0 + cx * (g.w as f32 - 200.0)) * k, r.min.y + (100.0 + cy * (g.h as f32 - 200.0)) * k);
            p.rect_filled(Rect::from_center_size(c, vec2(64.0 * k, 64.0 * k).max(vec2(2.0, 2.0))), 0.0, theme::BACKGROUND);
        }
    }
}
