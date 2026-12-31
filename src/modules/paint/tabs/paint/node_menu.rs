//! The rows that add a node, in the menu of a wire let go over empty space or of a right-click there
//! (`Paint::drop_menu`): a search over everything
//! a node can do, and the groups until something is typed. What there is, is in nodes/offers.rs, and the templates among
//! them in templates.rs.
use super::dots::Carries;
use super::links::Way;
use super::nodes::{GROUPS, Offer};
use super::templates::{self, Ready, Template};
use crate::theme;
use crate::ui::menu;
use std::path::PathBuf;

/// A menu of no more nodes than this has them all in sight.
const FLAT_MENU: usize = 6;

/// What was picked in the menu.
pub(super) enum Pick {
    Node(&'static Offer),
    Ready(&'static Ready),
    /// One of the person's own templates, by its place in their list.
    Own(usize),
    /// The same, to delete it.
    Delete(usize),
}

/// The templates that go with a wire, or all of them.
struct Fitting<'a> {
    ready: Vec<&'static Ready>,
    own: Vec<(usize, &'a Template)>,
    /// The person has templates, whether they fit or not.
    any: &'a [(PathBuf, Template)],
}

impl Fitting<'_> {
    fn len(&self) -> usize {
        self.ready.len() + self.own.len()
    }
    /// What each is found by, in the order of `row`.
    fn names(&self) -> Vec<String> {
        let ready = self.ready.iter().map(|r| format!("{}{}{} {} template", r.template().name, menu::ALSO, r.what, r.also));
        ready.chain(self.own.iter().map(|(_, t)| format!("{}{}template", t.name, menu::ALSO))).collect()
    }
    fn row(&self, ui: &mut egui::Ui, n: usize, picked: &mut Option<Pick>) -> egui::Response {
        let (resp, pick) = match self.ready.get(n) {
            Some(r) => (menu::told(ui, r.icon, &r.template().name, r.what), Pick::Ready(r)),
            None => {
                let (at, t) = self.own[n - self.ready.len()];
                (menu::told(ui, "template", &t.name, "Your template"), Pick::Own(at))
            }
        };
        if resp.clicked() {
            *picked = Some(pick);
        }
        resp
    }
    fn menu(&self, ui: &mut egui::Ui, picked: &mut Option<Pick>) {
        menu::sub_told(ui, "template", "Templates", "Ready-made looks, and your own", |ui| {
            for n in 0..self.len() {
                if n == self.ready.len() && n > 0 {
                    ui.separator();
                }
                self.row(ui, n, picked);
            }
            ui.separator();
            if self.any.is_empty() {
                let how = "To add your own, right-click a group: Save as template";
                ui.label(egui::RichText::new(how).size(theme::text::SMALL).color(theme::TEXT_MUTED));
                return;
            }
            menu::sub(ui, "delete", "Delete a template", |ui| {
                for (n, (_, t)) in self.any.iter().enumerate() {
                    if menu::item(ui, "delete", &t.name).clicked() {
                        *picked = Some(Pick::Delete(n));
                    }
                }
            });
        });
    }
}

/// What a node is found by: its name, its other names, and both in American spelling, as other programs have them.
fn searched(o: &Offer) -> String {
    let words = format!("{} {}", o.name(), o.also);
    let american = words.replace("olour", "olor").replace("rey", "ray").replace("ise", "ize");
    format!("{}{}{words} {american}", o.name(), menu::ALSO)
}

/// The one picked of the nodes and templates on offer, `own` those of the person: all of them without a wire; with one,
/// those that take what it `passes`, or that give it when the wire comes in, and the nodes that take nothing, which are
/// put there without it.
pub(super) fn rows(ui: &mut egui::Ui, wire: Option<(&[Carries], Way)>, own: &[(PathBuf, Template)]) -> Option<Pick> {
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
    let joins = |t: &Template| match wire {
        None => true,
        Some((passes, way)) if way.goes_out() => !t.takes(passes).is_empty(),
        Some((passes, _)) => t.gives(passes).is_some(),
    };
    let templates = Fitting {
        ready: templates::ready().iter().filter(|r| joins(r.template())).collect(),
        own: own.iter().enumerate().filter(|(_, (_, t))| joins(t)).map(|(n, (_, t))| (n, t)).collect(),
        any: own,
    };
    let all: Vec<&'static Offer> = GROUPS.iter().flat_map(|g| g.offers).filter(fits).collect();
    let row = |ui: &mut egui::Ui, o: &'static Offer, picked: &mut Option<Pick>| {
        let mut resp = menu::told(ui, o.icon(), o.name(), o.what);
        if let Some(tip) = o.tip() {
            resp = resp.on_hover_text(tip);
        }
        if resp.clicked() {
            *picked = Some(Pick::Node(o));
        }
        resp
    };
    let mut picked = None;
    if all.len() <= FLAT_MENU {
        for o in all {
            row(ui, o, &mut picked);
        }
        if templates.len() > 0 {
            templates.menu(ui, &mut picked);
        }
        return picked;
    }
    let mut names: Vec<String> = all.iter().map(|o| searched(o)).collect();
    names.extend(templates.names());
    let found = menu::find_told(ui, "Find a node or template", &names, |ui, at| match at {
        menu::Shown::Row(i) => Some(match all.get(i) {
            Some(o) => row(ui, o, &mut picked),
            None => templates.row(ui, i - all.len(), &mut picked),
        }),
        menu::Shown::Rest => {
            if templates.len() > 0 {
                templates.menu(ui, &mut picked);
            }
            for g in GROUPS {
                let of: Vec<&'static Offer> = g.offers.iter().filter(fits).collect();
                match of[..] {
                    [] => {}
                    [only] => _ = row(ui, only, &mut picked),
                    _ => {
                        menu::sub_told(ui, g.icon, g.name, g.what, |ui| {
                            for o in &of {
                                row(ui, o, &mut picked);
                            }
                        });
                    }
                }
            }
            None
        }
    });
    // Enter picks a row without a click.
    picked.or_else(|| {
        let i = found?;
        Some(match all.get(i) {
            Some(o) => Pick::Node(o),
            None => match templates.ready.get(i - all.len()) {
                Some(r) => Pick::Ready(r),
                None => Pick::Own(templates.own.get(i - all.len() - templates.ready.len())?.0),
            },
        })
    })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/node_menu/tests.rs"]
mod tests;
