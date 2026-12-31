//! Paint's New canvas window (QA-0005): the size in pixels or print units, ready-made sizes (game, print, screen, old hardware),
//! sizes the user saved, print resolution, colour space and what the texture starts filled with.

use crate::gfx::retro;
use crate::modules::PictureTags;
use crate::theme;
use crate::ui::dialog::{Answer, Dialog, keys};
use egui::{AtomExt as _, Color32, Rect, vec2};
use serde::{Deserialize, Serialize};

/// The largest side a texture may have: fits A3 at 300 px/in, and the usual GPU texture limit.
pub const MAX_SIDE: i32 = 8192;
/// The smallest side a texture may have.
pub const MIN_SIDE: i32 = 8;
const MM_PER_INCH: f32 = 25.4;
const CM_PER_INCH: f32 = 2.54;
/// The size offered the first time, before any texture was made.
const FIRST_SIDE: f32 = 1024.0;
/// Resolutions offered as one-click choices, in pixels per inch.
const DPI_CHOICES: [u32; 4] = [72, 150, 300, 600];
/// The resolution a print size switches to when the current one is screen-only.
const PRINT_DPI: u32 = 300;
const LEFT_W: f32 = 230.0;
const RIGHT_W: f32 = 380.0;
/// The two columns with room for the gaps between them; without it the window scrolled sideways.
const WINDOW_W: f32 = LEFT_W + RIGHT_W + theme::SPACE_L * 3.0;
const LIST_H: f32 = 340.0;
/// Width of the Width, Height and Resolution fields, the same so they line up. Wider than `size::NUMBER_W`, which
/// is too narrow for "4800 px/in".
const FIELD_W: f32 = 110.0;
/// The box the canvas preview is fitted into.
const PREVIEW: f32 = 64.0;
const SWATCH: f32 = 26.0;
/// The paper colour a new canvas starts with (a white page; Transparent is one click away).
const PAPER: [u8; 3] = [255, 255, 255];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Unit {
    Px,
    Mm,
    Cm,
    In,
}
impl Unit {
    pub const ALL: [Unit; 4] = [Unit::Px, Unit::Mm, Unit::Cm, Unit::In];
    pub fn short(self) -> &'static str {
        match self {
            Unit::Px => "px",
            Unit::Mm => "mm",
            Unit::Cm => "cm",
            Unit::In => "in",
        }
    }
    fn long(self) -> &'static str {
        match self {
            Unit::Px => "Pixels",
            Unit::Mm => "Millimetres",
            Unit::Cm => "Centimetres",
            Unit::In => "Inches",
        }
    }
    /// How many pixels one of this unit makes at `dpi` pixels per inch.
    pub fn px_per(self, dpi: u32) -> f32 {
        let dpi = dpi.max(1) as f32;
        match self {
            Unit::Px => 1.0,
            Unit::In => dpi,
            Unit::Mm => dpi / MM_PER_INCH,
            Unit::Cm => dpi / CM_PER_INCH,
        }
    }
    fn decimals(self) -> usize {
        match self {
            Unit::Px => 0,
            Unit::Mm => 1,
            Unit::Cm | Unit::In => 2,
        }
    }
}

