//! What Paint draws on the nodes that give colours: the colours themselves, which can be changed on some.
use crate::module::Paint;
use egui::{Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use kiln_base::colour::rgb_hex;
use kiln_controls::colour::{Press, Swatches};
use kiln_controls::{Button, Tick, by_hand};
use kiln_layers::few::{FewColours, Own};
use kiln_look::colours::CONTROL_EDGE;
use kiln_look::sizes::{BORDER, gap};
use kiln_nodes::board::{Node, Place};
use kiln_nodes::follow::Follow;
use kiln_nodes::form::is;
use kiln_nodes::kind::Kind;
use kiln_nodes::wires::{Dot, From};
use kiln_paint_nodes::palette::{PALETTE, Palette, Shares};
use kiln_paint_nodes::palettes::{COLOURS, PALETTE_DOT, PALETTE_KIND, keeping, kept};
use kiln_window::Requests;
use kiln_work::board::Settings;

/// How many colours stand in a row.
const ACROSS: usize = 8;
/// The lighter and darker shades of each colour are a row.
const SHADES: usize = 5;
/// How high the bar is that shows how much of the picture each colour takes.
const BAR: f32 = 10.0;

/// Whether a node shows colours.
pub(crate) fn has_colours(kind: &Kind) -> bool {
    kind.gives(PALETTE_DOT).is_some_and(|gives| gives.form == PALETTE) || kind.setting(COLOURS).is_some()
}

/// The palette that a node gives, or that it shows.
pub(crate) fn palette_of(follow: &Follow, place: Place) -> Option<&Palette> {
    let gives = follow.passed(&From { place, dot: Dot::new(PALETTE_DOT) });
    gives.into_iter().chain(follow.shown(place)).find_map(|passed| is::<Palette>(&*passed.thing))
}

impl Paint {
    /// Draws the colours of a node, and gives what the user changed.
    pub fn palette_form(&mut self, ui: &mut Ui, place: Place, kind: &'static Kind, node: &Node, kiln: &Requests) -> Settings {
        let kept = kept(kind, node);
        let keeps = kind.key == PALETTE_KIND;
        let has_own = kind.setting(COLOURS).is_some();
        // A palette that is joined gives the colours.
        let can_change = has_own && !node.takes.contains_key(PALETTE_DOT);
        let given = kiln.follow.and_then(|follow| palette_of(follow, place)).map_or(vec![], |palette| palette.0.to_vec());
        let list = if keeps && !kept.is_empty() {
            Palette::from_list(&kept).0.to_vec()
        } else {
            // What was worked out can be a moment behind a colour that is being dragged.
            let newer = |own: Own| kept.iter().find(|other| can_change && other.id == own.id).copied().unwrap_or(own);
            given.into_iter().map(newer).collect()
        };
        if list.is_empty() {
            return vec![];
        }
        let shown = kiln.follow.and_then(|follow| follow.shown(place)).and_then(|passed| is::<Shares>(&*passed.thing));
        let shares: Vec<f32> =
            shown.filter(|shares| shares.0.len() == list.len()).map_or(vec![], |shares| shares.0.iter().map(|(_, share)| *share).collect());
        if !shares.is_empty() {
            let parts = list.iter().map(|own| own.colour).zip(shares.iter().copied());
            share_bar(ui, parts, "How much of the picture each colour takes");
        }
        let changed = self.show_colours(ui, &list, &shares, can_change, if has_own { ACROSS } else { SHADES });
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
            let is_taken = kiln.follow.is_some_and(|follow| follow.is_taken(place));
            let mut is_kept = is_taken || !kept.is_empty();
            let tick = Tick::new(&mut is_kept, "Keep these").tip("They stay when the picture changes").on_if(!is_taken);
            if tick.why_off("A canvas takes these colours, so the palette keeps them").show(ui).changed() {
                new = Some(if is_kept { list.clone() } else { vec![] });
            }
            let own = self.drawings.get(&place.document).map(|rest| &rest.drawing.palette).filter(|own| !own.is_empty());
            let button = Button::new("Take the drawing's palette").tip("The palette of the drawing, in place of these colours");
            if button.on_if(own.is_some()).why_off("The palette of the drawing is empty").show(ui).clicked() {
                // A canvas that uses these goes to the new ones by their place.
                new = own.and_then(|own| FewColours::from_list(&list, None)?.with_all(own)).map(|few| few.list().to_vec()).or(new);
            }
        } else if has_own {
            let why = if can_change { "These are the colours of the picture" } else { "The colours come from the joined palette" };
            let reset = Button::new("Reset colours").tip("Back to the colours of the picture");
            if reset.on_if(can_change && !kept.is_empty()).why_off(why).show(ui).clicked() {
                new = Some(vec![]);
            }
        }
        new.map_or(vec![], |list| vec![(COLOURS, keeping(&list))])
    }

    /// The colours in rows. A click on one that cannot be changed paints with it. Gives the place of the one that was changed.
    fn show_colours(&mut self, ui: &mut Ui, list: &[Own], shares: &[f32], can_change: bool, across: usize) -> Option<(usize, [u8; 3])> {
        let colours: Vec<[u8; 3]> = list.iter().map(|own| own.colour).collect();
        let began: Vec<[u8; 3]> = list.iter().map(|own| own.began).collect();
        let notes: Vec<String> = (0..list.len())
            .map(|n| {
                let share = shares.get(n).map(|share| format!("{:.0}% of the picture", share * 100.0));
                let was = (can_change && began[n] != colours[n]).then(|| format!("was {}", rgb_hex(began[n])));
                share.into_iter().chain(was).collect::<Vec<_>>().join(", ")
            })
            .collect();
        let side = ((ui.available_width() - gap::XS * (across - 1) as f32) / across as f32).floor();
        let swatches = Swatches::new(&colours, side).second().notes(&notes);
        let swatches = if can_change { swatches.edits(&began) } else { swatches.tip("paint with it") };
        match swatches.show(ui)? {
            Press::Pick(colour) => self.kit.colours[0] = Some(colour),
            Press::Second(colour) => self.kit.colours[1] = Some(colour),
            Press::Change(n, colour) => return Some((n, colour)),
            Press::Remove(_) | Press::Give(_) | Press::Move(..) => {}
        }
        None
    }

    /// The colours that the user paints with follow the palette of the canvas that they are in.
    pub fn follow_recoloured(&mut self, canvas: Option<Place>) {
        // Those of another canvas wait until the user is in that one, here or in another window.
        let Some(sheets) = canvas.and_then(|canvas| self.canvases.get_mut(&canvas)) else { return };
        let changes = sheets.painting.take_recoloured();
        let becomes = |colour: [u8; 3]| changes.iter().find(|[was, _]| *was == colour).map_or(colour, |[_, now]| *now);
        self.kit.colours = self.kit.colours.map(|colour| colour.map(becomes));
    }
}

/// How much each colour takes, as parts of a bar. `name` says of what.
pub(crate) fn share_bar(ui: &mut Ui, parts: impl Iterator<Item = ([u8; 3], f32)> + Clone, name: &str) {
    let bar = by_hand::area(ui, vec2(ui.available_width(), BAR), Sense::hover(), name).rect;
    let (all, mut left) = (parts.clone().map(|(_, share)| share).sum::<f32>().max(f32::EPSILON), bar.left());
    for ([r, g, b], share) in parts {
        let wide = bar.width() * share / all;
        ui.painter().rect_filled(Rect::from_min_size(pos2(left, bar.top()), vec2(wide, BAR)), 0.0, Color32::from_rgb(r, g, b));
        left += wide;
    }
    ui.painter().rect_stroke(bar, 0.0, Stroke::new(BORDER, CONTROL_EDGE), StrokeKind::Inside);
}
