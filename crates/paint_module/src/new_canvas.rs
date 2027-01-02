//! The window that asks for a new drawing or a new canvas: its name, its size in pixels or on paper, and what it is filled with.
use crate::size::{Group, Kept, LEAST_SIDE, MOST_DPI, MOST_SIDE, RESOLUTIONS, Size, Stands, Unit};
use egui::{Color32, Context, Painter, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use kiln_base::chance::speck;
use kiln_base::text::size_text;
use kiln_controls::choice::{self, Choice};
use kiln_controls::colour::{self, SWATCH_ROUND, opaque, swatch};
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::list::row::Row;
use kiln_controls::{Button, Field, Number, Property, by_hand, keyboard, section, tip};
use kiln_layers::{Kind, Layer, Layers, Pixels};
use kiln_look::colours::{DANGER, SEPARATOR, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BORDER, ICON_BUTTON, SELECTED_EDGE, gap, text};
use kiln_look::{Icon, states};
use kiln_settings::folders::Folders;
use kiln_settings::kept;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The widths of the list of sizes and of the rest, and the height of the list.
const LIST: f32 = 230.0;
const REST: f32 = 440.0;
const TALL: f32 = 340.0;
/// The room of the size in a row of the list.
const SIZES: f32 = 118.0;
/// The numbers line up. Wide enough for "4800 px/in".
const NUMBER: f32 = 110.0;
/// The sides of the small picture of the canvas, and of a colour to pick.
const PICTURE: f32 = 64.0;
const SWATCH: f32 = 24.0;

const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];

/// The file in `settings/` with what the window remembers.
const FILE: &str = "paint_sizes.json";

/// What a new canvas is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    Nothing,
    Colour([u8; 3]),
    /// Grey with fine noise, to begin a texture.
    Noise,
}

/// What the window remembers for all projects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered {
    pub kept: Vec<Kept>,
    /// What was chosen last.
    last: Option<Size>,
    linear: bool,
    fill: Option<Fill>,
}

/// What was asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// In pixels.
    pub size: [u32; 2],
    pub dpi: u32,
    /// Its colours are numbers and not colours to look at.
    pub linear: bool,
    pub fill: Fill,
}

impl Default for Wanted {
    fn default() -> Wanted {
        let size = Size::default();
        Wanted { size: size.pixels(), dpi: size.dpi, linear: false, fill: Fill::Colour(WHITE) }
    }
}

impl Wanted {
    /// The layers of the canvas: what it is filled with, and an empty one above it, so that nobody draws in the background by
    /// mistake.
    pub fn layers(&self) -> Layers {
        let top = Layer::new("Layer 1", Kind::Paint(Pixels::new(self.size)));
        let below = match self.fill {
            Fill::Nothing => None,
            Fill::Colour(colour) => Some(Pixels::filled(self.size, opaque(colour))),
            Fill::Noise => Some(noise(self.size)),
        };
        let below = below.map(|pixels| Layer::new("Background", Kind::Paint(pixels)));
        Layers::new(self.size, Default::default(), below.into_iter().chain([top]).collect()).expect("the layers have its size")
    }
}

/// How far the noise goes from the grey in the middle, in both directions together.
const NOISE: f32 = 38.0;

fn noise(size: [u32; 2]) -> Pixels {
    const SEED: u32 = 7;
    let rows = (0..size[1] as i32).flat_map(|y| (0..size[0] as i32).map(move |x| (x, y)));
    let grey = |(x, y)| (128.0 + (speck(x, y, SEED) - 0.5) * NOISE).round() as u8;
    let rows: Vec<[u8; 4]> = rows.map(|at| opaque([grey(at); 3])).collect();
    Pixels::from_rows(size, &rows).expect("there are as many as it has")
}

/// What the user did with the window.
#[derive(Debug, PartialEq)]
pub enum Asked {
    Nothing,
    Cancel,
    /// Make it, with this name.
    Make(String, Wanted),
}