/// A size as the user typed it: in a unit, at a resolution.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Size {
    pub w: f32,
    pub h: f32,
    pub unit: Unit,
    pub dpi: u32,
}
impl Default for Size {
    fn default() -> Self {
        Self { w: FIRST_SIDE, h: FIRST_SIDE, unit: Unit::Px, dpi: PictureTags::SCREEN_DPI }
    }
}
impl Size {
    /// Width and height in whole pixels.
    pub fn px(&self) -> (i32, i32) {
        let k = self.unit.px_per(self.dpi);
        ((self.w * k).round() as i32, (self.h * k).round() as i32)
    }
    /// The same pixel size, shown in another unit.
    pub fn in_unit(&self, unit: Unit) -> Size {
        let k = self.unit.px_per(self.dpi) / unit.px_per(self.dpi);
        Size { w: self.w * k, h: self.h * k, unit, dpi: self.dpi }
    }
    /// Whether each side is between MIN_SIDE and `max` pixels.
    pub fn fits_within(&self, max: i32) -> bool {
        let (w, h) = self.px();
        (MIN_SIDE..=max).contains(&w) && (MIN_SIDE..=max).contains(&h)
    }
    pub fn orientation(&self) -> Orientation {
        Orientation::of(self.w, self.h)
    }
    /// The same size turned a quarter: width and height swapped.
    pub fn turned(&self) -> Size {
        Size { w: self.h, h: self.w, ..*self }
    }
    /// "210 × 297 mm".
    pub fn text(&self) -> String {
        let d = self.unit.decimals();
        format!("{:.d$} × {:.d$} {}", self.w, self.h, self.unit.short())
    }
}

/// Which way a canvas stands, shown by the Orientation toggles that turn it (QA-0050).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orientation {
    Portrait,
    Landscape,
    Square,
}
impl Orientation {
    pub fn of(w: f32, h: f32) -> Self {
        if h > w {
            Orientation::Portrait
        } else if w > h {
            Orientation::Landscape
        } else {
            Orientation::Square
        }
    }
    /// The page icon (theme glyph) drawn for it.
    pub fn glyph(self) -> &'static str {
        match self {
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
            Orientation::Square => "box",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Orientation::Portrait => "Portrait",
            Orientation::Landscape => "Landscape",
            Orientation::Square => "Square",
        }
    }
}

/// What a new texture starts as.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Fill {
    Clear,
    Colour([u8; 3]),
    Noise,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SavedSize {
    pub name: String,
    pub size: Size,
}

/// What the window remembers between uses, Kiln-wide: the user's saved sizes and the last choices made.
#[derive(Default, Serialize, Deserialize)]
pub struct Memory {
    #[serde(default)]
    pub saved: Vec<SavedSize>,
    #[serde(default)]
    pub last: Option<Size>,
    #[serde(default)]
    pub linear: bool,
    #[serde(default)]
    pub fill: Option<Fill>,
}

// Test runs get no data folder, so they never read or change the user's saved sizes.
fn memory_file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("paint_new_texture.json"))
}
pub fn load_memory() -> Memory {
    memory_file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save_memory(m: &Memory) -> anyhow::Result<()> {
    use anyhow::Context;
    let Some(path) = memory_file() else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(m).context("writing the saved texture sizes as JSON")?;
    crate::util::files::save_file(&path, bytes).with_context(|| format!("saving {}", path.display()))
}

pub struct Preset {
    pub name: &'static str,
    pub w: f32,
    pub h: f32,
    pub unit: Unit,
}
const fn px(name: &'static str, w: f32, h: f32) -> Preset {
    Preset { name, w, h, unit: Unit::Px }
}
const fn mm(name: &'static str, w: f32, h: f32) -> Preset {
    Preset { name, w, h, unit: Unit::Mm }
}
pub const GAME: [Preset; 8] = [
    px("64 × 64 px", 64.0, 64.0),
    px("128 × 128 px", 128.0, 128.0),
    px("256 × 256 px", 256.0, 256.0),
    px("512 × 512 px", 512.0, 512.0),
    px("1024 × 1024 px", 1024.0, 1024.0),
    px("2048 × 2048 px", 2048.0, 2048.0),
    px("4096 × 4096 px", 4096.0, 4096.0),
    px("8192 × 8192 px", 8192.0, 8192.0),
];
pub const PRINT: [Preset; 8] = [
    mm("A3", 297.0, 420.0),
    mm("A4", 210.0, 297.0),
    mm("A5", 148.0, 210.0),
    mm("A6", 105.0, 148.0),
    mm("B5", 176.0, 250.0),
    mm("US Letter", 215.9, 279.4),
    mm("US Legal", 215.9, 355.6),
    mm("Postcard", 100.0, 148.0),
];
pub const SCREEN: [Preset; 6] = [
    px("Kiln background", crate::wallpaper::SIZE[0] as f32, crate::wallpaper::SIZE[1] as f32),
    px("HD", 1280.0, 720.0),
    px("Full HD", 1920.0, 1080.0),
    px("QHD", 2560.0, 1440.0),
    px("4K", 3840.0, 2160.0),
    px("Phone, upright", 1080.0, 1920.0),
];
/// The kinds of ready-made size, one list each, so every kind is one click away.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Game,
    Print,
    Screen,
    Retro,
}
impl Group {
    pub const ALL: [Group; 4] = [Group::Game, Group::Print, Group::Screen, Group::Retro];
    pub fn presets(self) -> &'static [Preset] {
        match self {
            Group::Game => &GAME,
            Group::Print => &PRINT,
            Group::Screen => &SCREEN,
            Group::Retro => &HARDWARE,
        }
    }
    /// The first list that holds `size`, so the window opens on the row it has picked.
    pub fn holding(size: Size) -> Group {
        let holds = |g: &Group| g.presets().iter().any(|p| p.picked(size.dpi, size.orientation()) == size);
        Group::ALL.into_iter().find(holds).unwrap_or(Group::Game)
    }
}

