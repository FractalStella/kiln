// Adding modules back onto the wall.
use super::*;

// picture_of(id): each module's preview picture, embedded by build/app.rs.
include!(concat!(env!("OUT_DIR"), "/module_pictures.rs"));

impl Home {
    pub(super) fn add_window(&mut self, ctx: &egui::Context, missing: &[&'static suite::Module], acts: &mut Vec<Act>) {
        let mut open = true;
        let screen = ctx.content_rect().size();
        egui::Window::new("Add a module")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                let wide = (screen.x - 60.0).min(1180.0).max(300.0);
                ui.set_width(wide);
                if missing.is_empty() {
                    ui.label("Every module is already on your wall.");
                    return;
                }
                let find = ui.add(
                    egui::TextEdit::singleline(&mut self.add_find)
                        .id(egui::Id::unique("home_add_find"))
                        .hint_text("Search modules: paint, sound, dialogue...")
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(10, 7)),
                );
                theme::autofocus(&find);
                let f = self.add_find.trim().to_lowercase();
                ui.add_space(6.0);
                let cols = ((wide / 370.0).floor() as usize).max(1);
                let cw = (wide - 14.0 - 10.0 * (cols as f32 - 1.0)) / cols as f32;
                egui::ScrollArea::vertical()
                    .max_height((screen.y - 180.0).max(240.0))
                    .min_scrolled_height((screen.y - 180.0).max(240.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut shown = 0;
                        if f.is_empty()
                            && let Some(forge) = missing.iter().find(|m| m.id == "engine")
                        {
                            ui.label(
                                egui::RichText::new("START HERE")
                                    .font(egui::FontId::new(crate::theme::text::BODY, theme::logo_font()))
                                    .color(theme::ACCENT),
                            );
                            ui.add_space(3.0);
                            self.add_card(ui, forge, wide - 14.0, acts);
                            ui.add_space(8.0);
                            shown += 1;
                        }
                        for suite::Group { id: g, name: label, .. } in suite::GROUPS {
                            let here: Vec<&&'static suite::Module> = missing
                                .iter()
                                .filter(|m| {
                                    m.group == *g
                                        && !(f.is_empty() && m.id == "engine")
                                        && (f.is_empty()
                                            || [m.title, m.tagline, m.blurb, label].iter().any(|t| t.to_lowercase().contains(&f)))
                                })
                                .collect();
                            if here.is_empty() {
                                continue;
                            }
                            shown += here.len();
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(*label)
                                    .font(egui::FontId::new(crate::theme::text::BODY, theme::logo_font()))
                                    .color(group_colour(g)),
                            );
                            ui.add_space(3.0);
                            for row in here.chunks(cols) {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    for m in row {
                                        self.add_card(ui, m, cw, acts);
                                    }
                                });
                                ui.add_space(8.0);
                            }
                        }
                        if shown == 0 {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("No module matches that.").color(theme::TEXT_MUTED));
                        }
                    });
            });
        self.adding = open && !missing.is_empty();
        if !self.adding {
            self.add_find.clear();
        }
    }

    fn add_card(&mut self, ui: &mut egui::Ui, m: &'static suite::Module, w: f32, acts: &mut Vec<Act>) {
        let (pw, ph) = (112.0f32.min(w * 0.3), 70.0f32.min(w * 0.19));
        let font = egui::FontId::proportional(crate::theme::text::BODY);
        let text_w = (w - pw - 34.0).max(80.0);
        let blurb = {
            let mut job = egui::text::LayoutJob::simple(m.blurb.to_string(), font, theme::TEXT_SECONDARY, text_w);
            job.wrap.max_rows = 3;
            ui.painter().layout_job(job)
        };
        let (r, resp) = ui.allocate_exact_size(vec2(w, 100.0), egui::Sense::click());
        if ui.is_rect_visible(r) {
            let picture = self
                .shots
                .entry(m.id)
                .or_insert_with(|| {
                    picture_of(m.id).and_then(|b| crate::imgfmt::load(b).ok()).map(|i| {
                        let i = i.to_rgba8();
                        crate::ui::texture::upload(
                            &ui.ctx(),
                            format!("module_{}", m.id),
                            [i.width() as usize, i.height() as usize],
                            &i,
                            egui::TextureOptions::LINEAR,
                        )
                    })
                })
                .clone();
            let p = ui.painter();
            let hot = resp.hovered();
            brick_face(p, r, hot, false, false);
            let view = Rect::from_min_size(pos2(r.left() + 10.0, r.center().y - ph * 0.5), vec2(pw, ph));
            match picture {
                Some(t) => {
                    p.image(t.id(), view, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                }
                None => {
                    p.rect_filled(view, 6.0, theme::BACKGROUND);
                    hearth::mark(p, m.id, view.center(), 1.4, hearth::glaze(m.id));
                }
            }
            p.rect_filled(Rect::from_min_size(view.left_bottom(), vec2(pw, 3.0)), 1.0, hearth::glaze(m.id));
            let x = view.right() + 14.0;
            theme::text_fit(
                p,
                pos2(x, r.top() + 19.0),
                egui::Align2::LEFT_CENTER,
                m.title,
                egui::FontId::new(crate::theme::text::HEADING, theme::semibold()),
                theme::TEXT,
                text_w - 92.0,
                false,
            );
            p.galley(pos2(x, r.top() + 34.0), blurb, theme::TEXT_SECONDARY);
            p.text(
                pos2(r.right() - 12.0, r.top() + 19.0),
                egui::Align2::RIGHT_CENTER,
                "+ Add",
                egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                if hot { theme::TEXT } else { theme::ACCENT },
            );
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Add {}", m.title)));
        if resp.on_hover_text(m.blurb).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::Add(m));
        }
    }
}
