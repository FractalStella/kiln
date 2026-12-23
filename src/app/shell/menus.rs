use super::*;
use crate::ui::window;

pub(super) const ABOUT_TITLE: &str = "About Kiln";
pub(super) const PALETTE_TITLE: &str = crate::ui::search::TITLE;

impl Shell {
    pub(super) fn open_about(&mut self) {
        use std::io::Read;
        let mut text = String::new();
        let _ =
            flate2::read::GzDecoder::new(&include_bytes!(concat!(env!("OUT_DIR"), "/third_party.txt.gz"))[..]).read_to_string(&mut text);
        self.info = Some(Info::About(text.lines().map(String::from).collect()));
    }

    pub(super) fn about_window(&mut self, ctx: &egui::Context) {
        let Some(Info::About(lines)) = &self.info else { return };
        let mut open = true;
        window::Window::new(ABOUT_TITLE).open(&mut open).collapsible(false).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::hover()); hearth::wordmark(ui.painter(), egui::pos2(hr.left(), hr.center().y));
            ui.painter().text(egui::pos2(hr.left() + 104.0, hr.center().y + 2.0), egui::Align2::LEFT_CENTER, format!("v{}", crate::update::VERSION), egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_MUTED);
            ui.label(egui::RichText::new("Tools for making games.").color(theme::TEXT_SECONDARY));
            ui.add_space(8.0); ui.strong("Third-party software"); ui.small("Kiln is built with these open source components and fonts. Their licenses are reproduced below. Symphonia (MPL-2.0) source is available from its repository, listed below.");
            ui.add_space(4.0); let h = ui.text_style_height(&egui::TextStyle::Small);
            crate::theme::bars_beside(ui);
            egui::ScrollArea::both().auto_shrink(false).show_rows(ui, h, lines.len(), |ui, rows| { for l in &lines[rows] { ui.add(egui::Label::new(egui::RichText::new(l).small().monospace()).wrap_mode(egui::TextWrapMode::Extend)); } });
        });
        if !open {
            self.info = None;
        }
    }

    pub(super) fn sheet_window(&mut self, ctx: &egui::Context) {
        let Some(m) = self.sheet else { return };
        let Some(i) = self.tabs_of(m).first().copied() else {
            self.sheet = None;
            return;
        };
        let screen = ctx.content_rect();
        let size = vec2((screen.width() * 0.86).clamp(480.0, 1280.0), (screen.height() * 0.82).clamp(360.0, 900.0));
        let mut open = true;
        let mut cx = cx!(self, ctx.input(|i| i.stable_dt).min(0.1));
        let tab = &mut self.tabs[i];
        let mut crashed = false;
        egui::Area::new(egui::Id::unique(("kiln_sheet_scrim", m.id)))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen, 0.0, crate::theme::a(crate::theme::SHADOW, 120));
            });
        window::Window::new(m.title)
            .id(egui::Id::unique(("kiln_sheet", m.id)))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(size)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::hover());
                ui.painter().text(
                    head.center(),
                    egui::Align2::CENTER_CENTER,
                    m.title,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_SECONDARY,
                );
                let cross = egui::Rect::from_center_size(egui::pos2(head.right() - 16.0, head.center().y), vec2(26.0, 26.0));
                let hit = crate::theme::kit::name(
                    ui,
                    ui.interact(cross, egui::Id::unique(("kiln_sheet_close", m.id)), egui::Sense::click()),
                    "Close",
                );
                if hit.hovered() {
                    ui.painter().rect_filled(cross, 6.0, theme::CONTROL);
                }
                theme::glyph(ui.painter(), "close", cross.center(), if hit.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY });
                if hit.on_hover_text("Close  Esc").clicked() {
                    open = false;
                }
                tabs::set_current_tab(tab.id());
                crashed =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::modules::show_tab(tab.as_mut(), ui, &mut cx))).is_err();
            });
        if let Some(cur) = self.module.and_then(|_| self.tabs.get(self.cur)) {
            tabs::set_current_tab(cur.id());
        }
        let esc = !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if crashed {
            self.tabs[i] = self.fresh_tab(i);
            tabs::notify(tabs::Level::Error, format!("{} hit a problem and was reopened", m.title));
        }
        if !open || esc || theme::pressed_outside_windows(ctx) {
            self.sheet = None;
        }
    }
}
