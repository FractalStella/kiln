//! The Brushes panel: every brush as a tile with a stroke of it, or in a list. To search, to show one kind, to keep favourites
//! and to put in order; and what can be done with the brush in use.
use crate::kit::Tool;
use crate::module::Paint;
use crate::stock::{Stock, own_brush};
use egui::{
    Align, Context, DragAndDrop, FontId, Id, Layout, Rect, Response, ScrollArea, Sense, TextureHandle, TextureOptions, Ui, Vec2,
    ViewportId, vec2,
};
use kiln_base::text::free_name;
use kiln_brushes::packs::{self, GROUPS, PACKS};
use kiln_brushes::settings::key;
use kiln_brushes::stroke::Paints;
use kiln_brushes::{Brush, sample};
use kiln_controls::dialog::{self, Answer};
use kiln_controls::list::scroll_at_ends;
use kiln_controls::list::view::{self, Cells, ListMode};
use kiln_controls::menu::{self, Item};
use kiln_controls::message::empty_note;
use kiln_controls::text::{one_line, width};
use kiln_controls::{Button, DropDown, Field, by_hand, keyboard, tip};
use kiln_layers::Area;
use kiln_look::colours::{ACCENT, TEXT, TEXT_MUTED, TEXT_SECONDARY, faded};
use kiln_look::sizes::{CONTROL, HEADER, ROW_TALL, gap, text};
use kiln_look::states::{DropEdge, drop_line, focus_ring};
use kiln_look::{Icon, State};
use kiln_window::{Level, Requests};
use kiln_work::pointer::Pointer;
use std::collections::HashMap;

/// How wide the drop-down for the kind is; the search has the rest of the row.
const KIND: f32 = 112.0;
/// The field for a name.
const NAME: f32 = 200.0;
/// How many strokes are drawn in a frame, so that a long list never holds up Kiln.
const STROKES: usize = 4;
/// How faint the star is of a brush that is no favourite.
const FAINT: u8 = 90;

/// Which brushes are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Shows {
    #[default]
    All,
    Favourites,
    /// The user's own.
    Own,
    Pack(&'static str),
    Group(&'static str),
}

impl Shows {
    fn name(self) -> &'static str {
        match self {
            Shows::All => "All brushes",
            Shows::Favourites => "Favourites",
            Shows::Own => "Mine",
            Shows::Pack(id) => packs::name_of(id),
            Shows::Group(name) => name,
        }
    }
    fn has(self, brush: &Brush, stock: &Stock) -> bool {
        let is_kilns = || stock.own(&brush.id).is_none();
        match self {
            Shows::All => true,
            Shows::Favourites => stock.is_favourite(&brush.id),
            Shows::Own => !is_kilns(),
            Shows::Pack(id) => brush.pack == id && is_kilns(),
            Shows::Group(name) => brush.group == name && is_kilns(),
        }
    }
    /// All of them, with a line between each two lists.
    fn lists() -> [Vec<Shows>; 3] {
        [
            vec![Shows::All, Shows::Favourites, Shows::Own],
            PACKS.iter().map(|pack| Shows::Pack(pack.id)).collect(),
            GROUPS.iter().map(|group| Shows::Group(group)).collect(),
        ]
    }
}

/// Whether every word of a search is in what a brush says of itself.
fn matches(brush: &Brush, search: &str) -> bool {
    let all = [&brush.name, packs::name_of(&brush.pack), &brush.group, &brush.note].join(" ").to_lowercase();
    search.to_lowercase().split_whitespace().all(|word| all.contains(word))
}

/// The strokes that were drawn, by brush and size. One is drawn again when its brush changed.
type Strokes = HashMap<(String, [usize; 2]), (Brush, TextureHandle)>;

/// What the panel keeps from frame to frame.
#[derive(Default)]
pub(crate) struct BrushList {
    pub mode: ListMode,
    shows: Shows,
    search: String,
    /// What the list was made of, and its brushes.
    made: Option<(Shows, String, u64)>,
    brushes: Vec<Brush>,
    strokes: Strokes,
    /// The brush that the user is asked about before it goes, and the window that asks.
    deleting: Option<(ViewportId, String)>,
    /// The name in the field of "Save as a new brush".
    name: String,
}

