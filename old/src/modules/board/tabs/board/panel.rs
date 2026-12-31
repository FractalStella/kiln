//! The panel of one card: its title and what is set on it, then a folded section for each longer thing. What is empty
//! starts folded, so a plain card fits without scrolling.
use super::*;
use crate::theme::kit::{self, prop_row};
use crate::theme::{look, size, text};
use crate::ui::menu::{self, Found};
use crate::ui::{date, files};
use eframe::egui::{CornerRadius, CursorIcon, FontId, Label, Layout, RichText, ScrollArea, Sense, Ui};
use std::path::{Path, PathBuf};

/// The pictures of a card, small enough for a few in one row.
const THUMB_H: f32 = 80.0;
/// The bar under Checklist.
const PROGRESS_H: f32 = 4.0;
/// The cover colours stay in two rows.
const COVER_W: f32 = 260.0;
/// The dialog for a linked file.
pub(super) const PICK_FILE: &str = "board_work_file";

/// A property that a card can go without. Status is always there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prop {
    Owner,
    Priority,
    Start,
    Due,
    Points,
    Labels,
    Parent,
    Kind,
}

/// In the order of the panel: the icon in the menu, and the name.
const PROPS: [(Prop, &str, &str); 8] = [
    (Prop::Owner, "user", "Owner"),
    (Prop::Priority, "bolt", "Priority"),
    (Prop::Start, "calendar", "Start"),
    (Prop::Due, "calendar", "Due"),
    (Prop::Points, "measure", "Estimate"),
    (Prop::Labels, "tag", "Labels"),
    (Prop::Parent, "board", "Part of"),
    (Prop::Kind, "entity", "Type"),
];

impl Prop {
    fn is_set(self, c: &Card) -> bool {
        match self {
            Prop::Owner => !c.who.is_empty(),
            Prop::Priority => c.priority > 0,
            Prop::Start => !c.start.is_empty(),
            Prop::Due => !c.due.is_empty(),
            Prop::Points => c.points > 0,
            Prop::Labels => !c.labels.is_empty(),
            Prop::Parent => c.parent > 0,
            Prop::Kind => c.kind > 0,
        }
    }
}

/// The properties the panel shows: those that are set and those that were added. A row stays until another card opens, so
/// clearing its value does not move the rows under it.
#[derive(Default)]
pub(super) struct Props {
    card: (usize, u32),
    rows: Vec<Prop>,
}

impl Props {
    fn follow(&mut self, b: usize, c: &Card) {
        if self.card != (b, c.id) {
            *self = Props { card: (b, c.id), rows: vec![] };
        }
        for (prop, ..) in PROPS {
            if prop.is_set(c) && !self.rows.contains(&prop) {
                self.rows.push(prop);
            }
        }
    }
}

/// What is being written on a card and is not on it yet.
#[derive(Default)]
pub(super) struct Draft {
    comment: String,
    step: String,
    sub_task: String,
    /// The description opens as a field, not as it reads.
    edit: bool,
}

/// Where the card is in the file.
#[derive(Clone, Copy)]
struct At {
    b: usize,
    col: usize,
    i: usize,
    id: u32,
}

/// The card itself, apart from the rest of `Board` so that a field being typed in can be borrowed beside it.
fn card_at(doc: &mut Doc, at: At) -> &mut Card {
    &mut doc.boards[at.b].columns[at.col].cards[at.i]
}

struct Kid {
    id: u32,
    title: String,
    done: bool,
    kind: u8,
}

/// What the panel needs to know of the other cards, gathered before the card itself is changed.
struct Around {
    key: String,
    others: Vec<fields::Other>,
    kids: Vec<Kid>,
    waits_for: Vec<u32>,
}

impl Around {
    fn of(bd: &Bd, id: u32) -> Around {
        let kids = bd.columns.iter().flat_map(|col| col.cards.iter().filter(|c| c.parent == id).map(move |c| (col.state >= 3, c)));
        Around {
            key: key(bd, id),
            others: fields::others(bd, &[id]),
            kids: kids.map(|(done, c)| Kid { id: c.id, title: c.name().to_string(), done, kind: c.kind }).collect(),
            waits_for: bd.columns.iter().flat_map(|c| &c.cards).filter(|c| c.blocks.contains(&id)).map(|c| c.id).collect(),
        }
    }
    /// A linked card that was archived is not in the list, but still has its number.
    fn name(&self, id: u32) -> String {
        self.others.iter().find(|o| o.id == id).map_or_else(|| format!("#{id}"), |o| o.name.clone())
    }
}