/// The screens of the machines a canvas can be locked to.
pub const HARDWARE: [Preset; retro::MACHINES.len()] = {
    let mut sizes = [const { px("", 1.0, 1.0) }; retro::MACHINES.len()];
    let mut i = 0;
    while i < sizes.len() {
        let machine = &retro::MACHINES[i];
        sizes[i] = px(machine.name, machine.screen.0 as f32, machine.screen.1 as f32);
        i += 1;
    }
    sizes
};
impl Preset {
    /// The preset at the form's resolution; print sizes move a screen resolution up to a print one.
    pub fn size(&self, dpi: u32) -> Size {
        let dpi = if self.unit != Unit::Px && dpi < PRINT_DPI / 2 { PRINT_DPI } else { dpi };
        Size { w: self.w, h: self.h, unit: self.unit, dpi }
    }
    /// The size picking this preset gives when the form stands `now`: paper keeps a landscape form landscape, other
    /// sizes (screens, the phone) stand the way they are named.
    pub fn picked(&self, dpi: u32, now: Orientation) -> Size {
        let size = self.size(dpi);
        if self.unit != Unit::Px && now == Orientation::Landscape && size.orientation() == Orientation::Portrait {
            size.turned()
        } else {
            size
        }
    }
}

pub struct Form {
    pub name: String,
    pub size: Size,
    pub linear: bool,
    pub fill: Fill,
    custom: [u8; 3],
    save_as: String,
    memory: Memory,
    error: Option<String>,
    /// The largest side allowed here: MAX_SIDE, or less when the graphics card cannot hold that.
    max_side: i32,
    /// The saved size forgotten last and where it was, so Undo can bring it back.
    forgotten: Option<(usize, SavedSize)>,
    /// The ready-made size clicked last, so only its row is highlighted when two have the same size.
    preset: Option<&'static str>,
    /// The list of ready-made sizes on show.
    group: Group,
}

pub struct Made {
    pub name: String,
    pub w: i32,
    pub h: i32,
    pub tags: PictureTags,
    pub fill: Fill,
}

pub enum Outcome {
    Open,
    Cancel,
    Create(Made),
}

impl Form {
    /// Starts from the last size and choices used, or 1024 × 1024 px the first time.
    pub fn new(name: String, memory: Memory) -> Self {
        let fill = memory.fill.unwrap_or(Fill::Colour(PAPER));
        let custom = if let Fill::Colour(c) = fill { c } else { PAPER };
        let size = memory.last.unwrap_or_default();
        Self {
            name,
            group: Group::holding(size),
            size,
            linear: memory.linear,
            fill,
            custom,
            save_as: String::new(),
            memory,
            error: None,
            max_side: MAX_SIDE,
            forgotten: None,
            preset: None,
        }
    }