/// What is asked in the panel.
enum Ask {
    Pick(String),
    Star(String, bool),
    Move(usize, usize),
    Copy(String),
    Save,
    /// Under this name, in place of the brush with this id when there is one.
    SaveAs(String, Option<String>),
    Reset,
    Delete(String),
    OpenFolder,
}

/// The brush that is being dragged, by its place in the list.
struct Dragged(usize);

impl Paint {
    pub(crate) fn brush_panel(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        let mut acts = vec![];
        let list = &mut self.brushes;
        let wanted = (list.shows, list.search.clone(), self.stock.version);
        // A new search is a new list, which is read from its top.
        let is_other = list.made.as_ref().is_some_and(|made| (made.0, &made.1) != (wanted.0, &wanted.1));
        if list.made.as_ref() != Some(&wanted) {
            let is_listed = |brush: &&Brush| match list.search.trim() {
                "" => list.shows.has(brush, &self.stock),
                search => matches(brush, search),
            };
            list.brushes = self.stock.all().into_iter().filter(is_listed).cloned().collect();
            list.made = Some(wanted);
        }
        self.head(ui, &mut acts);
        self.list(ui, is_other, &mut acts);
        for act in acts {
            self.brush_act(act, kiln);
        }
        self.ask_to_delete(ui.ctx(), kiln);
    }

    /// The file of a brush goes for every project, and undo does not bring it back.
    fn ask_to_delete(&mut self, ctx: &Context, kiln: &mut Requests) {
        let Some((window, id)) = self.brushes.deleting.take_if(|(window, _)| *window == ctx.viewport_id()) else { return };
        let Some(own) = self.stock.own(&id) else { return };
        let question = format!("{} goes for every project, and undo does not bring it back.", own.brush.name);
        let answer = dialog::confirm(ctx, "Delete brush", &question, Icon::Delete, "Delete");
        if answer.waiting() {
            self.brushes.deleting = Some((window, id));
        } else if answer == Answer::Main && self.stock.remove(&id, kiln) {
            self.kit.forget(&id);
        }
    }

