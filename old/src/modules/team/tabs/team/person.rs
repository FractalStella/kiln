//! The chosen person: who they are, their open cards and their commits.
use super::table::AVATAR_LARGE;
use super::{TeamTab, free};
use crate::modules::board::tabs::board::STATES;
use crate::team::{self, Member, Team};
use crate::theme::{self, size, text};
use crate::ui::menu;
use eframe::egui::{self, Align, FontId, Layout, RichText, Sense, vec2};

/// How many of a person's cards and commits the panel lists.
const CARDS: usize = 12;
const COMMITS: usize = 10;
const NOTES_ROWS: usize = 3;

/// Whether it is a card of Board: a TODO in the code has a line.
pub(super) fn is_card(t: &crate::overview::Task) -> bool {
    t.line == 0
}

/// "3 days late", for a card whose last day has passed.
pub(super) fn late(t: &crate::overview::Task) -> Option<String> {
    let days = free::today() - crate::util::time::days(&t.due)?;
    (days > 0).then(|| crate::util::text::pl(format!("{days} day(s) late")))
}

/// A person's cards, matched by name or GitHub handle.
pub(super) fn cards_of<'a>(data: &'a crate::overview::Data, m: &Member) -> Vec<&'a crate::overview::Task> {
    let person = Team { members: vec![m.clone()], me: m.name.clone() };
    data.tasks.iter().filter(|t| is_card(t) && crate::overview::mine(&person, &t.who, "")).collect()
}

/// The cards and commits of one person, matched by name, e-mail or GitHub handle.
pub(super) fn work_of<'a>(
    data: &'a crate::overview::Data,
    m: &Member,
) -> (Vec<&'a crate::overview::Task>, Vec<&'a crate::overview::Commit>) {
    let person = Team { members: vec![m.clone()], me: m.name.clone() };
    let commits = data.git.iter().flat_map(|g| &g.commits).filter(|c| crate::overview::mine(&person, &c.who, &c.email)).collect();
    (cards_of(data, m), commits)
}

fn state_name(state: u8) -> &'static str {
    STATES[usize::from(state).min(STATES.len() - 1)]
}

/// A card or commit: a dot, its title and a short word at the right in its colour.
fn work_row(ui: &mut egui::Ui, ink: egui::Color32, title: &str, (tail, tail_ink): (&str, egui::Color32), tip: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(size::GAP_M, size::GAP_M), Sense::hover());
        ui.painter().circle_filled(r.center(), size::GAP_S, ink);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(tail).size(text::SMALL).color(tail_ink));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let shown = ui.add(egui::Label::new(title).truncate());
                if !tip.is_empty() {
                    shown.on_hover_text(tip);
                }
            });
        });
    });
}

impl TeamTab {
    pub(super) fn person_page(&mut self, ui: &mut egui::Ui) {
        let drafting = self.draft.is_some();
        let you = !drafting && self.me_at() == Some(self.sel);
        let Some(m) = self.draft.as_mut().or_else(|| self.team.members.get_mut(self.sel)) else { return };
        let named = !m.name.trim().is_empty();
        let (mut claim, mut remove) = (None, false);
        ui.horizontal(|ui| {
            crate::ui::avatar::show(ui, AVATAR_LARGE, &m.name, m.colour);
            ui.vertical(|ui| {
                let name = if named { m.name.as_str() } else { "New person" };
                let font = FontId::new(text::HEADING, theme::semibold());
                ui.add(egui::Label::new(RichText::new(name).font(font)).truncate());
                ui.horizontal_wrapped(|ui| {
                    if you {
                        theme::kit::chip(ui, "You", theme::SUCCESS);
                    } else if named
                        && theme::btn_icon(ui, "user", "This is me")
                            .on_hover_text("Cards and commits with this name, e-mail or GitHub handle count as yours")
                            .clicked()
                    {
                        claim = Some(m.name.clone());
                    }
                    menu::icon(ui, "dots", "More about this person", |ui| {
                        if you && menu::item(ui, "user", "Not me").clicked() {
                            claim = Some(String::new());
                            ui.close();
                        }
                        if menu::item(ui, "delete", "Remove from the team").on_hover_text("Cards they own keep their name").clicked() {
                            remove = true;
                            ui.close();
                        }
                    });
                });
            });
        });
        crate::ui::colour::choice(ui, &team::COLOURS, &mut m.colour);
        ui.add_space(size::GAP_M);
        let was = m.name.clone();
        for (label, value, hint) in [
            ("Name", &mut m.name, "As you want it on cards"),
            ("Role", &mut m.role, "Art, code, sound…"),
            ("E-mail", &mut m.email, "The address on their commits"),
            ("GitHub", &mut m.github, "@handle"),
        ] {
            let field = theme::kit::prop_row(ui, label, "", |ui| {
                ui.add(theme::kit::TextEdit::singleline(value).id(egui::Id::unique(("team_field", label))).hint_text(hint))
            });
            if label == "Name" && std::mem::take(&mut self.focus_name) {
                field.request_focus();
            }
        }
        let renamed = (m.name != was).then(|| m.name.clone());
        if !drafting && !m.name.trim().is_empty() && self.work.folder.is_some() {
            let whose = if you { "Your".to_string() } else { format!("{}'s", m.name.split_whitespace().next().unwrap_or(&m.name)) };
            let (cards, commits) = work_of(&self.work.data, m);
            theme::section(ui, &crate::util::text::pl(format!("{whose} open card(s) in this project: {}", cards.len())));
            if cards.is_empty() {
                let hint = if you {
                    "None. Take a card on Board to make the work yours."
                } else {
                    "None. Give them a card on Board to make the work theirs."
                };
                ui.label(RichText::new(hint).color(theme::TEXT_MUTED));
            }
            for t in cards.iter().take(CARDS) {
                let ink = match t.state {
                    2 => theme::GROUP_6,
                    3 => theme::SUCCESS,
                    _ => theme::TEXT_MUTED,
                };
                let late = late(t);
                let tail = late.as_deref().map_or((state_name(t.state), theme::TEXT_MUTED), |late| (late, theme::DANGER));
                work_row(ui, ink, &t.title, tail, &t.column);
            }
            if self.work.data.git.is_some() {
                theme::section(ui, &crate::util::text::pl(format!("{whose} recent commit(s): {}", commits.len())));
                if commits.is_empty() && m.email.trim().is_empty() {
                    let hint = if you {
                        "Add the e-mail your commits use, or your GitHub name, to match your commits."
                    } else {
                        "Add the e-mail their commits use, or their GitHub name, to match their commits."
                    };
                    ui.label(RichText::new(hint).color(theme::TEXT_MUTED));
                }
                let now = crate::util::time::unix_now();
                for c in commits.iter().take(COMMITS) {
                    let ago = crate::util::time::ago(c.at, now);
                    work_row(ui, theme::TEXT_MUTED, &c.summary, (&ago, theme::TEXT_MUTED), "");
                }
            }
        }
        theme::section(ui, "Notes");
        ui.add(
            theme::kit::TextEdit::multiline(&mut m.notes)
                .id(egui::Id::unique(("team_field", "Notes")))
                .desired_rows(NOTES_ROWS)
                .desired_width(f32::INFINITY),
        );
        if let Some(name) = renamed.filter(|_| !drafting) {
            self.follow_rename(you, name);
        }
        if let Some(name) = claim {
            self.claim(name);
        }
        if remove {
            self.remove_shown();
        }
    }
}