/// A linked file or module: its name, its tooltip and the module it opens in.
fn describe_link(ui: &Ui, link: &str) -> (String, String, Option<&'static crate::suite::Module>) {
    if let Some(id) = link.strip_prefix("module:") {
        let m = crate::suite::module(id);
        return (format!("Open {}", m.map_or(id, |m| m.title)), "Opens the module".into(), m);
    }
    let path = linked_path(crate::workspace::current_folder().as_deref(), link);
    let name = path.file_name().map_or_else(|| link.to_string(), |n| n.to_string_lossy().to_string());
    let tip = if there(ui, &path) { path.display().to_string() } else { format!("{}\n(not found)", path.display()) };
    (name, tip, crate::suite::module_for(&path))
}

/// How a card keeps a file: from the folder of the project when it is in there, so that it is found on every computer.
fn link_to(folder: Option<&Path>, path: &Path) -> String {
    match folder.and_then(|f| path.strip_prefix(f).ok()) {
        Some(inside) => inside.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
        None => path.display().to_string(),
    }
}

/// The file of a link. An older one has its whole path.
fn linked_path(folder: Option<&Path>, link: &str) -> PathBuf {
    folder.map_or_else(|| PathBuf::from(link), |f| f.join(link))
}

pub(super) fn link_file(c: &mut Card, path: &Path) {
    let folder = crate::workspace::current_folder();
    let link = link_to(folder.as_deref(), path);
    let known = |l: &String| linked_path(folder.as_deref(), l) == path;
    if !c.files.iter().any(known) {
        c.files.push(link);
    }
}

/// Whether the file exists. The disk is asked every few seconds, not on every frame.
fn there(ui: &Ui, path: &Path) -> bool {
    const EVERY: f64 = 3.0;
    let id = egui::Id::unique(("board_link_there", path));
    let now = ui.input(|i| i.time);
    let last: Option<(f64, bool)> = ui.data(|d| d.get_temp(id));
    if let Some((_, there)) = last.filter(|(at, _)| now - at < EVERY) {
        return there;
    }
    let there = path.exists();
    ui.data_mut(|d| d.insert_temp(id, (now, there)));
    there
}

/// A folded section, open at first when there is something in it. `count` stands after its name.
fn section<R>(ui: &mut Ui, at: At, name: &str, count: &str, open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let title = if count.is_empty() { name.to_string() } else { format!("{name}  {count}") };
    // `open` only counts the first time: emptying a section must not shut it while the user works in it.
    let fold = kit::Fold::new(title).id_salt(("board_card", at.b, at.id, name)).default_open(open);
    fold.show(ui, add).body_returned
}

/// A line with an x at its end. True when the x was clicked.
fn removable(ui: &mut Ui, tip: &str, line: impl FnOnce(&mut Ui)) -> bool {
    let mut gone = false;
    card::ends(ui, size::ROW, |ui| gone = theme::icon_btn(ui, "close", tip).clicked(), line);
    gone
}

fn quiet(words: impl Into<String>) -> RichText {
    RichText::new(words).size(text::SMALL).color(theme::TEXT_MUTED)
}

/// A field for one more line of a list, with the keys again after Enter. Gives what was written.
fn one_more(ui: &mut Ui, id: &str, hint: &str, words: &mut String) -> Option<String> {
    let field = kit::TextEdit::singleline(words).id(egui::Id::unique(id)).hint_text(hint).desired_width(f32::INFINITY);
    let field = ui.add(field);
    if !theme::submitted(ui, &field) || words.trim().is_empty() {
        return None;
    }
    field.request_focus();
    Some(std::mem::take(words).trim().to_string())
}

