//! The window of a board's public page: what visitors see, the link, and stopping it.
use super::*;
use crate::shared_boards::{self as server, Refusal};
use crate::theme::kit;
use crate::util::text::{pl, size_text};

const WIDTH: f32 = 440.0;
/// The room for what went wrong, above the buttons.
const ROOM: f32 = 56.0;

/// What a visitor can be shown: its name, and what is there without it.
fn switches(shows: &mut Shows) -> [(&mut bool, &'static str, &'static str); 8] {
    [
        (&mut shows.titles, "Card titles", "Without them a card shows only its key, such as KLN-12"),
        (&mut shows.labels, "Labels", "The labels on the cards that show"),
        (&mut shows.dates, "Dates", "The start and due dates"),
        (&mut shows.texts, "Descriptions", "The text of each card"),
        (&mut shows.steps, "Checklists", "Each step, and whether it is done"),
        (&mut shows.pictures, "Pictures", "Smaller copies of the pictures on the cards"),
        (&mut shows.owners, "Owners", "The name of who does it"),
        (&mut shows.comments, "Comments", "Every comment, with its date"),
    ]
}

/// The line to paste into a website.
pub(super) fn html(name: &str, link: &str) -> String {
    let name = crate::util::text::xml_attr(name);
    format!(r#"<iframe src="{link}" title="{name}" width="100%" height="600" style="border:0" loading="lazy"></iframe>"#)
}

pub(super) fn why(refusal: &Refusal) -> String {
    match refusal {
        Refusal::Later(raw) => format!("Couldn't reach the server: {raw}. {}", crate::util::text::network_advice(raw)),
        Refusal::TooLarge { bytes, limit } => {
            let size = if *bytes > 0 { format!("is {}", size_text(*bytes)) } else { "is too large".into() };
            format!("The public copy {size}, and a board may have {}. Show no pictures, or hide some cards.", size_text(*limit))
        }
        Refusal::TakenDown => "The page was taken down by the people who run the server.".into(),
        Refusal::Gone => "The page is not on the server any more. Stop sharing, then share the board again.".into(),
    }
}

fn quiet(ui: &mut egui::Ui, words: impl Into<String>) {
    ui.add(egui::Label::new(egui::RichText::new(words).small().color(theme::TEXT_MUTED)).wrap());
}

/// A public board of another file, to stop it from here: its own file may be gone.
fn other_page(buttons: &mut dialog::Buttons, id: &str, name: &str) {
    buttons.more(format!("Stop sharing “{name}”…"), format!("Shared from another file: {}", server::link(id)), None);
}

impl Board {
    /// The page of `board` in the status bar: its words, their colour and the tooltip.
    pub(super) fn page_state(&self, board: &Bd) -> Option<(&'static str, Color32, String)> {
        let id = &board.share.id;
        if id.is_empty() {
            return None;
        }
        if self.shares.owns(id) && self.shares.elsewhere(id) {
            return Some(("Public page paused", theme::WARNING, "Shared from another file. Click to choose what to do".into()));
        }
        if !self.shares.owns(id) {
            let tip = format!("Shared from another computer. Changes made here do not reach it: {}", server::link(id));
            return Some(("Public link from elsewhere", theme::TEXT_SECONDARY, tip));
        }
        let trouble = self.shares.state(id).and_then(|s| s.trouble.as_ref());
        Some(match trouble {
            Some(refusal) => ("Public page not up to date", theme::WARNING, why(refusal)),
            None => ("Public", theme::TEXT_SECONDARY, format!("Anyone with the link can see it: {}", server::link(id))),
        })
    }

    pub(super) fn share_window(&mut self, ctx: &egui::Context) {
        let Some(open) = &self.shares.window else { return };
        let k = open.board;
        if k >= self.doc.boards.len() {
            self.shares.window = None;
            return;
        }
        match &open.question {
            Some(share::Question::Stop(id)) => return self.ask_stop(ctx, k, id.clone()),
            Some(share::Question::Forget) => return self.ask_forget(ctx, k),
            None => {}
        }
        let id = self.doc.boards[k].share.id.clone();
        if id.is_empty() {
            self.new_page(ctx, k);
        } else if self.shares.owns(&id) && self.shares.elsewhere(&id) {
            self.copied_page(ctx, k, &id);
        } else if self.shares.owns(&id) {
            self.own_page(ctx, k, &id);
        } else {
            self.far_page(ctx, k, &id);
        }
    }

    /// Asked in the window's place, so there is never one question over another.
    fn ask_stop(&mut self, ctx: &egui::Context, k: usize, id: String) {
        let here = self.doc.boards.iter().find(|b| b.share.id == id).map(|b| b.name.clone());
        let name = here.or_else(|| self.shares.others(&self.doc.boards).into_iter().find(|o| o.0 == id).map(|o| o.1)).unwrap_or_default();
        let question = format!("Stop sharing “{name}”? Its page is wiped from the server, and its link never works again.");
        match dialog::confirm(ctx, "Stop sharing", question, "Stop sharing") {
            Answer::Waiting => {}
            Answer::Main => {
                self.stop_page(&id);
                self.shares.open(k);
            }
            _ => self.shares.open(k),
        }
    }

    fn ask_forget(&mut self, ctx: &egui::Context, k: usize) {
        let name = &self.doc.boards[k].name;
        let question = format!("Forget the public link of “{name}”? The page stays as it is, but this board no longer has its link.");
        match dialog::confirm(ctx, "Forget link", question, "Forget link") {
            Answer::Waiting => {}
            Answer::Main => {
                let share = Share { id: String::new(), ..self.doc.boards[k].share.clone() };
                self.set_share(k, share);
                self.shares.open(k);
            }
            _ => self.shares.open(k),
        }
    }

    fn new_page(&mut self, ctx: &egui::Context, k: usize) {
        let (making, others) = (self.shares.making(), self.shares.others(&self.doc.boards));
        let form = Dialog::new("Share publicly").id("board_share_new").main("Create public link").icon("globe").width(WIDTH).room(ROOM);
        let answer = form.show(ctx, |ui, buttons| {
            let words = "Anyone with the link can look, but not change it. The page follows your changes while Board is open.";
            ui.add(egui::Label::new(words).wrap());
            theme::enabled_group(ui, !making, "The page is being made", |ui| self.visitors_see(ui, k));
            quiet(ui, format!("The public copy is kept on {}.", server::server_name()));
            others.iter().for_each(|(id, name)| other_page(buttons, id, name));
            buttons.off_when(making, "The page is being made");
            if making {
                quiet(ui, "Making the page…");
            }
            if let Some(refusal) = &self.shares.refused {
                buttons.error(why(refusal));
            }
        });
        match answer {
            Answer::Waiting => {}
            Answer::Main => self.make_page(k),
            Answer::Other(n) => self.ask_first(share::Question::Stop(others[n].0.clone())),
            _ => self.shares.window = None,
        }
    }

    fn own_page(&mut self, ctx: &egui::Context, k: usize, id: &str) {
        let others = self.shares.others(&self.doc.boards);
        let form = Dialog::new("Public board").id("board_share_own").cancel("Done").width(WIDTH).room(ROOM);
        let answer = form.show(ctx, |ui, buttons| {
            buttons.other("Stop sharing…", "Wipe the page from the server");
            self.link_rows(ui, k, id);
            self.visitors_see(ui, k);
            let state = self.shares.state(id);
            let size = state.map(|s| &s.taken).filter(|t| t.limit > 0);
            let size = size.map(|t| format!(" · {} of {}", size_text(t.bytes), size_text(t.limit))).unwrap_or_default();
            let words = match state {
                Some(s) if matches!(s.trouble, Some(Refusal::Later(_))) => {
                    "Not up to date, Kiln tries again by itself. Until then visitors see the version before, also cards you hid since"
                }
                Some(s) if s.trouble.is_some() => "Not up to date. Visitors may see the version before, also cards you hid since",
                Some(s) if !s.busy() && s.shows(&self.doc.boards[k]) => "Up to date",
                _ => "Sending the changes…",
            };
            quiet(ui, format!("{words}{size}"));
            others.iter().for_each(|(id, name)| other_page(buttons, id, name));
            if let Some(refusal) = self.shares.state(id).and_then(|s| s.trouble.as_ref()) {
                buttons.error(why(refusal));
            }
        });
        match answer {
            Answer::Waiting => {}
            Answer::Other(0) => self.ask_first(share::Question::Stop(id.to_string())),
            Answer::Other(n) => self.ask_first(share::Question::Stop(others[n - 1].0.clone())),
            _ => self.shares.window = None,
        }
    }

    /// A page this computer has no key for.
    fn far_page(&mut self, ctx: &egui::Context, k: usize, id: &str) {
        let form = Dialog::new("Public board").id("board_share_far").cancel("Done").width(WIDTH);
        let answer = form.show(ctx, |ui, buttons| {
            buttons.other("Forget this link…", "The page stays as it is. The board can then get a link from this computer");
            let words = "This board was shared from another computer, or its page was stopped in another file. Changes made here do not reach the page.";
            ui.add(egui::Label::new(words).wrap());
            self.link_rows(ui, k, id);
        });
        match answer {
            Answer::Waiting => {}
            Answer::Other(_) => self.ask_first(share::Question::Forget),
            _ => self.shares.window = None,
        }
    }

    /// The file is a copy of the one the page belongs to, or was moved.
    fn copied_page(&mut self, ctx: &egui::Context, k: usize, id: &str) {
        let form = Dialog::new("Public board").id("board_share_copied").main("Update from here").width(WIDTH);
        let answer = form.show(ctx, |ui, buttons| {
            buttons.other("Forget this link…", "The page stays with the other file. This board can then get a link of its own");
            let words = "This board was shared from another file, so its page is paused here. If you moved the file, update the page from here. If this is a copy, forget the link.";
            ui.add(egui::Label::new(words).wrap());
            self.link_rows(ui, k, id);
        });
        match answer {
            Answer::Waiting => {}
            Answer::Main => self.move_page(k),
            Answer::Other(_) => self.ask_first(share::Question::Forget),
            Answer::Cancel => self.shares.window = None,
        }
    }

    fn ask_first(&mut self, question: share::Question) {
        if let Some(open) = &mut self.shares.window {
            open.question = Some(question);
        }
    }

    fn link_rows(&self, ui: &mut egui::Ui, k: usize, id: &str) {
        let link = server::link(id);
        kit::shown_value(ui, &link, true);
        ui.horizontal(|ui| {
            if theme::btn(ui, "Copy link").clicked() {
                ui.ctx().copy_text(link.clone());
                notify(Level::Info, "Copied");
            }
            let html = html(&self.doc.boards[k].name, &link);
            if theme::btn(ui, "Copy HTML").on_hover_text(format!("One line to paste into a website:\n{html}")).clicked() {
                ui.ctx().copy_text(html);
                notify(Level::Info, "Copied");
            }
            if theme::btn_icon(ui, "globe", "Open the page").on_hover_text("In your browser").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(link.clone()));
            }
        });
    }

    fn visitors_see(&mut self, ui: &mut egui::Ui, k: usize) {
        theme::section(ui, "Visitors see");
        let mut share = self.doc.boards[k].share.clone();
        egui::Grid::new("board_visitors").num_columns(2).min_col_width(WIDTH / 2.0 - theme::SPACE_L).show(ui, |ui| {
            for (n, (on, name, tip)) in switches(&mut share.shows).into_iter().enumerate() {
                kit::switch(ui, on, name, tip);
                if n % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        if share != self.doc.boards[k].share {
            self.set_share(k, share);
        }
        let columns = &self.doc.boards[k].columns;
        let shown: usize = columns.iter().map(|c| share::on_page(c).count()).sum();
        let hidden = columns.iter().flat_map(|c| &c.cards).filter(|c| c.hidden && !c.archived).count();
        quiet(ui, "The names of the board and its columns show too. Linked files and archived cards never do.");
        quiet(ui, pl(format!("Showing {shown} card(s), {hidden} hidden. Cards can be hidden from their right-click menu.")));
    }
}
