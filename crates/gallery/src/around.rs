//! What stands around every module: the search, the help, and the keys of a pretended module.
use egui::{Key, Modifiers, ScrollArea, Ui};
use kiln_commands::change::ChangeKeys;
use kiln_commands::help::{After, Chapter, Help, Topic};
use kiln_commands::search::{Done, Entry, Search};
use kiln_commands::{Action, ActionList, Fixed, hear};
use kiln_controls::{Button, section};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;

static DRAW: ActionList = ActionList {
    id: "gallery_draw",
    title: "Draw",
    groups: &[
        (
            "Edit",
            &[
                Action::new("duplicate", "Duplicate").key(Modifiers::COMMAND, Key::D).icon(Icon::Copy).tip("Makes a copy beside it"),
                Action::new("delete", "Delete").key(Modifiers::NONE, Key::Delete).key(Modifiers::NONE, Key::Backspace),
                Action::new("bigger", "Larger brush").key(Modifiers::NONE, Key::CloseBracket).repeats(),
                Action::new("grid", "Pixel grid"),
            ],
        ),
        (
            "View",
            &[
                Action::new("play", "Play or stop").key(Modifiers::NONE, Key::Space).icon(Icon::Play),
                Action::new("fit", "Fit in view").key(Modifiers::NONE, Key::F),
                Action::new("flip", "Flip the view").key(Modifiers::NONE, Key::F),
                Action::gesture("pan", "Move the view", "Space+drag or middle drag"),
            ],
        ),
    ],
};

const TOPICS: &str = "# Brushes\nA brush paints with the colour on the left of the bar.\n[Shift+click] A straight line from the last stroke\n\n\
                      # Layers\nLayers stack, and the top one covers those under it.";

/// The page.
#[derive(Default)]
pub struct WindowPage {
    pub search: Option<Search>,
    pub help: Option<Help>,
    pub keys: ChangeKeys,
    /// What ran last.
    pub ran: String,
}

fn entries() -> Vec<Entry> {
    let entry = |name: &str, icon, kind: &str| Entry {
        name: name.into(),
        icon: Some((icon, TEXT_SECONDARY)),
        kind: kind.into(),
        ..Entry::default()
    };
    let mut all = vec![
        Entry { favourite: Some(true), ..entry("Draw", Icon::Pen, "Module") },
        Entry { favourite: Some(false), words: "video film".into(), ..entry("Cut", Icon::Play, "Module") },
        entry("A picture with a name that is far too long to fit in the row of a search.png", Icon::Image, "Picture in art"),
    ];
    all.extend(DRAW.actions().filter(|action| action.in_search).map(|action| Entry {
        name: action.name.into(),
        kind: "Draw".into(),
        keys: kiln_commands::keys::shown_all(&action.own_keys().take(1).collect::<Vec<_>>()),
        ..Entry::default()
    }));
    all
}

impl WindowPage {
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.search.is_none() {
            for action in hear::heard(&ctx, &[&DRAW]) {
                self.ran = action.name.into();
            }
        }
        let (search, help) = (Fixed::Search.pressed(&ctx), Fixed::Help.pressed(&ctx));
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| {
                section::heading(ui, "Search and help");
                ui.horizontal_wrapped(|ui| {
                    if Button::new("Search").with_icon(Icon::Search).keys(Fixed::Search.keys()).show(ui).clicked() || search {
                        self.search = Some(Search::default());
                    }
                    if Button::new("Help").with_icon(Icon::Help).keys(Fixed::Help.keys()).show(ui).clicked() || help {
                        self.help = Some(Help::about(Some("draw")));
                    }
                    for id in ["duplicate", "play"] {
                        if DRAW.as_button(&ctx, id).show(ui).clicked() {
                            self.ran = DRAW.get(id).name.into();
                        }
                    }
                    let words =
                        if self.ran.is_empty() { "Press a key of the list below.".into() } else { format!("Last ran: {}", self.ran) };
                    ui.add(egui::Label::new(words).truncate());
                });
                section::heading(ui, "Keys");
                self.keys.show(ui, &chapters());
            });
        });
        self.floating(&ctx);
    }

    /// The search and the help, when they are open.
    fn floating(&mut self, ctx: &egui::Context) {
        let entries = entries();
        match self.search.as_mut().and_then(|search| search.show(ctx, &entries)) {
            Some(Done::Picked(i)) => {
                self.ran = entries[i].name.clone();
                self.search = None;
            }
            Some(Done::Closed) => self.search = None,
            Some(Done::Starred(_)) | None => {}
        }
        let kiln =
            Chapter { id: "kiln", title: "Kiln", about: "", lists: vec![], topics: Topic::read("# Projects\nA project is a folder.") };
        match self.help.as_mut().and_then(|help| help.show(ctx, &kiln, &chapters())) {
            Some(After::ChangeKeys(module)) => (self.help, self.keys) = (None, ChangeKeys::of(module)),
            Some(After::Close) => self.help = None,
            None => {}
        }
    }
}

fn chapters() -> Vec<Chapter> {
    vec![Chapter { id: "draw", title: "Draw", about: "Draws pictures.", lists: vec![&DRAW], topics: Topic::read(TOPICS) }]
}
