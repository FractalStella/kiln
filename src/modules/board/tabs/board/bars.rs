//! The top of Board (the open boards, then one bar), its rows in Kiln's ☰ and its status bar.
use super::*;
use crate::theme::size;
use crate::ui::menu;

/// The search field, which `actions::FIND` puts the keys in.
pub(super) const SEARCH: &str = "board_filter";
/// Wide enough for its hint; at 1024 the bar still fits on one line.
const SEARCH_W: f32 = 150.0;
/// The views, in the order of the bar.
const VIEWS: [(View, &str, &str, &str); 5] = [
    (View::Board, "board", "Board", "Columns of cards"),
    (View::List, "rows", "List", "Every card in one table"),
    (View::Calendar, "calendar", "Calendar", "Cards on their due dates. Drop a card on a day to set it"),
    (View::Roadmap, "roadmap", "Roadmap", "Dated cards as bars over time, with what waits for what. Drag to change dates"),
    (View::Archive, "archive", "Archive", "Archived cards"),
];

/// The dot that stands for a column or board, in `r`.
pub(super) fn dot(p: &egui::Painter, r: Rect, colour: [u8; 3]) {
    p.circle_filled(r.center(), size::GAP_S, rgb(colour));
}

impl Board {
    /// One strip, so that the open board's tab runs on into its bar.
    pub(super) fn top_bars(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        theme::tool_strip(ui, "board", |ui| {
            crate::ui::tabs::strip(ui, |ui| self.tab_strip(ui, acts));
            let me = std::cell::RefCell::new((&mut *self, acts));
            let left = |ui: &mut egui::Ui| me.borrow_mut().0.bar_left(ui);
            let right = |ui: &mut egui::Ui| {
                let mut me = me.borrow_mut();
                let (this, acts) = &mut *me;
                this.bar_right(ui, acts);
            };
            theme::bar(ui, "board", size::BAR, theme::Slots { left: Some(Box::new(left)), centre: None, right: Some(Box::new(right)) });
        });
    }

    fn bar_left(&mut self, ui: &mut egui::Ui) {
        for (view, icon, name, tip) in VIEWS {
            if theme::icon_text_button(ui, icon, name, self.view == view, tip).clicked() {
                self.view = view;
            }
        }
        ui.separator();
        if let Some(me) = crate::team::load().mine().map(|m| m.name.clone()) {
            let on = self.quick.who.eq_ignore_ascii_case(&me);
            if theme::icon_text_button(ui, "user", "My cards", on, "Show only the cards with your name").clicked() {
                self.quick.who = if on { String::new() } else { me };
            }
        }
        self.filter_menu(ui);
    }

    fn bar_right(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let tip = format!("{}: in the column of the picked card, or the first", actions::tip(&actions::NEW_CARD));
        if theme::primary_button(ui, "plus", "New card", &tip).clicked() {
            acts.push(Act::Cmd(actions::NEW_CARD.id));
        }
        menu::named(ui, "eye", "Show", |ui| self.show_menu(ui, acts));
        let count = self.doc.boards.get(self.active).map_or(0, |b| b.columns.iter().flat_map(|c| &c.cards).filter(|c| !c.archived).count());
        ui.add(
            theme::kit::TextEdit::search(&mut self.filter, crate::util::text::pl(format!("Search {count} card(s)")))
                .id(egui::Id::unique(SEARCH))
                .desired_width(SEARCH_W),
        )
        .on_hover_text(format!("{}, by title, text, key, owner or label", actions::tip(&actions::FIND)));
    }

    fn filter_menu(&mut self, ui: &mut egui::Ui) {
        let n = filter::count(&self.quick);
        // The button draws the arrow at the end of its text as the kit's own.
        let name = if n == 0 { "Filter ▾".to_string() } else { format!("Filter · {n} ▾") };
        let tip = "Show only some cards: overdue, due soon, high priority, blocked, by owner or type";
        let host = docks::host(false);
        let card = docks::filter(&host);
        let lit = n > 0 || card.is_open(ui.ctx(), Default::default);
        card.button(&theme::icon_text_button(ui, "filter", &name, lit, tip), Default::default);
    }