    /// Draws the window; `brush` is the brush colour and `second` the second colour, offered as fills; `gpu_max` is the
    /// largest texture side the graphics card takes.
    pub fn window(&mut self, ctx: &egui::Context, brush: [u8; 3], second: [u8; 3], gpu_max: u32) -> Outcome {
        self.max_side = MAX_SIDE.min(gpu_max.min(i32::MAX as u32) as i32);
        let form = Dialog::new("New canvas").main("Create canvas").icon("plus").width(WINDOW_W);
        let answer = form.show(ctx, |ui, buttons| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(LEFT_W);
                    column_clip(ui, LEFT_W);
                    self.presets(ui);
                });
                ui.add_space(theme::SPACE_L);
                ui.vertical(|ui| {
                    ui.set_width(RIGHT_W);
                    column_clip(ui, RIGHT_W);
                    self.details(ui, brush, second);
                });
            });
            buttons.off_when(!self.size.fits_within(self.max_side), "The size is out of range");
            if let Some(e) = &self.error {
                buttons.error(e.clone());
            }
        });
        match answer {
            Answer::Waiting => Outcome::Open,
            Answer::Main => Outcome::Create(self.made()),
            _ => Outcome::Cancel,
        }
    }

    fn presets(&mut self, ui: &mut egui::Ui) {
        theme::segmented(
            ui,
            &mut self.group,
            &[
                (Group::Game, "Game", "Square texture sizes"),
                (Group::Print, "Print", "Paper sizes"),
                (Group::Screen, "Screen", "Monitor and phone sizes"),
                (Group::Retro, "Retro", "The screens of old hardware"),
            ],
        );
        ui.add_space(theme::SPACE_S);
        // Each list scrolls from its own top.
        egui::ScrollArea::vertical()
            .id_salt(("paint_new_presets", self.group as u8))
            .min_scrolled_height(LIST_H)
            .max_height(LIST_H)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = theme::beside_scrollbar(ui, LEFT_W, 0.0);
                let saved_w = row_w - theme::size::ICON_BUTTON - ui.spacing().item_spacing.x;
                if !self.memory.saved.is_empty() {
                    theme::section(ui, "Saved");
                    let mut forget = None;
                    for (i, s) in self.memory.saved.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if preset_row(ui, &s.name, s.size, self.size == s.size, saved_w, self.max_side) {
                                self.size = s.size;
                                self.forgotten = None;
                            }
                            if theme::icon_btn(ui, "delete", &format!("Forget the saved size {}", s.name)).clicked() {
                                forget = Some(i);
                            }
                        });
                    }
                    if let Some(i) = forget {
                        self.forgotten = Some((i, self.memory.saved.remove(i)));
                        self.remember();
                    }
                }
                if let Some((at, size)) = self.forgotten.clone() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Forgot {}", size.name)).color(theme::TEXT_MUTED).size(theme::text::SMALL));
                        if theme::quiet_button(ui, "Undo", "Bring the forgotten size back").clicked() {
                            self.memory.saved.insert(at.min(self.memory.saved.len()), size);
                            self.forgotten = None;
                            self.remember();
                        }
                    });
                }
                // The row clicked last wins only while it still is the form's size; typed or saved sizes light every match.
                let list = self.group.presets();
                let clicked = list
                    .iter()
                    .filter(|p| self.preset == Some(p.name))
                    .any(|p| p.picked(self.size.dpi, self.size.orientation()) == self.size)
                    .then_some(self.preset)
                    .flatten();
                if !self.memory.saved.is_empty() || self.forgotten.is_some() {
                    ui.separator();
                }
                for p in list {
                    let size = p.picked(self.size.dpi, self.size.orientation());
                    let picked = self.size.unit == size.unit
                        && self.size.w == size.w
                        && self.size.h == size.h
                        && clicked.is_none_or(|n| n == p.name);
                    if preset_row(ui, p.name, size, picked, row_w, self.max_side) {
                        self.size = size;
                        self.preset = Some(p.name);
                        self.forgotten = None;
                    }
                }
            });
    }

    fn details(&mut self, ui: &mut egui::Ui, brush: [u8; 3], second: [u8; 3]) {
        egui::Grid::new("paint_new_texture").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            ui.label("Name");
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.name).hint_text("canvas_1").desired_width(RIGHT_W - 110.0));
            ui.end_row();

            ui.label("Unit");
            let mut unit = self.size.unit;
            let items: Vec<(Unit, &str, &str)> = Unit::ALL.iter().map(|u| (*u, u.short(), u.long())).collect();
            if theme::segmented(ui, &mut unit, &items) {
                self.size = self.size.in_unit(unit);
            }
            ui.end_row();

            let (d, unit) = (self.size.unit.decimals(), self.size.unit.short());
            let speed = if self.size.unit == Unit::Px { 1.0 } else { 0.1 };
            ui.label("Width");
            ui.add_sized(
                vec2(FIELD_W, theme::size::CONTROL),
                theme::drag_value(&mut self.size.w).speed(speed).fixed_decimals(d).range(0.01..=f32::MAX).suffix(format!(" {unit}")),
            );
            ui.end_row();
            ui.label("Height");
            ui.add_sized(
                vec2(FIELD_W, theme::size::CONTROL),
                theme::drag_value(&mut self.size.h).speed(speed).fixed_decimals(d).range(0.01..=f32::MAX).suffix(format!(" {unit}")),
            );
            ui.end_row();

            ui.label("Orientation");
            self.orientation_pair(ui);
            ui.end_row();

            ui.label("Resolution");
            ui.horizontal(|ui| {
                ui.add_sized(vec2(FIELD_W, theme::size::CONTROL), theme::drag_value(&mut self.size.dpi).range(1..=4800).suffix(" px/in"))
                    .on_hover_text("Pixels per inch: how big the canvas prints. Sizes in mm, cm or in follow it");
                let choices = DPI_CHOICES.map(|d| (d, d.to_string(), format!("{d} pixels per inch")));
                let items: Vec<(u32, &str, &str)> = choices.iter().map(|(d, l, t)| (*d, l.as_str(), t.as_str())).collect();
                theme::segmented(ui, &mut self.size.dpi, &items);
            });
            ui.end_row();

            ui.label("Colour space");
            theme::segmented(
                ui,
                &mut self.linear,
                &[
                    (false, "sRGB colour", "Pictures people look at: colour maps, sprites, UI"),
                    (true, "Linear data", "Numbers stored as colours: normal maps, masks, roughness"),
                ],
            );
            ui.end_row();

            ui.label("Fill");
            self.fills(ui, brush, second);
            ui.end_row();
        });

        ui.add_space(8.0);
        let max = self.max_side;
        self.summary(ui, brush, second);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let field = ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.save_as)
                    .hint_text("Name this size, e.g. card_front")
                    .desired_width(RIGHT_W - 122.0),
            );
            let can = !self.save_as.trim().is_empty() && self.size.fits_within(max);
            let entered = keys::takes_enter(&field);
            let save = theme::enabled_group(ui, can, "Name the size first", |ui| theme::btn(ui, "Save size")).inner;
            if save.on_hover_text("Keep this size in the Saved list, for every project").clicked() || (entered && can) {
                let name = self.save_as.trim().to_string();
                self.memory.saved.retain(|s| s.name != name);
                self.memory.saved.push(SavedSize { name, size: self.size });
                self.save_as.clear();
                self.remember();
            }
        });
    }

    /// The canvas as it will come out: its shape and fill, beside the size in pixels and what a layer weighs.
    fn summary(&self, ui: &mut egui::Ui, brush: [u8; 3], second: [u8; 3]) {
        let (w, h) = self.size.px();
        let max = self.max_side;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(PREVIEW, PREVIEW), egui::Sense::hover());
            if self.size.fits_within(max) {
                paint_fill(ui.painter(), preview_rect(rect, w, h), self.fill);
                ui.painter().rect_stroke(
                    preview_rect(rect, w, h),
                    0.0,
                    egui::Stroke::new(1.0, theme::SEPARATOR),
                    egui::StrokeKind::Outside,
                );
            }
            ui.vertical(|ui| {
                if self.size.fits_within(max) {
                    let bytes = w as u64 * h as u64 * 4;
                    ui.label(egui::RichText::new(format!("{w} × {h} px")).color(theme::TEXT));
                    let detail = format!("{}, {} per layer", fill_name(self.fill, brush, second), crate::util::text::size_text(bytes));
                    ui.label(egui::RichText::new(detail).color(theme::TEXT_SECONDARY));
                } else {
                    let why = format!("{w} × {h} px: each side must be {MIN_SIDE} to {max} px");
                    ui.label(egui::RichText::new(why).color(theme::DANGER));
                }
            });
        });
    }

    /// What the form asks for, remembered for the next canvas.
    fn made(&mut self) -> Made {
        self.memory.last = Some(self.size);
        self.memory.linear = self.linear;
        self.memory.fill = Some(self.fill);
        self.remember();
        let (w, h) = self.size.px();
        let tags = PictureTags { dpi: self.size.dpi, linear: self.linear };
        Made { name: self.name.trim().to_string(), w, h, tags, fill: self.fill }
    }

    /// Portrait and Landscape as a pair of page toggles; the one the canvas stands in is picked, and the other turns
    /// it (swaps width and height). A square canvas picks neither and cannot be turned.
    fn orientation_pair(&mut self, ui: &mut egui::Ui) {
        let now = self.size.orientation();
        theme::enabled_group(ui, now != Orientation::Square, "Already square: width and height are the same", |ui| {
            ui.horizontal(|ui| {
                for (o, tip) in [
                    (Orientation::Portrait, "Portrait: taller than wide (swaps width and height)"),
                    (Orientation::Landscape, "Landscape: wider than tall (swaps width and height)"),
                ] {
                    if theme::icon_text_button(ui, o.glyph(), o.label(), now == o, tip).clicked() && now != o {
                        self.size = self.size.turned();
                    }
                }
            });
        });
    }

    fn fills(&mut self, ui: &mut egui::Ui, brush: [u8; 3], second: [u8; 3]) {
        ui.horizontal(|ui| {
            for (fill, name) in fill_choices(brush, second) {
                if swatch(ui, fill, self.fill == fill).on_hover_text(name).clicked() {
                    self.fill = fill;
                }
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Other").size(theme::text::SMALL).color(theme::TEXT_MUTED));
            if crate::ui::colour::button(ui, &mut self.custom).on_hover_text("Pick any colour").changed() {
                self.fill = Fill::Colour(self.custom);
            }
        });
    }

    fn remember(&mut self) {
        self.error = save_memory(&self.memory).err().map(|e| format!("Could not save the sizes: {e:#}"));
    }
}