    /// The search, the kind, the view, and what is done with the brush in use.
    fn head(&mut self, ui: &mut Ui, acts: &mut Vec<Ask>) {
        let (list, stock) = (&mut self.brushes, &self.stock);
        let row = vec2(ui.available_width(), HEADER);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = gap::S;
            ui.add_space(gap::S);
            Button::icon(Icon::Dots, "This brush")
                .tip("What can be done with the brush in use")
                .menu(ui, |ui| menu_of(ui, self.kit.own_brush(), stock, acts));
            let save =
                Button::icon(Icon::Save, "Save as a new brush").tip("Keeps the brush as it is now among your own, for every project");
            save.menu_that_stays(ui, |ui| save_form(ui, &mut list.name, stock, acts));
            view::mode_button(ui, &mut list.mode);
            let before = list.shows;
            DropDown::new("Kind of brush", list.shows.name()).width(KIND).show(ui, |ui| {
                let all = stock.all();
                for (place, shows) in Shows::lists().into_iter().enumerate() {
                    if place > 0 {
                        ui.separator();
                    }
                    for one in shows {
                        let count = all.iter().filter(|brush| one.has(brush, stock)).count();
                        Item::new(one.name()).note(count.to_string()).choose(ui, &mut list.shows, one);
                    }
                }
            });
            if list.shows != before {
                list.search.clear();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(gap::S);
                let field = Field::search(&mut list.search, "Search").id(Id::unique(("paint_brush_search", ui.ctx().viewport_id())));
                let about = "Finds brushes by name, pack, kind and what they are for. Drag brushes to put them in order";
                tip::titled(field.width(ui.available_width()).show(ui), "Search", about);
            });
        });
    }

    fn list(&mut self, ui: &mut Ui, from_top: bool, acts: &mut Vec<Ask>) {
        let (list, stock, ctx) = (&mut self.brushes, &self.stock, ui.ctx().clone());
        let is_search = !list.search.trim().is_empty();
        if list.brushes.is_empty() {
            let (title, about) = match (is_search, list.shows) {
                (true, _) => ("No brush found", "Try another word, or clear the search."),
                (_, Shows::Favourites) => ("No favourites yet", "Click the star of a brush to keep it here."),
                _ => ("No brushes here yet", "Save the brush in use with the button above."),
            };
            return empty_note(ui, Icon::Brush, title, about);
        }
        let in_use = (self.kit.tool() == Tool::Brush).then(|| self.kit.own_brush().id.clone());
        let mut scroll = ScrollArea::vertical().id_salt("paint_brushes").auto_shrink([false, false]);
        if from_top {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let mode = list.mode;
        let is_grid = mode == ListMode::Tiles;
        let mut left = STROKES;
        scroll.show(ui, |ui| {
            let room = ui.available_width();
            let Cells { cols, cell } = view::cells(mode, room, gap::M);
            // Rows touch, as in every list; tiles stand apart.
            ui.spacing_mut().item_spacing = if is_grid { Vec2::splat(gap::M) } else { Vec2::ZERO };
            if !is_search
                && DragAndDrop::has_payload_of_type::<Dragged>(&ctx)
                && let Some(at) = Pointer::of(&ctx).pos
            {
                scroll_at_ends(ui, at);
            }
            let mut last = Rect::NOTHING;
            for (row, brushes) in list.brushes.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    for (col, brush) in brushes.iter().enumerate() {
                        let place = row * cols + col;
                        let is_in_use = in_use.as_ref() == Some(&brush.id);
                        let resp = by_hand::area_chosen(ui, cell, Sense::click_and_drag(), &brush.name, is_in_use);
                        last = resp.rect;
                        if !ui.is_rect_visible(resp.rect) {
                            continue;
                        }
                        let stroke = mode.preview().and_then(|how| stroke_of(&mut list.strokes, &ctx, brush, how, &mut left));
                        let star = stock.is_favourite(&brush.id);
                        tile(ui, &resp, brush, stroke.as_ref(), (is_in_use, star), mode, acts);
                        menu::right_click(&resp, |ui| {
                            let words = if star { "Take out of the favourites" } else { "Add to the favourites" };
                            if Item::new(words).icon(Icon::Star).show(ui).clicked() {
                                acts.push(Ask::Star(brush.id.clone(), !star));
                            }
                            if Item::new("Copy to my brushes").icon(Icon::Duplicate).show(ui).clicked() {
                                acts.push(Ask::Copy(brush.id.clone()));
                            }
                            ui.separator();
                            let (last, why) = (list.brushes.len() - 1, "Clear the search first");
                            let up = Item::new("Move up").icon(Icon::Up).on_if(!is_search && place > 0);
                            if up.why_off(if is_search { why } else { "It is the first already" }).show(ui).clicked() {
                                acts.push(Ask::Move(place, place - 1));
                            }
                            let down = Item::new("Move down").icon(Icon::Down).on_if(!is_search && place < last);
                            if down.why_off(if is_search { why } else { "It is the last already" }).show(ui).clicked() {
                                acts.push(Ask::Move(place, place + 1));
                            }
                        });
                        if resp.drag_started() {
                            resp.dnd_set_drag_payload(Dragged(place));
                        }
                        if is_search {
                            continue;
                        }
                        if resp.dnd_hover_payload::<Dragged>().is_some_and(|dragged| dragged.0 != place) {
                            drop_line(ui.painter(), resp.rect, if is_grid { DropEdge::Left } else { DropEdge::Above });
                        }
                        if let Some(dragged) = resp.dnd_release_payload::<Dragged>() {
                            acts.push(Ask::Move(dragged.0, if dragged.0 < place { place - 1 } else { place }));
                        }
                    }
                });
            }
            if !is_search {
                // Under the last one: what is dropped there goes to the end.
                let (_, resp) = ui.allocate_exact_size(vec2(room, ROW_TALL), Sense::hover());
                if resp.dnd_hover_payload::<Dragged>().is_some() {
                    drop_line(ui.painter(), last, if is_grid { DropEdge::Right } else { DropEdge::Below });
                }
                if let Some(dragged) = resp.dnd_release_payload::<Dragged>() {
                    acts.push(Ask::Move(dragged.0, list.brushes.len() - 1));
                }
            }
        });
        if left == 0 {
            ctx.request_repaint();
        }
    }

    fn brush_act(&mut self, act: Ask, kiln: &mut Requests) {
        match act {
            Ask::Pick(id) => {
                let Some(brush) = self.stock.stored(&id).cloned() else { return };
                let was = self.stock.stored(&self.kit.own_brush().id).cloned();
                self.kit.pick(&brush, was.as_ref());
                self.take_tool(Tool::Brush);
                if Paints::of(&brush) == Paints::Filter {
                    kiln.say(Level::Info, "This brush needs the filters, which are not in this Kiln yet");
                }
            }
            Ask::Star(id, on) => self.stock.set_favourite(&id, on, kiln),
            Ask::Move(from, to) => {
                let shown: Vec<String> = self.brushes.brushes.iter().map(|brush| brush.id.clone()).collect();
                self.stock.move_to(&shown, from, to, kiln);
            }
            Ask::Copy(id) => {
                let Some(from) = self.kit.held(&id).or_else(|| self.stock.stored(&id)) else { return };
                let numbered = |n| if n == 1 { format!("{} copy", from.name) } else { format!("{} copy {n}", from.name) };
                let name = free_name(1, numbered, |name| self.stock.named(name).is_some());
                let copy = own_brush(from, None, name);
                if self.stock.save(&copy, kiln) {
                    kiln.say(Level::Done, format!("{} is among your brushes now", copy.name));
                    self.brush_act(Ask::Pick(copy.id), kiln);
                }
            }
            Ask::Save => {
                let brush = self.kit.own_brush().clone();
                if self.stock.save(&brush, kiln) {
                    self.kit.set_stored(brush);
                }
            }
            Ask::SaveAs(name, instead) => {
                let brush = own_brush(self.kit.own_brush(), instead, name);
                if self.stock.save(&brush, kiln) {
                    self.brushes.name.clear();
                    self.kit.set_stored(brush);
                    self.take_tool(Tool::Brush);
                }
            }
            Ask::Reset => {
                if let Some(stored) = self.stock.stored(&self.kit.own_brush().id).cloned() {
                    self.kit.set_stored(stored);
                }
            }
            Ask::Delete(id) => self.brushes.deleting = Some((self.ctx.viewport_id(), id)),
            Ask::OpenFolder => {
                let Some(folder) = &self.stock.folder else { return };
                // It is not there before the first brush is saved.
                let opened = std::fs::create_dir_all(folder).map_err(|why| why.to_string());
                if let Err(why) = opened.and_then(|()| opener::open(folder).map_err(|why| why.to_string())) {
                    kiln.say_more(Level::Error, "The folder with your brushes could not be opened", why);
                }
            }
        }
    }
}