/// The open window.
pub struct NewCanvas {
    /// For a drawing of its own, and not for one more canvas.
    is_drawing: bool,
    name: String,
    size: Size,
    linear: bool,
    fill: Fill,
    /// The colour that was picked beside the others.
    other: [u8; 3],
    group: Group,
    /// The ready-made size that was clicked last: two of them can be the same.
    clicked: Option<&'static str>,
    /// The name for a size to keep.
    keeps: String,
    remembered: Remembered,
    /// None when Kiln has no folder for it: then nothing is remembered.
    file: Option<PathBuf>,
    /// The size that was forgotten last, and where it was.
    forgotten: Option<(usize, Kept)>,
    trouble: String,
}

impl NewCanvas {
    /// Opens the window with what was chosen last. `name` is what the canvas is called when the user says nothing else.
    pub fn new(is_drawing: bool, name: &str, folders: Option<&Folders>) -> NewCanvas {
        let file = folders.map(|folders| folders.settings.join(FILE));
        let (remembered, trouble) = match file.as_deref().map(kept::load::<Remembered>) {
            Some(Ok(read)) => {
                let damaged = read.damaged.map(|old| format!("The sizes that you kept cannot be read. The old file is {}", old.display()));
                (read.value, damaged.unwrap_or_default())
            }
            Some(Err(e)) => (Remembered::default(), format!("The sizes that you kept cannot be read: {e}")),
            None => Default::default(),
        };
        let size = remembered.last.unwrap_or_default();
        let fill = remembered.fill.unwrap_or(Fill::Colour(WHITE));
        NewCanvas {
            is_drawing,
            name: name.into(),
            size,
            linear: remembered.linear,
            fill,
            other: if let Fill::Colour(colour) = fill { colour } else { WHITE },
            group: Group::with(&size),
            clicked: None,
            keeps: String::new(),
            remembered,
            file,
            forgotten: None,
            trouble,
        }
    }

