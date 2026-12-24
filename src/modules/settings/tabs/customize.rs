//! The Settings screen: the list of pages with its search, and the picked page beside it. Each page is a file here.
use super::super::{Page, Show};
use crate::modules::*;
use crate::theme::{self, kit, look as states};
use crate::wallpaper;
use eframe::egui::{self, Align2, FontId, RichText, vec2};

mod about;
mod computer;
mod keys;
mod look;
mod panels;
mod privacy;
mod sound;
mod storage;
mod text;
mod updates;

/// The widest a page grows; it stands in the middle of a wider screen.
const PAGE_W: f32 = 760.0;
/// The least room at both sides of a page.
const PAGE_SIDE: f32 = 16.0;
/// The width of the list of pages.
const LIST_W: f32 = 240.0;
/// Narrower than this the list of pages is a drop-down above the page.
const LIST_FROM: f32 = 640.0;

pub struct Customize {
    page: Page,
    search: String,
    look: look::Look,
    keys: keys::Keys,
    storage: storage::Storage,
    computer: computer::Computer,
    privacy: privacy::Privacy,
    about: about::About,
}

pub fn new() -> Box<dyn Tab> {
    Box::new(Customize {
        page: Page::Look,
        search: String::new(),
        look: Default::default(),
        keys: Default::default(),
        storage: Default::default(),
        computer: Default::default(),
        privacy: Default::default(),
        about: Default::default(),
    })
}

/// Changes the saved look: `add` draws controls over it, and what they changed is kept and shown at once.
fn edit_look(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui, &mut wallpaper::Config)) {
    let mut cfg = wallpaper::config();
    let before = cfg.clone();
    add(ui, &mut cfg);
    if cfg != before {
        wallpaper::set_config(cfg);
        wallpaper::apply_look(ui.ctx());
    }
}

/// The left and right of a column of at most `PAGE_W` in the middle of `room`.
fn column_in(room: egui::Rect) -> egui::Rangef {
    let width = (room.width() - 2.0 * PAGE_SIDE).clamp(0.0, PAGE_W);
    let left = room.center().x - width / 2.0;
    egui::Rangef::new(left, left + width)
}

/// `add` between the left and right of `span`: the title and the page share one span, so a scroll bar moves neither.
fn column<R>(ui: &mut egui::Ui, span: egui::Rangef, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = egui::Rect::from_x_y_ranges(span, ui.available_rect_before_wrap().y_range());
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add).inner
}

impl Customize {
    fn go(&mut self, page: Page) {
        if self.page != page {
            self.keys.stop();
        }
        self.page = page;
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Settings").size(theme::text::HEADING).color(theme::TEXT));
        ui.add_space(theme::SPACE_S);
        let field = ui.add(kit::TextEdit::search(&mut self.search, "Search settings").desired_width(f32::INFINITY));
        let enter = field.lost_focus() && ui.input(|i| i.key_down(egui::Key::Enter));
        ui.add_space(theme::SPACE_S);
        let groups: Vec<Vec<Page>> = Page::GROUPS
            .iter()
            .map(|g| g.iter().copied().filter(|p| p.found(&self.search)).collect::<Vec<Page>>())
            .filter(|g| !g.is_empty())
            .collect();
        if groups.is_empty() {
            ui.label(RichText::new("No setting matches").color(theme::TEXT_MUTED));
            return;
        }
        if enter && !self.search.trim().is_empty() {
            self.go(groups[0][0]);
        }
        egui::ScrollArea::vertical().id_salt("settings_list").auto_shrink(false).show(ui, |ui| {
            for (i, group) in groups.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for page in group {
                    if page_row(ui, *page, self.page == *page).clicked() {
                        self.go(*page);
                    }
                }
            }
        });
    }

    /// The list as a drop-down, where there is no room for a column.
    fn picker(&mut self, ui: &mut egui::Ui) {
        let mut page = self.page;
        kit::ComboBox::from_id_salt("settings_page").selected_text(page.name()).show_ui(ui, |ui| {
            for p in Page::ALL {
                kit::selectable_value(ui, &mut page, p, p.name());
            }
        });
        self.go(page);
    }

    fn page(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Look => self.look.ui(ui),
            Page::Text => text::ui(ui),
            Page::Panels => panels::ui(ui),
            Page::Keys => self.keys.ui(ui),
            Page::Sound => sound::ui(ui),
            Page::Storage => self.storage.ui(ui),
            Page::Tools => self.storage.tools_ui(ui),
            Page::Computer => self.computer.ui(ui),
            Page::Privacy => self.privacy.ui(ui),
            Page::Updates => updates::ui(ui),
            Page::About => self.about.ui(ui),
        }
    }
}