/// What can be done with the brush in use now and then.
fn menu_of(ui: &mut Ui, brush: &Brush, stock: &Stock, acts: &mut Vec<Ask>) {
    let (own, stored) = (stock.own(&brush.id), stock.stored(&brush.id));
    let is_changed = stored.is_some_and(|stored| stored != brush);
    let is_whole = own.is_some_and(|own| own.wrongs.is_empty());
    let why = match own {
        None => "It is one of Kiln's: save it as a new brush",
        Some(_) if !is_whole => "Something in its file is damaged: save it as a new brush, so that nothing of the file gets lost",
        Some(_) => "Nothing was changed on it",
    };
    if Item::new("Save changes").icon(Icon::Save).on_if(is_whole && is_changed).why_off(why).show(ui).clicked() {
        acts.push(Ask::Save);
    }
    let reset = Item::new("Undo changes").icon(Icon::Reset).tip("The brush is again as it is stored");
    if reset.on_if(is_changed).why_off("Nothing was changed on it").show(ui).clicked() {
        acts.push(Ask::Reset);
    }
    if Item::new("Copy to my brushes").icon(Icon::Duplicate).show(ui).clicked() {
        acts.push(Ask::Copy(brush.id.clone()));
    }
    ui.separator();
    if Item::new("Open the folder of my brushes").icon(Icon::Open).show(ui).clicked() {
        acts.push(Ask::OpenFolder);
    }
    ui.separator();
    let Some(own) = own else {
        Item::new("Delete").icon(Icon::Delete).removes().on_if(false).why_off("Only your own brushes can be deleted").show(ui);
        return;
    };
    if Item::new(format!("Delete {}…", own.brush.name)).icon(Icon::Delete).removes().show(ui).clicked() {
        acts.push(Ask::Delete(own.brush.id.clone()));
    }
}