    /// Draws the window. `colours` are the two that the user paints with.
    pub fn show(&mut self, ctx: &Context, colours: [[u8; 3]; 2]) -> Asked {
        let what = if self.is_drawing { "drawing" } else { "canvas" };
        let dialog = Dialog::new(format!("New {what}")).id("paint_new_canvas").main(format!("Create {what}")).icon(Icon::Plus);
        let answer = dialog.width(LIST + REST + gap::XL).show(ctx, |ui, buttons| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap::XL;
                column(ui, LIST, |ui| self.list(ui));
                column(ui, REST, |ui| self.rest(ui, colours));
            });
            buttons.off_when(!self.size.is_possible(), possible());
            if !self.trouble.is_empty() {
                buttons.error(self.trouble.clone());
            }
        });
        match answer {
            Answer::Waiting => Asked::Nothing,
            Answer::Main => {
                let (size, linear, fill) = (self.size, self.linear, self.fill);
                // The canvas is made also when this cannot be remembered.
                self.remember(|all| (all.last, all.linear, all.fill) = (Some(size), linear, Some(fill)));
                Asked::Make(self.name.trim().into(), Wanted { size: size.pixels(), dpi: size.dpi, linear, fill })
            }
            _ => Asked::Cancel,
        }
    }

    /// Changes what is remembered, in its file too.
    fn remember(&mut self, change: impl Fn(&mut Remembered)) {
        change(&mut self.remembered);
        if let Some(Err(e)) = self.file.as_deref().map(|file| kept::change(file, |all| change(all))) {
            self.trouble = format!("Kiln cannot keep your sizes: {e}");
        }
    }

    fn list(&mut self, ui: &mut Ui) {
        choice::even_row(ui, &mut self.group, &Group::ALL.map(|(group, name, tip)| Choice::new(group, name).tip(tip)));
        let scroll = ScrollArea::vertical().id_salt(("sizes", self.group as u8)).auto_shrink(false).max_height(TALL);
        scroll.min_scrolled_height(TALL).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = gap::XS;
            self.kept(ui);
            // The one that was clicked counts as long as it is the size. Else every one that is the same does.
            let is_now = |size: &Size| (size.width, size.height, size.unit) == (self.size.width, self.size.height, self.size.unit);
            let sizes = self.group.sizes().iter().map(|ready| (ready, ready.size(&self.size)));
            let clicked = self.clicked.filter(|name| sizes.clone().any(|(ready, size)| ready.name == *name && is_now(&size)));
            let is_kept = self.clicked.is_none() && self.remembered.kept.iter().any(|kept| kept.size == self.size);
            let mut picked = None;
            for (ready, size) in sizes {
                let is_picked = !is_kept && is_now(&size) && clicked.is_none_or(|name| name == ready.name);
                if size_row(ui, ready.name, &size, is_picked).clicked() {
                    picked = Some((ready.name, size));
                }
            }
            if let Some((name, size)) = picked {
                (self.size, self.clicked, self.forgotten) = (size, Some(name), None);
            }
        });
    }

    /// The sizes that the user keeps.
    fn kept(&mut self, ui: &mut Ui) {
        if self.remembered.kept.is_empty() && self.forgotten.is_none() {
            return;
        }
        section::title(ui, "Yours");
        let (mut picked, mut forget) = (None, None);
        for (n, Kept { name, size }) in self.remembered.kept.iter().enumerate() {
            ui.push_id(n, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap::XS;
                    let room = ui.available_width() - ICON_BUTTON - gap::XS;
                    let hit = ui.scope(|ui| {
                        ui.set_width(room);
                        size_row(ui, name, size, self.clicked.is_none() && *size == self.size)
                    });
                    if hit.inner.clicked() {
                        picked = Some(*size);
                    }
                    if Button::icon(Icon::Delete, format!("Forget the size {name}")).small().show(ui).clicked() {
                        forget = Some(n);
                    }
                })
            });
        }
        if let Some(size) = picked {
            (self.size, self.clicked, self.forgotten) = (size, None, None);
        }
        if let Some(n) = forget {
            let gone = self.remembered.kept[n].clone();
            self.remember(|all| all.kept.retain(|kept| kept.name != gone.name));
            self.forgotten = Some((n, gone));
        }
        if let Some((n, gone)) = self.forgotten.clone() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} is forgotten", gone.name)).size(text::SMALL).color(TEXT_MUTED));
                if Button::quiet("Undo").tip("Keeps this size again").show(ui).clicked() {
                    self.forgotten = None;
                    self.remember(|all| all.kept.insert(n.min(all.kept.len()), gone.clone()));
                }
            });
        }
        ui.separator();
    }

    fn rest(&mut self, ui: &mut Ui, colours: [[u8; 3]; 2]) {
        ui.spacing_mut().item_spacing.y = gap::M;
        let hint = if self.is_drawing { "New drawing" } else { "Canvas" };
        Property::new("Name").show(ui, |ui| Field::line(&mut self.name, "Name").hint(hint).width(f32::INFINITY).show(ui));
        Property::new("Unit").show(ui, |ui| {
            let mut unit = self.size.unit;
            if choice::row(ui, &mut unit, &Unit::ALL.map(|(unit, short, long)| Choice::new(unit, short).tip(long))) {
                self.size = self.size.in_unit(unit);
            }
        });
        let unit = self.size.unit;
        let (speed, after) = (if unit == Unit::Px { 1.0 } else { 0.1 }, format!(" {}", unit.short()));
        let least = 10_f32.powi(-(unit.decimals() as i32));
        for (side, name) in [(&mut self.size.width, "Width"), (&mut self.size.height, "Height")] {
            let number = Number::new(side, name).range(least..=100_000.0).speed(speed).decimals(unit.decimals()).unit(&after);
            Property::new(name).show(ui, |ui| number.size(vec2(NUMBER, 0.0)).show(ui));
        }
        Property::new("Orientation").show(ui, |ui| self.stands(ui));
        Property::new("Resolution").tip("How many pixels an inch has in print. Sizes in mm, cm and in depend on it").show(ui, |ui| {
            let number = Number::new(&mut self.size.dpi, "Resolution").range(1..=MOST_DPI).unit(" px/in");
            number.size(vec2(NUMBER, 0.0)).show(ui);
            let names = RESOLUTIONS.map(|dpi| dpi.to_string());
            let list: Vec<Choice<u32>> = RESOLUTIONS.iter().zip(&names).map(|(dpi, name)| Choice::new(*dpi, name)).collect();
            choice::row(ui, &mut self.size.dpi, &list);
        });
        Property::new("Colour space").show(ui, |ui| {
            let list = [
                Choice::new(false, "sRGB colour").tip("Pictures that people look at: colour maps, sprites, UI"),
                Choice::new(true, "Linear data").tip("Numbers that are kept as colours: normal maps, masks, roughness"),
            ];
            choice::row(ui, &mut self.linear, &list);
        });
        Property::new("Fill").show(ui, |ui| self.fills(ui, colours));
        ui.add_space(gap::S);
        self.outcome(ui, colours);
        ui.add_space(gap::S);
        self.keep(ui);
    }

    fn stands(&mut self, ui: &mut Ui) {
        let now = self.size.stands();
        tip::group_on_if(ui, now.is_some(), "A square is the same both ways", |ui| {
            let mut stands = now;
            let list = [
                Choice::new(Some(Stands::Portrait), "Portrait").with_icon(Icon::Portrait).tip("Taller than wide"),
                Choice::new(Some(Stands::Landscape), "Landscape").with_icon(Icon::Landscape).tip("Wider than tall"),
            ];
            if choice::row(ui, &mut stands, &list) {
                self.size = self.size.turned();
            }
        });
    }

    fn fills(&mut self, ui: &mut Ui, colours: [[u8; 3]; 2]) {
        ui.spacing_mut().item_spacing.x = gap::XS;
        for (fill, name) in fills(colours) {
            let hit = by_hand::area_chosen(ui, Vec2::splat(SWATCH), Sense::click(), name, self.fill == fill);
            // The edge has room of its own, so that it shows beside every colour.
            draw_fill(ui.painter(), hit.rect.shrink(SELECTED_EDGE + BORDER), fill);
            if self.fill == fill || hit.hovered() {
                let edge = Stroke::new(if self.fill == fill { SELECTED_EDGE } else { BORDER }, TEXT);
                ui.painter().rect_stroke(hit.rect, SWATCH_ROUND, edge, StrokeKind::Inside);
            }
            states::focus_ring(ui, &hit);
            if hit.clicked() {
                self.fill = fill;
            }
            tip::titled(hit, name, "");
        }
        let is_own = matches!(self.fill, Fill::Colour(_)) && !fills(colours).iter().any(|(fill, _)| *fill == self.fill);
        if colour::other(ui, &mut self.other, "Another colour", is_own).changed() {
            self.fill = Fill::Colour(self.other);
        }
    }

    /// The canvas as it will be: its shape and its fill, and what it needs.
    fn outcome(&self, ui: &mut Ui, colours: [[u8; 3]; 2]) {
        let [w, h] = self.size.pixels();
        ui.horizontal(|ui| {
            let (room, _) = ui.allocate_exact_size(Vec2::splat(PICTURE), Sense::hover());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = gap::XS;
                if self.size.is_possible() {
                    let shape = vec2(w as f32, h as f32);
                    let side = (shape * (PICTURE / shape.max_elem())).max(Vec2::splat(2.0));
                    let at = Rect::from_center_size(room.center(), side);
                    draw_fill(ui.painter(), at, self.fill);
                    ui.painter().rect_stroke(at, 0.0, Stroke::new(BORDER, SEPARATOR), StrokeKind::Outside);
                    let fill = fills(colours).into_iter().find(|(fill, _)| *fill == self.fill).map_or("Picked colour", |(_, name)| name);
                    let bytes = size_text(u64::from(w) * u64::from(h) * 4);
                    ui.label(RichText::new(format!("{w} × {h} px")).color(TEXT));
                    ui.label(RichText::new(format!("{fill}, at most {bytes} for each layer")).color(TEXT_SECONDARY));
                } else {
                    ui.label(RichText::new(format!("{w} × {h} px")).color(DANGER));
                    ui.label(RichText::new(possible()).color(DANGER));
                }
            });
        });
    }

    /// Keeps the size that is there under a name.
    fn keep(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let room = ui.available_width() - kiln_controls::button::width(ui, "Keep size") - ui.spacing().item_spacing.x;
            let field = Field::line(&mut self.keeps, "Name of the size").hint("Sprite sheet").width(room).show(ui);
            let name = self.keeps.trim().to_string();
            let why = if name.is_empty() { "Name the size first".into() } else { possible() };
            let can = !name.is_empty() && self.size.is_possible();
            // Always asked, so that Enter in this field never makes the canvas.
            let is_entered = keyboard::submitted_here(&field);
            let button = Button::new("Keep size").tip("Puts it in the list, for every project").on_if(can).why_off(&why);
            if button.show(ui).clicked() || (is_entered && can) {
                let kept = Kept { name, size: self.size };
                self.remember(|all| {
                    all.kept.retain(|other| other.name != kept.name);
                    all.kept.push(kept.clone());
                });
                self.keeps.clear();
            }
        });
    }
}