/// A page's name in the list, with its icon.
fn page_row(ui: &mut egui::Ui, page: Page, chosen: bool) -> egui::Response {
    let size = vec2(ui.available_width(), theme::size::CONTROL + theme::SPACE_XS);
    let (rect, resp) = kit::hand_drawn_selected(ui, size, egui::Sense::click(), page.name(), chosen);
    let state = states::State::of(&resp, chosen);
    let p = ui.painter();
    states::row(p, rect, state);
    let icon = egui::pos2(rect.left() + theme::SPACE_M + theme::size::ICON / 2.0, rect.center().y);
    theme::glyph(p, page.icon(), icon, state.ink());
    let left = icon.x + theme::size::ICON / 2.0 + theme::SPACE_M;
    let font = FontId::proportional(theme::text::BODY);
    let name = theme::elide(p, page.name(), &font, rect.right() - left - theme::SPACE_S, false);
    p.text(egui::pos2(left, rect.center().y), Align2::LEFT_CENTER, name, font, state.ink());
    theme::focus_ring(ui, &resp);
    resp
}

impl Tab for Customize {
    fn id(&self) -> &'static str {
        "customize"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        for ask in mailbox::receive::<Show>() {
            self.go(ask.page);
            if ask.page == Page::Keys {
                self.keys.of(ask.module);
            }
            self.search.clear();
        }
        self.look.take_pictures();
        let wide = ui.available_width() >= LIST_FROM;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK)).show(ui, |ui| {
            let mut room = ui.available_rect_before_wrap();
            if wide {
                let (list, page) = room.split_left_right_at_x(room.left() + LIST_W);
                ui.painter().vline(list.right(), list.y_range(), egui::Stroke::new(theme::BORDER_WIDTH, theme::SEPARATOR));
                ui.scope_builder(egui::UiBuilder::new().max_rect(list.shrink(theme::SPACE_M)), |ui| self.list(ui));
                room = page;
            }
            let span = column_in(room);
            let mut page = ui.new_child(egui::UiBuilder::new().max_rect(room));
            page.set_clip_rect(room.intersect(ui.clip_rect()));
            let ui = &mut page;
            ui.add_space(theme::SPACE_L);
            column(ui, span, |ui| {
                ui.horizontal(|ui| {
                    if wide {
                        ui.label(RichText::new(self.page.name()).size(theme::text::HEADING).color(theme::TEXT));
                    } else {
                        self.picker(ui);
                    }
                    if self.page == Page::Look {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::quiet_button(ui, "Reset this page", "Back to the default picture and pattern").clicked() {
                                look::reset(ui);
                            }
                        });
                    }
                });
            });
            ui.add_space(theme::SPACE_S);
            if self.page == Page::About {
                // Its two lists scroll by themselves.
                column(ui, span, |ui| self.page(ui));
                return;
            }
            egui::ScrollArea::vertical().id_salt(("settings_page", self.page.name())).auto_shrink(false).show(ui, |ui| {
                column(ui, span, |ui| self.page(ui));
                ui.add_space(theme::SPACE_L);
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/settings/tabs/customize/tests.rs"]
mod tests;