/// The name for a new brush. One that the user has already makes it a choice to replace that brush.
fn save_form(ui: &mut Ui, name: &mut String, stock: &Stock, acts: &mut Vec<Ask>) {
    ui.horizontal(|ui| {
        let field = Field::line(name, "Name of the brush").hint("My inker").width(NAME).show(ui);
        let instead = stock.named(name.trim()).map(|brush| brush.id.clone());
        let words = if instead.is_some() { "Replace" } else { "Save" };
        let about = if instead.is_some() { "You have a brush with this name: it goes. Another name keeps both" } else { "" };
        let is_damaged = instead.as_ref().and_then(|id| stock.own(id)).is_some_and(|own| !own.wrongs.is_empty());
        let why = if is_damaged {
            "Something in the file of that brush is damaged, and would be lost: take another name"
        } else {
            "Give it a name first"
        };
        let can_save = !name.trim().is_empty() && !is_damaged;
        let clicked = Button::main(words).tip(about).on_if(can_save).why_off(why).show(ui).clicked();
        if clicked || (can_save && instead.is_none() && keyboard::submitted(&field)) {
            acts.push(Ask::SaveAs(name.trim().into(), instead));
            ui.close();
        }
    });
}

/// The stroke of a brush, drawn now when `left` allows one more in this frame. Until then the one of before, or none.
fn stroke_of(
    strokes: &mut Strokes,
    ctx: &Context,
    brush: &Brush,
    (size, widest): ([usize; 2], f32),
    left: &mut usize,
) -> Option<TextureHandle> {
    let id = (brush.id.clone(), size);
    let known = strokes.get(&id);
    if *left == 0 || known.is_some_and(|(of, _)| of == brush) {
        return known.map(|(_, stroke)| stroke.clone());
    }
    *left -= 1;
    let [r, g, b, _] = TEXT.to_array();
    let picture = sample(brush, [r, g, b], size.map(|side| side as u32), widest, None);
    let pixels = picture.read(Area::whole(picture.size()));
    let stroke = kiln_work::picture::upload(ctx, "paint_brush_stroke", size, pixels.as_flattened(), TextureOptions::LINEAR);
    strokes.insert(id, (brush.clone(), stroke.clone()));
    Some(stroke)
}

/// A brush in the list: its stroke, its name and the star of a favourite.
fn tile(
    ui: &mut Ui,
    resp: &Response,
    brush: &Brush,
    stroke: Option<&TextureHandle>,
    (is_in_use, star): (bool, bool),
    mode: ListMode,
    acts: &mut Vec<Ask>,
) {
    let (rect, p) = (resp.rect, ui.painter());
    view::ground(p, mode, rect, State::of(resp, is_in_use));
    focus_ring(ui, resp);
    let at = view::parts(mode, rect);
    if let (Some(well), Some(stroke)) = (at.preview, stroke) {
        view::show_preview(p, well, stroke);
    }
    let star_at = Rect::from_center_size(at.trailing, Vec2::splat(CONTROL));
    let mut end = star_at.left() - gap::M;
    if mode == ListMode::Names {
        // Packs have brushes with the same name, so a list of names says which pack where there is room for both.
        let small = one_line(p, packs::name_of(&brush.pack), FontId::proportional(text::SMALL), TEXT_MUTED, f32::INFINITY);
        let left = end - small.size().x;
        if at.name_at.x + width(p, &brush.name, FontId::proportional(text::BODY)) + gap::M <= left {
            p.galley(egui::pos2(left, at.name_at.y - small.size().y / 2.0), small, TEXT_MUTED);
            end = left - gap::M;
        }
    }
    let name = one_line(p, &brush.name, FontId::proportional(text::BODY), TEXT, end - at.name_at.x);
    p.galley(at.name_at - vec2(0.0, name.size().y / 2.0), name, TEXT);

    let says = if star { "Favourite" } else { "Add to the favourites" };
    let button = by_hand::at(ui, star_at, resp.id.with("star"), Sense::click(), says);
    let ink = match (star, button.hovered()) {
        (true, _) => ACCENT,
        (_, true) => TEXT_SECONDARY,
        _ => faded(TEXT_MUTED, FAINT),
    };
    Icon::Star.draw(ui.painter(), at.trailing, ink);
    focus_ring(ui, &button);
    if button.clicked() {
        acts.push(Ask::Star(brush.id.clone(), !star));
    } else if resp.clicked() {
        acts.push(Ask::Pick(brush.id.clone()));
    }
    let size = format!("{} px", brush.num(key::SIZE).round());
    let about =
        [packs::name_of(&brush.pack), &brush.group, &size, &brush.note].into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>();
    resp.clone().on_hover_ui(|ui| tip::card(ui, &brush.name, "", &about.join(" · "), ""));
}