/// What a size has to be.
fn possible() -> String {
    format!("Each side has to have {LEAST_SIDE} to {MOST_SIDE} pixels")
}

/// A part of the window with a width of its own.
fn column(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.set_width(width);
        // The lines of headings go to the edge of what can be drawn on.
        let clip = ui.clip_rect();
        ui.set_clip_rect(clip.with_min_x(clip.left().max(ui.max_rect().left())).with_max_x(clip.right().min(ui.max_rect().left() + width)));
        add(ui);
    });
}

/// A row with a size. One that is not possible is off, and says why.
fn size_row(ui: &mut Ui, name: &str, size: &Size, is_picked: bool) -> Response {
    let ([w, h], words) = (size.pixels(), size.text());
    // One that is named by its pixels needs no second text.
    let shown = if words == name { "" } else { &words };
    let can = size.is_possible();
    let inner = ui.add_enabled_ui(can, |ui| {
        let row = Row::new(ui.scope_id().with(name), name).selected(is_picked);
        let row = if shown.is_empty() { row } else { row.column(shown, SIZES, "") };
        row.show(ui, |_, _| ()).row
    });
    let hit = inner.inner;
    if !can {
        hit.clone().on_disabled_hover_text(format!("{w} × {h} px is more than {MOST_SIDE} a side"));
    } else if size.unit != Unit::Px {
        tip::titled(hit.clone(), name, &format!("{words}, {w} × {h} px"));
    }
    hit
}

