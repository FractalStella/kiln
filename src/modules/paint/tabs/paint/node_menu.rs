//! The rows that add a node, in the menu of a wire let go over empty space or of a right-click there
//! (`Paint::drop_menu`): a search over everything
//! a node can do, and the groups until something is typed. What there is, is in nodes/offers.rs.
use super::dots::Carries;
use super::links::Way;
use super::nodes::{GROUPS, Offer};
use crate::ui::menu;

/// A menu of no more nodes than this has them all in sight.
const FLAT_MENU: usize = 6;

/// What a node is found by: its name, its other names, and both in American spelling, as other programs have them.
fn searched(o: &Offer) -> String {
    let words = format!("{} {}", o.name(), o.also);
    let american = words.replace("olour", "olor").replace("rey", "ray").replace("ise", "ize");
    format!("{}{}{words} {american}", o.name(), menu::ALSO)
}

/// The one picked of the nodes on offer: all of them without a wire; with one, those that take what it `passes`, or that
/// give it when the wire comes in, and those that take nothing, which are put there without it.
pub(super) fn rows(ui: &mut egui::Ui, wire: Option<(&[Carries], Way)>) -> Option<&'static Offer> {
    let fits = |o: &&Offer| {
        let Some((passes, way)) = wire else { return true };
        if way.goes_out() {
            // What makes a picture of nothing takes no wire, and is here too: it would be looked for in vain.
            let alone = o.kind().takes().is_empty() && o.kind().gives().iter().any(|g| g.what == Carries::Picture);
            (alone && passes.contains(&Carries::Picture)) || o.kind().is_for(passes)
        } else {
            o.kind().gives().iter().any(|g| passes.contains(&g.what))
        }
    };
    let all: Vec<&'static Offer> = GROUPS.iter().flat_map(|g| g.offers).filter(fits).collect();
    let mut picked = None;
    let mut row = |ui: &mut egui::Ui, o: &'static Offer| {
        let mut resp = menu::told(ui, o.icon(), o.name(), o.what);
        if let Some(tip) = o.tip() {
            resp = resp.on_hover_text(tip);
        }
        if resp.clicked() {
            picked = Some(o);
        }
        resp
    };
    if all.len() <= FLAT_MENU {
        all.into_iter().for_each(|o| _ = row(ui, o));
        return picked;
    }
    let names: Vec<String> = all.iter().map(|o| searched(o)).collect();
    let found = menu::find_told(ui, "Find a node", &names, |ui, at| match at {
        menu::Shown::Row(i) => Some(row(ui, all[i])),
        menu::Shown::Rest => {
            for g in GROUPS {
                let of: Vec<&'static Offer> = g.offers.iter().filter(fits).collect();
                match of[..] {
                    [] => {}
                    [only] => _ = row(ui, only),
                    _ => _ = menu::sub_told(ui, g.icon, g.name, g.what, |ui| of.iter().for_each(|o| _ = row(ui, o))),
                }
            }
            None
        }
    });
    picked.or(found.map(|i| all[i]))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/node_menu/tests.rs"]
mod tests;
