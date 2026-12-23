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
            theme::kit::TextEdit::search(&mut self.filter, format!("Search {count} cards"))
                .id(egui::Id::unique(SEARCH))
                .desired_width(SEARCH_W),
        )
        .on_hover_text(format!("{}, by title, text, key, owner or label", actions::tip(&actions::FIND)));
    }

    fn filter_menu(&mut self, ui: &mut egui::Ui) {
        let q = &self.quick;
        let n = [q.overdue, q.soon, q.high, q.blocked, q.hide_done].iter().filter(|x| **x).count()
            + (!q.who.is_empty()) as usize
            + (q.kinds != 0) as usize;
        let r = theme::icon_text_button(
            ui,
            "filter",
            &if n == 0 { "Filter ▾".to_string() } else { format!("Filter · {n} ▾") },
            n > 0,
            "Show only some cards: overdue, due soon, high priority, blocked, by owner or type",
        );
        menu::of(&r).stays_open().show(|ui| {
            let Some(bd) = self.doc.boards.get(self.active) else { return };
            let q = &mut self.quick;
            ui.set_min_width(230.0);
            theme::section(ui, "Show only");
            for (on, t, tip) in [
                (&mut q.overdue, "Overdue", "Due date passed, not done"),
                (&mut q.soon, "Due soon", "Due in the next 7 days"),
                (&mut q.high, "High and urgent", "High and urgent priority"),
                (&mut q.blocked, "Blocked", "Held up by an open card"),
            ] {
                menu::check(ui, on, t).on_hover_text(tip);
            }
            menu::check(ui, &mut q.hide_done, "Hide done cards").on_hover_text("Hide cards in done columns");
            let mut owners: Vec<String> = bd
                .columns
                .iter()
                .flat_map(|c| c.cards.iter())
                .map(|c| c.who.trim().to_string())
                .filter(|w| !w.is_empty())
                .chain(crate::team::load().names())
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            owners.sort();
            if !owners.is_empty() {
                theme::section(ui, "Owner");
                theme::kit::ComboBox::from_id_salt("board_who")
                    .selected_text(if q.who.is_empty() { "Anyone".to_string() } else { q.who.clone() })
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        theme::kit::selectable_value(ui, &mut q.who, String::new(), "Anyone");
                        for o in &owners {
                            theme::kit::selectable_value(ui, &mut q.who, o.clone(), o);
                        }
                    });
            }
            theme::section(ui, "Type");
            for (k, t) in bd.kind_names().iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                    paint_kind(ui.painter(), r, k as u8);
                    let mut on = q.kinds & (1 << k) != 0;
                    if theme::kit::checkbox(ui, &mut on, t.as_str()).changed() {
                        q.kinds ^= 1 << k;
                    }
                });
            }
            ui.separator();
            if menu::item_if(ui, n > 0, "filter", "Clear filters").on_disabled_hover_text("No filters are on").clicked() {
                *q = Quick::default();
                ui.close();
            }
        });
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
            (&mut s.labels, "Labels"),
            (&mut s.dates, "Due dates"),
            (&mut s.who, "Owners"),
            (&mut s.points, "Estimates"),
            (&mut s.checks, "Checklists"),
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
                // The board's own colour: under its emoji, or a dot when it has none.
                let out = crate::ui::tabs::document(ui, &tab, |p, q| {
                    if bd.icon.is_empty() {
                        dot(p, q, bd.color);
                    } else {
                        let font = egui::FontId::proportional(theme::text::BODY);
                        p.text(q.center(), egui::Align2::CENTER_CENTER, &bd.icon, font, theme::TEXT);
                        let bar = Rect::from_min_size(pos2(q.left(), q.bottom()), vec2(q.width(), size::SPLIT));
                        p.rect_filled(bar, 0.0, rgb(bd.color));
                    }
                });
                if out.closed {
                    close = Some(slot);
                }
                let r = out.tab.on_hover_text(format!("{}: {cards} open cards. Double-click for its settings", bd.name));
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
                    if !on && menu::item(ui, "docks", "Show on the right").clicked() {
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
        let b = self.open.remove(slot);
        if self.split == Some(b) {
            self.split = None;
        }
        if self.active == b {
            self.active = self.open[slot.min(self.open.len() - 1)];
            if self.split == Some(self.active) {
                self.split = None;
            }
        }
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
            row(ui, "export", &actions::SAVE_FILE);
            row(ui, "export", &actions::EXPORT_CSV);
            ui.separator();
            row(ui, "open", &actions::LIVE_OPEN);
            row(ui, "sync", &actions::LIVE_SAVE);
            if linked && menu::item(ui, "stop", "Stop keeping this board in a file").clicked() {
                self.todo.push("liveoff");
                ui.close();
            }
            if let Some(k) = go {
                self.show_board(k);
            }
        });
    }

    /// Goes to board `k`, opening its tab when it was closed.
    fn show_board(&mut self, k: usize) {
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
                theme::fact(ui, "cards", format!("{} cards", cards(None).count()));
                theme::fact(ui, "doing", format!("{} in progress", cards(Some(DOING)).count()));
                theme::fact(ui, "done", format!("{} done", cards(Some(DONE)).count()));
                theme::fact_ink(ui, "late", format!("{late} late"), if late > 0 { theme::DANGER } else { theme::TEXT_SECONDARY });
            },
            |ui| {
                theme::fact(ui, "points", format!("In progress: {} points", cards(Some(DOING)).map(|c| c.points).sum::<u32>()))
                    .on_hover_text("The estimates of the cards in progress, added up");
            },
        );
    }
}
