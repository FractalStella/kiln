//! What Paint draws on the nodes that give colours: the colours themselves, which can be changed on some.
use crate::module::Paint;
use egui::{Color32, Rect, Sense, Ui, pos2, vec2};
use kiln_base::colour::rgb_hex;
use kiln_controls::colour::{Press, Swatches};
use kiln_controls::{Button, Tick};
use kiln_layers::few::Own;
use kiln_look::sizes::gap;
use kiln_nodes::board::{Node, Place};
use kiln_nodes::follow::Follow;
use kiln_nodes::form::is;
use kiln_nodes::kind::Kind;
use kiln_nodes::wires::{Dot, From};
use kiln_paint_nodes::palette::{PALETTE, Palette, Shares};
use kiln_paint_nodes::palettes::{COLOURS, PALETTE_DOT, PALETTE_KIND, keeping, kept};
use kiln_window::Requests;
use kiln_work::board::Settings;

/// How many colours stand in a row, and in one of a node that has more than `MANY`.
const ACROSS: usize = 8;
const MANY: usize = 16;
/// The lighter and darker shades of each colour are a row.
const SHADES: usize = 5;
/// How high the bar is that shows how much of the picture each colour takes.
const BAR: f32 = 10.0;

/// Whether a node shows colours.
pub(crate) fn has_colours(kind: &Kind) -> bool {
    kind.gives(PALETTE_DOT).is_some_and(|gives| gives.form == PALETTE) || kind.setting(COLOURS).is_some()
}

/// The palette that a node gives, or that it shows.
fn palette_of(follow: &Follow, place: Place) -> Option<&Palette> {
    let gives = follow.passed(&From { place, dot: Dot::new(PALETTE_DOT) });
    gives.into_iter().chain(follow.shown(place)).find_map(|passed| is::<Palette>(&*passed.thing))
}

impl Paint {
    /// Whether a canvas follows the palette of this node.
    fn feeds(&self, place: Place) -> bool {
        let mut palettes = self.canvases.values().filter_map(|sheets| sheets.painting.layers().palette.as_ref());
        palettes.any(|palette| palette.from.place == place)
    }

    /// Draws the colours of a node, and gives what the user changed.
    pub fn palette_form(&mut self, ui: &mut Ui, place: Place, kind: &'static Kind, node: &Node, kiln: &Requests) -> Settings {
        let kept = kept(kind, node);
        let keeps = kind.key == PALETTE_KIND;
        let can_change = kind.setting(COLOURS).is_some();
        // A palette that is joined gives the colours, and this node has none of its own.
        if can_change && node.takes.contains_key(PALETTE_DOT) {
            return vec![];
        }
        let given = kiln.follow.and_then(|follow| palette_of(follow, place)).map_or(vec![], |palette| palette.0.to_vec());
        let list = if keeps && !kept.is_empty() {
            Palette::from_list(&kept).0.to_vec()
        } else {
            // What was worked out can be a moment behind a colour that is being dragged.
            let newer = |own: Own| kept.iter().find(|other| other.id == own.id).copied().unwrap_or(own);
            given.into_iter().map(newer).collect()
        };
        if list.is_empty() {
            return vec![];
        }
        let shown = kiln.follow.and_then(|follow| follow.shown(place)).and_then(|passed| is::<Shares>(&*passed.thing));
        let shares: Vec<f32> = shown
            .filter(|shares| kept.is_empty() && shares.0.len() == list.len())
            .map_or(vec![], |shares| shares.0.iter().map(|(_, share)| *share).collect());
        if !shares.is_empty() {
            share_bar(ui, &list, &shares);
        }
        let changed = self.show_colours(ui, &list, &shares, can_change);
        let mut new = changed.map(|(n, colour)| {
            let mut all = if keeps { list.clone() } else { kept.clone() };
            let own = Own { colour, ..list[n] };
            match all.iter_mut().find(|other| other.id == own.id) {
                Some(there) => *there = own,
                None => all.push(own),
            }
            // One that is as it began again is no change.
            all.retain(|own| keeps || own.colour != own.began);
            all
        });
        if keeps {
            let (feeds, mut is_kept) = (self.feeds(place), self.feeds(place) || !kept.is_empty());
            let tick = Tick::new(&mut is_kept, "Keep these").tip("They stay when the picture changes").on_if(!feeds);
            if tick.why_off("A canvas takes these colours, so the palette keeps them").show(ui).changed() {
                new = Some(if is_kept { list.clone() } else { vec![] });
            }
        } else if can_change {
            let reset = Button::new("Reset colours").tip("Back to the colours of the picture");
            if reset.on_if(!kept.is_empty()).why_off("These are the colours of the picture").show(ui).clicked() {
                new = Some(vec![]);
            }
        }
        new.map_or(vec![], |list| vec![(COLOURS, keeping(&list))])
    }

    /// The colours in rows. A click on one that cannot be changed paints with it. Gives the place of the one that was changed.
    fn show_colours(&mut self, ui: &mut Ui, list: &[Own], shares: &[f32], can_change: bool) -> Option<(usize, [u8; 3])> {
        let colours: Vec<[u8; 3]> = list.iter().map(|own| own.colour).collect();
        let began: Vec<[u8; 3]> = list.iter().map(|own| own.began).collect();
        let notes: Vec<String> = (0..list.len())
            .map(|n| match shares.get(n) {
                Some(share) => format!("{:.0}% of the picture", share * 100.0),
                None if began[n] != colours[n] => format!("was {}", rgb_hex(began[n])),
                None => String::new(),
            })
            .collect();
        let across = if !can_change {
            SHADES
        } else if list.len() > MANY {
            2 * ACROSS
        } else {
            ACROSS
        };
        let side = ((ui.available_width() - gap::XS * (across - 1) as f32) / across as f32).floor();
        let swatches = Swatches::new(&colours, side).second().notes(&notes);
        let swatches = if can_change { swatches.edits(&began) } else { swatches.tip("paint with it") };
        match swatches.show(ui)? {
            Press::Pick(colour) => self.kit.colours[0] = Some(colour),
            Press::Second(colour) => self.kit.colours[1] = Some(colour),
            Press::Change(n, colour) => return Some((n, colour)),
            Press::Remove(_) => {}
        }
        None
    }

    /// The colours that the user paints with follow the palette of the canvas that they are in.
    pub fn follow_recoloured(&mut self, canvas: Option<Place>) {
        for (place, sheets) in &mut self.canvases {
            let changes = sheets.painting.take_recoloured();
            if Some(*place) == canvas {
                // At once, as two colours can change places.
                let becomes = |colour: [u8; 3]| changes.iter().find(|[was, _]| *was == colour).map_or(colour, |[_, now]| *now);
                self.kit.colours = self.kit.colours.map(|colour| colour.map(becomes));
            }
        }
    }
}

/// How much of the picture each colour takes, as parts of a bar.
fn share_bar(ui: &mut Ui, list: &[Own], shares: &[f32]) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR), Sense::hover());
    let (all, mut left) = (shares.iter().sum::<f32>().max(f32::EPSILON), bar.left());
    for (own, share) in list.iter().zip(shares) {
        let [r, g, b] = own.colour;
        let wide = bar.width() * share / all;
        ui.painter().rect_filled(Rect::from_min_size(pos2(left, bar.top()), vec2(wide, BAR)), 0.0, Color32::from_rgb(r, g, b));
        left += wide;
    }
}