    /// How the board is laid out and what its cards say.
    fn show_menu(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        theme::enabled_group(ui, self.view == View::Board, "Only the Board view has swimlanes", |ui| {
            menu::sub(ui, "rows", "Swimlanes", |ui| {
                for (k, g) in GROUPS.iter().enumerate() {
                    menu::value(ui, &mut self.group, k as u8, g);
                }
            });
        });
        let (on, can) = (self.split.is_some(), self.open.len() > 1);
        theme::enabled_group(ui, can, "Open a second board first", |ui| {
            if menu::tick(ui, on, actions::SPLIT.label).on_hover_text("Cards can be dragged from one to the other").clicked() {
                acts.push(Act::Cmd(actions::SPLIT.id));
            }
        });
        theme::section(ui, "On cards");
        let s = &mut self.show;
        for (on, name) in [
            (&mut s.key, "Keys"),
            (&mut s.kind, "Types"),
            (&mut s.prio, "Priorities"),
            (&mut s.labels, "Labels"),
            (&mut s.dates, "Due dates"),
            (&mut s.who, "Owners"),
            (&mut s.points, "Estimates"),
            (&mut s.checks, "Checklists and sub-tasks"),
            (&mut s.blocks, "What they block"),
            (&mut s.talk, "Comments and files"),
            (&mut s.pics, "Pictures"),
        ] {
            menu::check(ui, on, name);
        }
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut close = None;
        crate::ui::tabs::scroll(ui, "board_tabs_scroll", |ui| {
            for (slot, &b) in self.open.clone().iter().enumerate() {
                let Some(bd) = self.doc.boards.get(b) else { continue };
                let on = self.active == b;
                let side = self.split == Some(b);
                let cards = bd.columns.iter().filter(|c| c.state < 3).flat_map(|c| &c.cards).filter(|c| !c.archived).count();
                let tab = crate::ui::tabs::Document {
                    name: &bd.name,
                    open: on || side,
                    unsaved: false,
                    close: (self.open.len() > 1).then_some("Close the tab. The board stays in the file: open it again from ☰, Board"),
                };
                // The board's own colour: its icon is drawn in it, or a dot when it has none.
                let out = crate::ui::tabs::document(ui, &tab, |p, q| {
                    if bd.icon.is_empty() {
                        dot(p, q, bd.color);
                        return;
                    }
                    marks::paint_icon(p, q, &bd.icon, rgb(bd.color));
                    // An older file's letter has colours of its own.
                    if marks::glyph_of(&bd.icon).is_none() {
                        let bar = Rect::from_min_size(pos2(q.left(), q.bottom()), vec2(q.width(), size::SPLIT));
                        p.rect_filled(bar, 0.0, rgb(bd.color));
                    }
                });
                if out.closed {
                    close = Some(slot);
                }
                let r = out
                    .tab
                    .on_hover_text(crate::util::text::pl(format!("{}: {cards} open card(s). Double-click for its settings", bd.name)));
                if !out.closed && r.clicked() {
                    if side {
                        self.split = Some(self.active);
                    }
                    self.active = b;
                }
                if r.double_clicked() {
                    self.settings = Some(b);
                }
                menu::right_click(&r, |ui| {
                    if menu::item(ui, "gear", actions::SETTINGS.label).clicked() {
                        self.settings = Some(b);
                        ui.close();
                    }
                    if !on && menu::item(ui, "eye", "Show on the right").clicked() {
                        self.split = Some(b);
                        ui.close();
                    }
                    if menu::item(ui, "duplicate", actions::DUPLICATE_BOARD.label).clicked() {
                        self.active = b;
                        acts.push(Act::Cmd(actions::DUPLICATE_BOARD.id));
                        ui.close();
                    }
                    if self.open.len() > 1 && menu::item(ui, "close", "Close tab").clicked() {
                        close = Some(slot);
                        ui.close();
                    }
                });
            }
            if theme::icon_btn(ui, "plus", &actions::tip(&actions::NEW_BOARD)).clicked() {
                acts.push(Act::Cmd(actions::NEW_BOARD.id));
            }
        });
        if let Some(slot) = close {
            self.close_tab(slot);
        }
    }

    pub(super) fn close_tab(&mut self, slot: usize) {
        let b = self.open[slot];
        let next = crate::ui::open_items::close(&mut self.open, &b, Some(&self.active));
        self.active = next.unwrap_or(self.active);
        self.split = self.split.filter(|s| self.open.contains(s) && *s != self.active);
    }