impl Board {
    pub(super) fn card_panel(&mut self, ui: &mut Ui, b: usize, id: u32, acts: &mut Vec<Act>) {
        let Some(bd) = self.doc.boards.get(b) else { return };
        let Some((col, i)) = find(bd, id) else { return };
        let at = At { b, col, i, id };
        let around = Around::of(bd, id);
        ScrollArea::vertical().id_salt(("board_card", b, id)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = size::GAP_S;
            self.card_rows(ui, at, &around, acts);
        });
    }

    fn card_rows(&mut self, ui: &mut Ui, at: At, around: &Around, acts: &mut Vec<Act>) {
        self.head(ui, at, around, acts);
        self.properties(ui, at, acts);
        self.description(ui, at);
        self.checklist(ui, at);
        self.sub_tasks(ui, at, around, acts);
        self.linked_cards(ui, at, around, acts);
        self.linked_files(ui, at);
        self.pictures(ui, at);
        self.comments(ui, at);
        self.activity(ui, at);
    }

    /// The key and what the card is part of, its menu, and the title.
    fn head(&mut self, ui: &mut Ui, at: At, around: &Around, acts: &mut Vec<Act>) {
        let c = card_at(&mut self.doc, at);
        let parent = c.parent;
        let mut open = None;
        let right = |ui: &mut Ui| {
            if theme::icon_btn(ui, "close", "Close (Esc)").clicked() {
                acts.push(Act::Cmd("close"));
            }
            menu::icon(ui, "dots", "More for this card", |ui| {
                menu::sub(ui, "star", "Icon", |ui| {
                    if marks::icon_tiles(ui, &mut c.icon) {
                        ui.close();
                    }
                });
                menu::sub(ui, "paint", "Cover colour", |ui| {
                    ui.set_max_width(COVER_W);
                    colour::choice(ui, &PALETTE, &mut c.cover);
                });
                ui.separator();
                card::keep_or_drop(ui, acts);
            });
            if theme::icon_btn(ui, "copy", "Copy key and title").clicked() {
                acts.push(Act::Cmd(actions::COPY_KEY.id));
            }
        };
        card::ends(ui, size::ROW, right, |ui| {
            ui.label(RichText::new(&around.key).color(theme::TEXT_MUTED));
            if parent > 0 {
                ui.label(RichText::new("›").color(theme::TEXT_MUTED));
                let name = kit::Button::new(around.name(parent)).frame(false).truncate();
                if ui.add(name).on_hover_text("Open the card this one is part of").clicked() {
                    open = Some(parent);
                }
            }
        });
        if let Some(parent) = open {
            acts.push(Act::Open(at.b, parent));
        }
        let c = card_at(&mut self.doc, at);
        let title = ui.add(
            kit::TextEdit::multiline(&mut c.title)
                .id(egui::Id::unique(("board_title", at.b, at.id)))
                .hint_text("Card title")
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .font(FontId::new(text::HEADING, theme::semibold())),
        );
        if self.name_it.take_if(|id| *id == at.id).is_some() {
            title.request_focus();
        }
        ui.add_space(size::GAP_S);
    }

    fn properties(&mut self, ui: &mut Ui, at: At, acts: &mut Vec<Act>) {
        let bd = &self.doc.boards[at.b];
        prop_row(ui, "Status", "", |ui| {
            if let Some(col) = fields::status(ui, bd, Some(at.col)) {
                acts.push(Act::Status(col));
            }
        });
        self.props.follow(at.b, &bd.columns[at.col].cards[at.i]);
        for (prop, _, name) in PROPS {
            if self.props.rows.contains(&prop) {
                self.property(ui, at, prop, name);
            }
        }
        if self.props.rows.len() == PROPS.len() {
            return;
        }
        let rows = &mut self.props.rows;
        menu::named(ui, "plus", "Add property", |ui| {
            for (prop, icon, name) in PROPS {
                if !rows.contains(&prop) && menu::item(ui, icon, name).clicked() {
                    rows.push(prop);
                    ui.close();
                }
            }
        });
    }

    fn property(&mut self, ui: &mut Ui, at: At, prop: Prop, name: &str) {
        let bd = &self.doc.boards[at.b];
        match prop {
            Prop::Owner => {
                let owners = fields::owners(bd);
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "", |ui| {
                    if let Some(who) = fields::owner(ui, &owners, Some(&c.who), "Nobody", "Use") {
                        c.who = who;
                    }
                });
            }
            Prop::Priority => {
                let names = bd.prio_names();
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "", |ui| {
                    if let Some(p) = fields::priority(ui, &names, Some(c.priority)) {
                        c.priority = p;
                    }
                });
            }
            Prop::Kind => {
                let names = bd.kind_names();
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "", |ui| {
                    if let Some(k) = fields::kind(ui, &names, Some(c.kind)) {
                        c.kind = k;
                    }
                });
            }
            Prop::Start => {
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "", |ui| date::field(ui, &mut c.start, "No date"));
            }
            Prop::Due => {
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "", |ui| date::field(ui, &mut c.due, "No date"));
            }
            Prop::Points => {
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "Points or hours: whatever your team counts in", |ui| {
                    let unit = if c.points == 1 { " point" } else { " points" };
                    ui.add(kit::DragValue::new(&mut c.points).range(0..=MOST_POINTS).suffix(unit));
                });
            }
            Prop::Labels => self.labels(ui, at, name),
            Prop::Parent => {
                let cards = fields::parents(bd, &[at.id]);
                let c = card_at(&mut self.doc, at);
                prop_row(ui, name, "", |ui| {
                    if let Some(parent) = fields::parent(ui, &cards, Some(c.parent)) {
                        c.parent = parent;
                    }
                });
            }
        }
    }

    /// The labels of the card in as many rows as they need, then the menu that puts them on and takes them off.
    fn labels(&mut self, ui: &mut Ui, at: At, name: &str) {
        let bd = &mut self.doc.boards[at.b];
        let on = bd.columns[at.col].cards[at.i].labels.clone();
        let mut found = None;
        prop_row(ui, name, "", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                for (k, (name, colour)) in on.iter().filter_map(|k| Some((*k, bd.labels.get(*k)?))) {
                    // The menu takes a label off too, but nothing on the card says so (QA-0275).
                    if kit::chip_removable(ui, name, rgb(*colour), &format!("Take {name} off the card")) {
                        found = Some(Found::Row(k));
                    }
                }
                menu::icon(ui, "plus", "Labels", |ui| {
                    found = found.take().or(fields::find_label(ui, &bd.labels, |k| on.contains(&k)));
                });
            });
        });
        let label = match found {
            Some(Found::Row(k)) => Some(k),
            Some(Found::Typed(name)) => Board::add_label(bd, &name),
            None => None,
        };
        let Some(label) = label else { return };
        let labels = &mut bd.columns[at.col].cards[at.i].labels;
        if on.contains(&label) {
            labels.retain(|k| *k != label);
        } else {
            labels.push(label);
        }
    }

    /// The text as it reads, or its field while it is empty or being written.
    fn description(&mut self, ui: &mut Ui, at: At) {
        let id = egui::Id::unique(("board_desc", at.b, at.id));
        let c = card_at(&mut self.doc, at);
        let empty = c.text.trim().is_empty();
        let start = &mut self.drafts.entry((at.b, at.id)).or_default().edit;
        section(ui, at, "Description", "", !empty, |ui| {
            if empty || *start || ui.memory(|m| m.has_focus(id)) {
                let field = kit::TextEdit::multiline(&mut c.text)
                    .id(id)
                    .hint_text("**bold**, - lists, # headings")
                    .desired_width(f32::INFINITY)
                    .desired_rows(4);
                let field = ui.add(field);
                if std::mem::take(start) {
                    field.request_focus();
                }
                return;
            }
            let look = crate::ui::markdown::Look {
                size: text::BODY,
                ink: theme::TEXT,
                soft: theme::SEPARATOR,
                accent: theme::ACCENT,
                panel: theme::CONTROL,
            };
            // The text has its own spacing, which must not stay for what follows.
            ui.scope(|ui| crate::ui::markdown::show(ui, &crate::formats::md::parse(&c.text), &look));
            if theme::btn(ui, "Edit").clicked() {
                *start = true;
            }
        });
    }

    fn checklist(&mut self, ui: &mut Ui, at: At) {
        let c = card_at(&mut self.doc, at);
        let new = &mut self.drafts.entry((at.b, at.id)).or_default().step;
        let ticked = c.checks.iter().filter(|k| k.0).count();
        let count = if c.checks.is_empty() { String::new() } else { format!("{ticked} of {}", c.checks.len()) };
        section(ui, at, "Checklist", &count, !c.checks.is_empty(), |ui| {
            if !c.checks.is_empty() {
                let done = ticked as f32 / c.checks.len() as f32;
                ui.add(look::progress(done).desired_height(PROGRESS_H).fill(theme::SUCCESS));
            }
            let mut gone = None;
            let mut moved = None;
            for (n, (done, words)) in c.checks.iter_mut().enumerate() {
                let row = ui.scope(|ui| {
                    if removable(ui, "Remove", |ui| step(ui, at, n, done, words)) {
                        gone = Some(n);
                    }
                });
                let row = row.response;
                if row.dnd_hover_payload::<CheckDrag>().is_some() {
                    let edge = Stroke::new(theme::BORDER_WIDTH, theme::ACCENT);
                    ui.painter().rect_stroke(row.rect, look::ROUND, edge, egui::StrokeKind::Outside);
                }
                if let Some(from) = row.dnd_release_payload::<CheckDrag>() {
                    moved = Some((from.0, n));
                }
            }
            if let Some((from, to)) = moved
                && from < c.checks.len()
            {
                let step = c.checks.remove(from);
                c.checks.insert(to.min(c.checks.len()), step);
            }
            if let Some(n) = gone {
                c.checks.remove(n);
            }
            if let Some(step) = one_more(ui, "board_new_check", "Add a step, then Enter", new) {
                c.checks.push((false, step));
            }
        });
    }

    fn sub_tasks(&mut self, ui: &mut Ui, at: At, around: &Around, acts: &mut Vec<Act>) {
        let kids = &around.kids;
        let new = &mut self.drafts.entry((at.b, at.id)).or_default().sub_task;
        let done = kids.iter().filter(|k| k.done).count();
        let count = if kids.is_empty() { String::new() } else { format!("{done} of {}", kids.len()) };
        section(ui, at, "Sub-tasks", &count, !kids.is_empty(), |ui| {
            for kid in kids {
                let ink = if kid.done { theme::TEXT_MUTED } else { theme::TEXT };
                let kind = kid.kind;
                let name = RichText::new(&kid.title).color(ink);
                let name = if kid.done { name.strikethrough() } else { name };
                let line = kit::Button::new((marks::atom(move |p, r| paint_kind(p, r, kind)), name)).frame(false).truncate();
                if ui.add(line).on_hover_text("Open").clicked() {
                    acts.push(Act::Open(at.b, kid.id));
                }
            }
            if let Some(title) = one_more(ui, "board_new_sub", "Add a sub-task, then Enter", new) {
                acts.push(Act::New { b: at.b, col: at.col, title, parent: at.id, lane: None, pick: false });
            }
        });
    }

    fn linked_cards(&mut self, ui: &mut Ui, at: At, around: &Around, acts: &mut Vec<Act>) {
        let c = card_at(&mut self.doc, at);
        let n = c.blocks.len() + around.waits_for.len();
        let count = if n == 0 { String::new() } else { n.to_string() };
        section(ui, at, "Linked cards", &count, n > 0, |ui| {
            let line = |ui: &mut Ui, how: &str, ink: Color32, other: u32, acts: &mut Vec<Act>| {
                removable(ui, "Remove the link", |ui| {
                    ui.label(RichText::new(how).size(text::SMALL).color(ink));
                    if ui.add(kit::Button::new(around.name(other)).frame(false).truncate()).on_hover_text("Open").clicked() {
                        acts.push(Act::Open(at.b, other));
                    }
                })
            };
            for other in &around.waits_for {
                if line(ui, "Waits for", theme::DANGER, *other, acts) {
                    acts.push(Act::Link(at.b, *other, at.id, false));
                }
            }
            let mut gone = None;
            for other in &c.blocks {
                if line(ui, "Blocks", theme::TEXT_MUTED, *other, acts) {
                    gone = Some(*other);
                }
            }
            if let Some(other) = gone {
                c.blocks.retain(|x| *x != other);
            }
            ui.horizontal_wrapped(|ui| {
                menu::named(ui, "plus", "Waits for", |ui| {
                    if let Some(other) = fields::find_card(ui, &around.others) {
                        acts.push(Act::Link(at.b, other, at.id, true));
                    }
                });
                menu::named(ui, "plus", "Blocks", |ui| {
                    if let Some(other) = fields::find_card(ui, &around.others)
                        && !c.blocks.contains(&other)
                    {
                        c.blocks.push(other);
                    }
                });
            });
        });
    }

    fn linked_files(&mut self, ui: &mut Ui, at: At) {
        let c = card_at(&mut self.doc, at);
        let mut add = None;
        let asked = &mut self.asked.file;
        let count = if c.files.is_empty() { String::new() } else { c.files.len().to_string() };
        section(ui, at, "Linked files", &count, !c.files.is_empty(), |ui| {
            let mut gone = None;
            for (n, link) in c.files.iter().enumerate() {
                if removable(ui, "Remove the link (the file stays)", |ui| file_line(ui, link)) {
                    gone = Some(n);
                }
            }
            if let Some(n) = gone {
                c.files.remove(n);
            }
            menu::named(ui, "link", "Link a file or module", |ui| {
                if let Some(link) = find_file(ui, || *asked = Some((at.b, at.id))) {
                    add = Some(link);
                    ui.close();
                }
            });
        });
        match add {
            Some(Link::File(path)) => link_file(c, &path),
            Some(Link::Module(id)) => {
                let link = format!("module:{id}");
                if !c.files.contains(&link) {
                    c.files.push(link);
                }
            }
            None => {}
        }
    }

    fn pictures(&mut self, ui: &mut Ui, at: At) {
        let c = card_at(&mut self.doc, at);
        let (todo, pic, imgs) = (&mut self.todo, &mut self.pic, &self.imgs);
        let count = if c.images.is_empty() { String::new() } else { c.images.len().to_string() };
        let mut gone = None;
        section(ui, at, "Pictures", &count, !c.images.is_empty(), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (n, id) in c.images.iter().enumerate() {
                    let Some(t) = imgs.get(id).and_then(|m| m.tex.as_ref()) else {
                        if imgs.get(id).is_some_and(Img::unread) && theme::btn(ui, "Remove the picture that can't be read").clicked() {
                            gone = Some(*id);
                        }
                        continue;
                    };
                    let full = t.size_vec2();
                    let room = vec2((THUMB_H * full.x / full.y.max(1.0)).min(ui.available_width()), THUMB_H);
                    let image = egui::Image::new(t).fit_to_exact_size(room).corner_radius(CornerRadius::same(look::ROUND as u8));
                    let r = ui.add(image.sense(Sense::click()));
                    let r = kit::name(ui, r, &format!("Picture {}", n + 1)).on_hover_text("Click to view, right-click for more");
                    theme::focus_ring(ui, &r);
                    if r.clicked() {
                        *pic = Some(*id);
                    }
                    menu::right_click(&r, |ui| {
                        if menu::item(ui, "delete", "Remove the picture").clicked() {
                            gone = Some(*id);
                            ui.close();
                        }
                    });
                }
            });
            ui.horizontal(|ui| {
                if theme::btn(ui, "Add…").clicked() {
                    todo.push("image");
                }
                if theme::btn(ui, "Paste").on_hover_text("A picture from the clipboard (Ctrl+V)").clicked() {
                    todo.push("paste");
                }
            });
        });
        if let Some(id) = gone {
            c.images.retain(|x| *x != id);
        }
    }

    /// Always open at first: its field is what the panel ends with.
    fn comments(&mut self, ui: &mut Ui, at: At) {
        let c = card_at(&mut self.doc, at);
        let new = &mut self.drafts.entry((at.b, at.id)).or_default().comment;
        let today = today_s();
        let count = if c.comments.is_empty() { String::new() } else { c.comments.len().to_string() };
        section(ui, at, "Comments", &count, true, |ui| {
            let mut gone = None;
            for (n, comment) in c.comments.iter().enumerate() {
                if removable(ui, "Remove", |ui| {
                    ui.label(quiet(short_date(&comment.date, &today)));
                }) {
                    gone = Some(n);
                }
                ui.add(Label::new(&comment.text).wrap());
            }
            if let Some(n) = gone {
                c.comments.remove(n);
            }
            let field = kit::TextEdit::multiline(new)
                .id(egui::Id::unique("board_new_comment"))
                .hint_text("Write a comment (Ctrl+Enter)")
                .desired_rows(2)
                .desired_width(f32::INFINITY);
            let field = ui.add(field);
            let some = !new.trim().is_empty();
            let keys = field.has_focus() && ui.input(|i| i.modifiers.command) && theme::enter_pressed(ui);
            let send = theme::btn_if(ui, some, "Comment").on_disabled_hover_text("Write something first").clicked();
            if some && (send || keys) {
                c.comments.push(Comment { date: today, text: std::mem::take(new).trim().to_string() });
            }
        });
    }

    fn activity(&mut self, ui: &mut Ui, at: At) {
        let c = card_at(&mut self.doc, at);
        let today = today_s();
        section(ui, at, "Activity", "", false, |ui| {
            for (day, what) in c.log.iter().rev() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(quiet(short_date(day, &today)));
                    ui.label(quiet(what.as_str()));
                });
            }
            if !c.created.is_empty() {
                ui.label(quiet(format!("{} Created", short_date(&c.created, &today))));
            }
        });
    }
}

