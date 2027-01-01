//! What stands around every module: the search, the help, the keys of a pretended module, saving and exporting.
use egui::{Key, Modifiers, ScrollArea, Ui};
use kiln_commands::change::ChangeKeys;
use kiln_commands::help::{After, Chapter, Help, Topic};
use kiln_commands::search::{Done, Entry, Search};
use kiln_commands::{Action, ActionList, Fixed, hear};
use kiln_controls::{Button, property, section};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_project::project::Project;
use kiln_saving::export::{self, Format};
use kiln_saving::{Answer, Asked, Choose, ExportCard, SaveInto};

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
    pub files: Files,
}

/// The part with files. It writes nothing, except the folders that the user saves into.
#[derive(Default)]
pub struct Files {
    /// The project that is saved into. Without one, only the system's window opens.
    pub project: Option<Project>,
    pub asked: Option<Asked>,
    pub saves: Option<SaveInto>,
    /// What was answered last.
    pub said: String,
    pub name: String,
    pub format: usize,
    pub page: bool,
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
                section::heading(ui, "Files");
                self.files.show(ui);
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
        let kiln = Chapter {
            id: "kiln",
            title: "Kiln",
            about: "",
            opens: false,
            lists: vec![],
            topics: Topic::read("# Projects\nA project is a folder."),
        };
        match self.help.as_mut().and_then(|help| help.show(ctx, &kiln, &chapters(), true)) {
            Some(After::Open(_)) => self.help = None,
            Some(After::ChangeKeys(module)) => (self.help, self.keys) = (None, ChangeKeys::of(module)),
            Some(After::Close) => self.help = None,
            None => {}
        }
    }
}

fn chapters() -> Vec<Chapter> {
    vec![Chapter { id: "draw", title: "Draw", about: "Draws pictures.", opens: true, lists: vec![&DRAW], topics: Topic::read(TOPICS) }]
}

impl Files {
    /// Draws the buttons, and what they open.
    fn show(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let pictures = |choose: Choose| choose.types("Pictures", &["png", "jpg"]);
            for (name, choose) in [
                ("Choose a file…", pictures(Choose::file("Choose a picture"))),
                ("Choose files…", pictures(Choose::files("Choose pictures"))),
                ("Choose a folder…", Choose::folder("Choose a folder").starts_in(&std::env::temp_dir())),
                ("Save anywhere…", pictures(Choose::save("Save the picture", "Hero"))),
            ] {
                if Button::new(name).on_if(self.asked.is_none()).why_off("Another window is open").show(ui).clicked() {
                    self.asked = Some(choose.ask(ui.ctx()));
                }
            }
            let project = self.project.as_ref();
            let picture = || SaveInto::file(project, "draw", "Export the picture", "Hero").types("Pictures", &["png", "jpg"]);
            let mut asks = None;
            if Button::new("Export a picture").show(ui).clicked() {
                asks = Some(picture().kinds(&["sprites", "textures", "ui"]));
            }
            if Button::new("Export a folder").show(ui).clicked() {
                asks = Some(SaveInto::folder(project, "draw", "Export every frame").kinds(&["animations"]));
            }
            if Button::new("Save as").show(ui).clicked() {
                let own = SaveInto::file(project, "draw", "Save the drawing", "Hero").types("Drawings", &["kdraw"]);
                let folder = project.map(|project| project.folder.join("source")).unwrap_or_default();
                asks = Some(own.own_file().kinds(&["source_art"]).starts_in(&folder));
            }
            self.saves = self.saves.take().or(asks);
        });
        ui.horizontal_wrapped(|ui| {
            const FORMATS: [(&str, &str, &str); 4] = [
                ("Pictures", "PNG", "Every colour stays as it is, also what is see-through."),
                ("Pictures", "JPG", "Small files for photos. Nothing is see-through."),
                ("Moving", "GIF", "Plays everywhere, with 256 colours at most."),
                ("Moving", "Video", "For film."),
            ];
            let list: Vec<_> =
                FORMATS.iter().enumerate().map(|(i, (group, name, about))| Format::new(i, name, about).group(group)).collect();
            let list: Vec<_> = list.into_iter().map(|format| format.off_when(format.value == 3, "Nothing moves in this drawing")).collect();
            let mut close = false;
            let pressed = ExportCard::new("draw", "Exports the drawing").keep_rows(usize::from(self.format != 1)).show(ui, |ui, end| {
                export::name(ui, &mut self.name, "Hero");
                let format = export::formats(ui, &mut self.format, &list);
                if format == 1 {
                    kiln_controls::Property::new("Quality").show(ui, |ui| property::shown_value(ui, "90", false));
                }
                end.main(format!("Export {}", list[format].name));
                end.place("art/exports");
                end.off_when(self.name.is_empty(), "Type a name first");
                end.stays();
                close = Button::new("Close this card").show(ui).clicked();
            });
            if pressed {
                self.said = format!("Exported {}", self.name);
            }
            if close && export::is_open(ui.ctx(), "draw") {
                export::close(ui.ctx(), "draw");
            }
            ExportCard::new("empty", "Exports the drawing").nothing_when(true, "Draw something first.").show(ui, |_, _| ());
            ExportCard::new("quiet", "Exports the board").quiet().show(ui, |ui, _| _ = export::name(ui, &mut self.name, "Board"));
            if Button::new("Open the first card").show(ui).clicked() {
                export::open(ui.ctx(), "draw");
            }
            if export::page_button(ui, self.page, "Opens the page where the game is exported").clicked() {
                self.page = !self.page;
            }
            ui.add(egui::Label::new(if self.said.is_empty() { "Nothing was saved." } else { &self.said }).truncate());
        });
        if let Some(files) = Asked::answer(&mut self.asked) {
            self.said = if files.is_empty() {
                "Cancelled".into()
            } else {
                files.iter().map(|file| file.display().to_string()).collect::<Vec<_>>().join(", ")
            };
        }
        if let Some(answer) = self.saves.as_mut().and_then(|saves| saves.show(ui.ctx())) {
            self.saves = None;
            self.said = match answer {
                Answer::Save(path) => format!("Would save {}", path.display()),
                Answer::Cancel => "Cancelled".into(),
            };
        }
    }
}
