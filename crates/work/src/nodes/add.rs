//! The Add card: every kind of node, with a search field.
use super::view::Did;
use super::{Graph, NodeCanvas};
use egui::{Context, Event, Id, Pos2, Ui};
use kiln_controls::menu::{self, Found, Item};
use kiln_controls::section;
use kiln_look::sizes::gap;

/// The Add card while it is open.
pub(super) struct Adding {
    /// Where the card is on screen, and where its node goes in the graph.
    pub screen: Pos2,
    pub world: Pos2,
    /// The output that the new node is connected to.
    pub from: Option<(u32, usize)>,
}

/// The Add card, or a node, asked for from outside the canvas.
pub(super) struct Asked {
    /// The kind that was picked already: it is added without the card.
    pub choice: Option<usize>,
    /// Where the card opens, if not where the node goes.
    pub screen: Option<Pos2>,
    /// Where the node goes, if not in the middle of the view.
    pub at: Option<Pos2>,
    pub from: Option<(u32, usize)>,
}

impl NodeCanvas {
    /// Draws the Add card while it is open, and adds what is picked in it.
    pub(super) fn show_adding(&mut self, ctx: &Context, g: &mut impl Graph, id: Id, did: &mut Did) {
        let Some(Adding { screen, world, from }) = self.adding.take() else { return };
        let choices = g.choices();
        let names: Vec<&str> = choices.iter().map(|c| c.title).collect();
        // A digit that stands in a name belongs to the search.
        let numbers = g.habits().number_keys && !names.iter().any(|n| n.contains(|c: char| c.is_ascii_digit()));
        let card = menu::at_point(ctx, id, screen, "Add a node", |ui| {
            let number = if numbers { ui.input_mut(|i| typed_number(&mut i.events)) } else { None };
            let mut rows = vec![];
            let mut group = "";
            let found = menu::find(ui, "Search nodes", "", &names, |ui: &mut Ui, k: usize| {
                let choice = &choices[k];
                if choice.group != group {
                    group = choice.group;
                    section::heading(ui, group);
                }
                rows.push(k);
                let key = if numbers && rows.len() < 10 { rows.len().to_string() } else { String::new() };
                let dot = |p: &egui::Painter, square: egui::Rect| _ = p.circle_filled(square.center(), gap::S, choice.colour);
                Item::new(choice.title).drawn(dot).tip(choice.tip).keys(key).show(ui)
            });
            match found {
                Some(Found::Row(k)) => Some(k),
                _ => number.and_then(|n| rows.get(n - 1).copied()),
            }
        });
        if let Some(choice) = card.inner {
            self.put(g, choice, world, from, did);
        } else if !menu::leaves(ctx, card.response.rect) {
            self.adding = Some(Adding { screen, world, from });
        }
    }
}

/// Takes a digit from 1 to 9 out of what was typed, so it does not land in the search field.
fn typed_number(events: &mut Vec<Event>) -> Option<usize> {
    let mut number = None;
    events.retain(|e| {
        let digit = if let Event::Text(t) = e { t.parse().ok().filter(|n| (1..=9).contains(n)) } else { None };
        number = number.or(digit);
        digit.is_none()
    });
    number
}