/// A step of the checklist: its grip, its tick and its words.
fn step(ui: &mut Ui, at: At, n: usize, done: &mut bool, words: &mut String) {
    let (place, grip) = ui.allocate_exact_size(egui::Vec2::splat(theme::size::ICON), Sense::drag());
    theme::glyph(ui.painter(), "grip", place.center(), theme::TEXT_MUTED);
    let grip = grip.on_hover_text("Drag to reorder");
    if grip.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if grip.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    grip.dnd_set_drag_payload(CheckDrag(n));
    kit::checkbox(ui, done, "");
    let field = kit::TextEdit::singleline(words).id(egui::Id::unique(("board_check", at.b, at.id, n)));
    ui.add(field.desired_width(f32::INFINITY));
}

/// A linked file with the module it opens in.
fn file_line(ui: &mut Ui, link: &str) {
    let (name, tip, module) = describe_link(ui, link);
    let to_module = link.strip_prefix("module:").is_some();
    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
        if let Some(m) = module.filter(|_| !to_module) {
            ui.label(quiet(m.title));
        }
        ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
            if !ui.add(kit::Button::new(name).frame(false).truncate()).on_hover_text(tip).clicked() {
                return;
            }
            match module.filter(|_| to_module) {
                Some(m) => crate::modules::request_tab(m.tabs[0]),
                None => crate::modules::request_open_file(&linked_path(crate::workspace::current_folder().as_deref(), link)),
            }
        });
    });
}