/// The small size text on a row of the size list, and its tooltip. The row shows the size in its own unit only, so
/// the name keeps its room (QA-0043); the tooltip adds the pixels of a print size.
fn row_detail(name: &str, size: Size) -> (String, String) {
    let (w, h) = size.px();
    let detail = match size.unit {
        // A size named by its pixels needs no second text.
        Unit::Px if size.text() == name => String::new(),
        _ => size.text(),
    };
    let tip = match size.unit {
        Unit::Px if detail.is_empty() => String::new(),
        Unit::Px => format!("{name}: {detail}"),
        _ => format!("{name}: {detail}, {w} × {h} px"),
    };
    (detail, tip)
}

/// One row of the size list: the name, and the size in small text. Out-of-range sizes are greyed with the reason.
fn preset_row(ui: &mut egui::Ui, name: &str, size: Size, picked: bool, width: f32, max: i32) -> bool {
    let (w, h) = size.px();
    let (detail, tip) = row_detail(name, size);
    let why = format!("{w} × {h} px is more than {max} px a side");
    theme::enabled_group(ui, size.fits_within(max), &why, |ui| {
        // The size text gives way (cut short) when the row is narrow; the name never wraps.
        let detail = egui::RichText::new(detail).size(theme::text::SMALL).atom_shrink(true);
        let r = ui.add_sized(
            vec2(width, 0.0),
            crate::theme::kit::Button::selectable(picked, egui::RichText::new(name)).right_text(detail).truncate(),
        );
        if tip.is_empty() { r.clicked() } else { r.on_hover_text(tip).clicked() }
    })
    .inner
}