/// The fills that are one click away, with their names.
fn fills([first, second]: [[u8; 3]; 2]) -> [(Fill, &'static str); 6] {
    [
        (Fill::Nothing, "Transparent"),
        (Fill::Colour(WHITE), "White"),
        (Fill::Colour(BLACK), "Black"),
        (Fill::Colour(first), "Brush colour"),
        (Fill::Colour(second), "Second colour"),
        (Fill::Noise, "Grey noise"),
    ]
}

fn draw_fill(p: &Painter, at: Rect, fill: Fill) {
    match fill {
        Fill::Nothing => swatch(p, at, Some([0; 4])),
        Fill::Colour(colour) => swatch(p, at, Some(opaque(colour))),
        Fill::Noise => {
            // A few large specks stand for it.
            const SPECKS: i32 = 5;
            let side = at.size() / SPECKS as f32;
            for (x, y) in (0..SPECKS).flat_map(|y| (0..SPECKS).map(move |x| (x, y))) {
                let grey = 64.0 + speck(x, y, 1) * 128.0;
                let speck = Rect::from_min_size(at.min + vec2(x as f32, y as f32) * side, side);
                p.rect_filled(speck, 0.0, Color32::from_gray(grey as u8)); // not a role: it is a picture of noise
            }
        }
    }
}