    /// Everything about boards, in the one menu of Kiln.
    pub(super) fn shell_menu(&mut self, ui: &mut egui::Ui) {
        menu::named(ui, "board", "Board", |ui| {
            let linked = self.doc.boards.get(self.active).is_some_and(|b| !b.link.is_empty());
            let mut row = |ui: &mut egui::Ui, icon: &str, action: &crate::ui::actions::Action| {
                if actions::row(ui, icon, action).clicked() {
                    self.todo.push(action.id);
                    ui.close();
                }
            };
            row(ui, "gear", &actions::SETTINGS);
            row(ui, "plus", &actions::ADD_COLUMN);
            row(ui, "duplicate", &actions::DUPLICATE_BOARD);
            ui.separator();
            row(ui, "create", &actions::NEW_BOARD);
            let mut go = None;
            menu::sub(ui, "board", "Boards in this file", |ui| {
                for (k, bd) in self.doc.boards.iter().enumerate() {
                    if menu::tick(ui, self.open.contains(&k), &bd.name).clicked() {
                        go = Some(k);
                        ui.close();
                    }
                }
            });
            ui.separator();
            row(ui, "open", &actions::OPEN_FILE);
            ui.separator();
            row(ui, "open", &actions::LIVE_OPEN);
            row(ui, "sync", &actions::LIVE_SAVE);
            if linked && menu::item(ui, "stop", live::STOP).clicked() {
                self.todo.push("liveoff");
                ui.close();
            }
            if let Some(k) = go {
                self.show_board(k);
            }
        });
    }

    /// Export: the board in front as a Kiln board or as a table.
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui) {
        use crate::ui::export_card::{self, ExportCard, Format};
        let Some(board) = self.doc.boards.get(self.active) else { return };
        let none = board.columns.iter().all(|c| c.cards.is_empty());
        let mut what = "";
        // Quiet: New card is Board's one filled button.
        let pressed = ExportCard::new("board", "This board as a file or a table").quiet().show(ui, |ui, end| {
            let list = [
                Format::new(
                    actions::SAVE_FILE.id,
                    "Kiln board (.kboard)",
                    "The whole board as a file of its own, to open in another project",
                ),
                Format::new(actions::EXPORT_CSV.id, "Table (.csv)", "One row for each card, for a spreadsheet")
                    .off_when(none, "Add a card first"),
            ];
            what = export_card::formats(ui, &mut self.export_format, &list);
            end.main(if what == actions::SAVE_FILE.id { "Export .kboard…" } else { "Export .csv…" });
        });
        if pressed {
            self.todo.push(what);
        }
    }

    /// Goes to board `k`, opening its tab when it was closed.
    pub(super) fn show_board(&mut self, k: usize) {
        if !self.open.contains(&k) {
            self.open.push(k);
        }
        if self.split == Some(k) {
            self.split = Some(self.active);
        }
        self.active = k;
    }

    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        const DOING: u8 = 2;
        const DONE: u8 = 3;
        let Some(board) = self.doc.boards.get(self.active) else { return };
        let today = today_s();
        let cards = move |state: Option<u8>| {
            board.columns.iter().filter(move |c| state.is_none_or(|s| c.state == s)).flat_map(|c| &c.cards).filter(|c| !c.archived)
        };
        let open = board.columns.iter().filter(|c| c.state < DONE).flat_map(|c| &c.cards).filter(|c| !c.archived);
        let late = open.filter(|c| is_late(&c.due, &today)).count();
        theme::status_bar(
            ui,
            "board",
            |ui| {
                if !self.coming.is_empty() {
                    theme::fact(ui, "opening", crate::util::text::pl(format!("Opening {} file(s)…", self.coming.len())));
                }
                theme::fact(ui, "cards", crate::util::text::pl(format!("{} card(s)", cards(None).count())));
                theme::fact(ui, "doing", format!("{} in progress", cards(Some(DOING)).count()));
                theme::fact(ui, "done", format!("{} done", cards(Some(DONE)).count()));
                theme::fact_ink(ui, "late", format!("{late} late"), if late > 0 { theme::DANGER } else { theme::TEXT_SECONDARY });
            },
            |ui| {
                theme::fact(
                    ui,
                    "points",
                    crate::util::text::pl(format!("In progress: {} point(s)", cards(Some(DOING)).map(|c| c.points).sum::<u32>())),
                )
                .on_hover_text("The estimates of the cards in progress, added up");
            },
        );
    }
}