/// The fills offered as swatches, with their names.
fn fill_choices(brush: [u8; 3], second: [u8; 3]) -> [(Fill, &'static str); 6] {
    [
        (Fill::Clear, "Transparent"),
        (Fill::Colour(PAPER), "White"),
        (Fill::Colour([0, 0, 0]), "Black"),
        (Fill::Colour(brush), "Brush colour"),
        (Fill::Colour(second), "Second colour"),
        (Fill::Noise, "Grey noise"),
    ]
}

fn fill_name(fill: Fill, brush: [u8; 3], second: [u8; 3]) -> &'static str {
    fill_choices(brush, second).iter().find(|c| c.0 == fill).map_or("Picked colour", |c| c.1)
}

/// The largest rect of a `w` by `h` canvas in the middle of `room`, at least 2 points on each side.
fn preview_rect(room: Rect, w: i32, h: i32) -> Rect {
    let k = (room.width() / w.max(1) as f32).min(room.height() / h.max(1) as f32);
    Rect::from_center_size(room.center(), vec2((w as f32 * k).max(2.0), (h as f32 * k).max(2.0)))
}

fn paint_fill(p: &egui::Painter, area: Rect, fill: Fill) {
    match fill {
        Fill::Clear => crate::ui::colour::swatch(p, area, Some([0; 4])),
        Fill::Colour(c) => crate::ui::colour::swatch(p, area, Some(crate::ui::colour::opaque(c))),
        Fill::Noise => noise_swatch(p, area),
    };
}