enum Link {
    File(PathBuf),
    Module(&'static str),
}

/// What a card can be linked to, in an open menu. `asked` is called when a dialog opens for it, which answers later.
fn find_file(ui: &mut Ui, asked: impl FnOnce()) -> Option<Link> {
    let mut picked = None;
    if let Some(folder) = crate::workspace::current_folder() {
        menu::sub(ui, "folder", "From this project", |ui| {
            // Read from the disk once, not on every frame the list is open.
            let id = ui.scope_id().with("project files");
            let (found, _) = menu::kept(ui, id, || {
                let files = crate::workspace::files(&folder).into_iter();
                files
                    .map(|(_, path, m)| (path.strip_prefix(&folder).unwrap_or(&path).display().to_string(), path, m.title))
                    .collect::<Vec<_>>()
            });
            let names: Vec<&str> = found.iter().map(|f| f.0.as_str()).collect();
            let hit = menu::find(ui, "Find a file", "", &names, |ui, i| menu::item(ui, "linked", names[i]).on_hover_text(found[i].2));
            if let Some(Found::Row(i)) = hit {
                picked = Some(Link::File(found[i].1.clone()));
            }
            menu::keep(ui, id, found);
        });
    }
    if menu::item(ui, "open", "Choose a file…").clicked() {
        files::pick(PICK_FILE, || files::Dialog::new().set_title("Link a file to this card"));
        asked();
        ui.close();
    }
    menu::sub(ui, "box", "A module to do it in", |ui| {
        let modules: Vec<&crate::suite::Module> = crate::suite::MODULES.iter().filter(|m| crate::suite::built(m.id)).collect();
        let names: Vec<&str> = modules.iter().map(|m| m.title).collect();
        let hit = menu::find(ui, "Find a module", "", &names, |ui, i| menu::item(ui, "", names[i]).on_hover_text(modules[i].tagline));
        if let Some(Found::Row(i)) = hit {
            picked = Some(Link::Module(modules[i].id));
        }
    });
    picked
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/panel/tests.rs"]
mod tests;