fn swatch(ui: &mut egui::Ui, fill: Fill, picked: bool) -> egui::Response {
    let (rect, r) = crate::theme::kit::hand_drawn(ui, vec2(SWATCH, SWATCH), egui::Sense::click(), "Colour swatch");
    let p = ui.painter();
    paint_fill(p, rect.shrink(3.0), fill);
    let ring = if picked {
        theme::SELECTED_EDGE
    } else if r.hovered() {
        theme::TEXT_MUTED
    } else {
        theme::SEPARATOR
    };
    p.rect_stroke(rect.shrink(1.0), 4.0, egui::Stroke::new(if picked { 2.0 } else { 1.0 }, ring), egui::StrokeKind::Inside);
    r
}

// A few grey cells standing for the noise fill; the pattern is fixed so the swatch does not flicker.
fn noise_swatch(p: &egui::Painter, area: Rect) {
    const CELLS: usize = 4;
    const SHADES: [u8; 16] = [96, 160, 128, 64, 192, 112, 144, 80, 136, 72, 176, 104, 88, 152, 120, 168];
    let cell = vec2(area.width(), area.height()) / CELLS as f32;
    for (i, g) in SHADES.iter().enumerate() {
        let at = area.min + vec2((i % CELLS) as f32 * cell.x, (i / CELLS) as f32 * cell.y);
        p.rect_filled(Rect::from_min_size(at, cell), 0.0, Color32::from_gray(*g)); // not a role: picture (grey noise cells)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/new_texture.rs"]
mod tests;

/// Keeps a column's drawing to its own width: section headers draw their line to the clip's edges (QA-0243), which
/// here would run across the other column.
fn column_clip(ui: &mut egui::Ui, width: f32) {
    let left = ui.cursor().left();
    let c = ui.clip_rect();
    let column = egui::Rect::from_min_max(egui::pos2(left, c.top()), egui::pos2(left + width, c.bottom()));
    ui.set_clip_rect(column.intersect(c));
}
