//! The Palettes panel: the colours of the drawing, or those of a canvas that has only a few, and palettes that are ready-made.
use crate::module::Paint;
use crate::palette_acts::{Edit, Few, Listed};
use crate::palette_files;
use egui::{RichText, ScrollArea, Ui, Vec2, ViewportId};
use kiln_base::files::save_file;
use kiln_base::text::count;
use kiln_controls::colour::{Press, Swatches};
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::menu::Item;
use kiln_controls::{Button, Number, section};
use kiln_layers::machines::MACHINES;
use kiln_look::Icon;
use kiln_look::colours::{TEXT_MUTED, TEXT_SECONDARY, WARNING};
use kiln_look::sizes::{gap, text};
use kiln_nodes::board::Place;
use kiln_saving::choose::{Asked, Choose};
use kiln_window::{Level, Requests};
use std::path::Path;

/// How many colours stand in a row, and how large each is at most.
const ACROSS: usize = 12;
const SIDE: f32 = 28.0;
/// How many colours can be taken out of a picture, and how many at first.
const EXTRACTS: std::ops::RangeInclusive<usize> = 2..=64;
const EXTRACTED: usize = 16;

/// What is open of the panel.
pub(crate) struct PaletteList {
    reads: Option<(Place, Asked)>,
    writes: Option<(Vec<[u8; 3]>, Asked)>,
    /// The window that asks how many colours to take, and for which canvas.
    extracts: Option<(ViewportId, Place)>,
    extracted: usize,
}

impl Default for PaletteList {
    fn default() -> Self {
        PaletteList { reads: None, writes: None, extracts: None, extracted: EXTRACTED }
    }
}

/// What was asked for in the panel.
enum Asks {
    Edit(Edit),
    Few(Few),
}

impl Paint {
    pub(crate) fn palettes_panel(&mut self, ui: &mut Ui, canvas: Place, kiln: &mut Requests) {
        self.palette_answers(kiln);
        let listed = self.listed(canvas, kiln);
        let mut asks = vec![];
        ScrollArea::vertical().id_salt("paint_palettes").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::S).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(gap::S);
                ui.horizontal(|ui| {
                    let ink = self.kit.colours[0];
                    let add = Button::icon(Icon::Plus, "Add the colour that you paint with");
                    if add.on_if(ink.is_some()).why_off("See-through is no colour of a palette").show(ui).clicked() {
                        asks.extend(ink.map(|ink| Asks::Edit(Edit::Add(ink))));
                    }
                    Button::icon(Icon::Menu, "Palette").menu(ui, |ui| self.palette_menu(ui, canvas, &listed, &mut asks, kiln));
                    if listed.is_few && Button::quiet("Use any colour").tip(stop_tip(&listed)).show(ui).clicked() {
                        asks.push(Asks::Few(Few::Any));
                    }
                });
                about_few(ui, self.layers(canvas).map(|layers| layers.size()).unwrap_or_default(), &listed);
                self.swatches(ui, &listed, &mut asks);
                section::heading(ui, "Ready-made");
                ui.horizontal_wrapped(|ui| {
                    for (name, colours) in palette_files::ready() {
                        if Button::new(name)
                            .tip(format!("Takes these {} in place of those above", count(colours.len(), "colour")))
                            .show(ui)
                            .clicked()
                        {
                            asks.push(Asks::Edit(Edit::All(colours)));
                        }
                    }
                });
            });
        });
        let window = ui.ctx().viewport_id();
        let held = ui.input(|i| i.pointer.any_down()).then_some(window);
        for ask in asks {
            match ask {
                // Only the picker of a colour is dragged.
                Asks::Edit(edit) => self.edit_palette(canvas, &edit, held.filter(|_| matches!(edit, Edit::Change(..))), kiln),
                Asks::Few(few) => self.set_few(canvas, few, kiln),
            }
        }
        self.ask_how_many(ui, kiln);
    }

    fn swatches(&mut self, ui: &mut Ui, listed: &Listed, asks: &mut Vec<Asks>) {
        if listed.colours.is_empty() {
            let words = "The palette is empty. Add the colour that you paint with, or take a ready-made one.";
            ui.label(RichText::new(words).color(TEXT_MUTED));
            return;
        }
        let side = ((ui.available_width() - gap::XS * (ACROSS - 1) as f32) / ACROSS as f32).floor().min(SIDE);
        let inks = self.kit.colours;
        // On a canvas with few colours, the mark is on the one that the brush paints with.
        let swatches = Swatches::new(&listed.colours, side).picked(inks[0]).second().removable().changes().moves();
        match swatches.gives(listed.is_few && inks[0].is_some()).show(ui) {
            Some(Press::Pick(colour)) => self.kit.colours[0] = Some(colour),
            Some(Press::Second(colour)) => self.kit.colours[1] = Some(colour),
            Some(Press::Remove(n)) => asks.push(Asks::Edit(Edit::Remove(n))),
            Some(Press::Change(n, colour)) => asks.push(Asks::Edit(Edit::Change(n, colour))),
            Some(Press::Give(n)) => asks.extend(inks[0].map(|ink| Asks::Edit(Edit::Change(n, ink)))),
            Some(Press::Move(from, to)) => asks.push(Asks::Edit(Edit::Move(from, to))),
            None => {}
        }
    }

    fn palette_menu(&mut self, ui: &mut Ui, canvas: Place, listed: &Listed, asks: &mut Vec<Asks>, kiln: &Requests) {
        let ctx = ui.ctx().clone();
        if Item::new("Import…").icon(Icon::Import).tip("A palette of GIMP, JASC or Paint.NET, or a list of colours").show(ui).clicked() {
            let choose = Choose::file("Import a palette").types("Palettes", &["hex", "gpl", "pal", "txt"]);
            self.palette_list.reads = Some((canvas, choose.ask(&ctx)));
        }
        let (has_any, why) = (!listed.colours.is_empty(), "The palette is empty");
        let export = Item::new("Export…").icon(Icon::Export).tip("One colour on each line, for other programs");
        if export.on_if(has_any).why_off(why).show(ui).clicked() {
            let choose = Choose::save("Export the palette", "palette.hex").types("Palette", &["hex"]);
            self.palette_list.writes = Some((listed.colours.clone(), choose.ask(&ctx)));
        }
        if Item::new("Extract from the picture…")
            .icon(Icon::Eyedropper)
            .tip("The colours that the whole canvas uses most")
            .show(ui)
            .clicked()
        {
            self.palette_list.extracts = Some((ctx.viewport_id(), canvas));
        }
        let nodes = self.palettes_of_nodes(canvas.document, kiln);
        let item = Item::new("Take from a node").icon(Icon::Nodes).tip("The colours that a node of this drawing gives now");
        item.on_if(!nodes.is_empty()).why_off("No node of this drawing gives colours").sub(ui, |ui| {
            for (name, colours) in nodes {
                if Item::new(&*name).icon(Icon::Nodes).show(ui).clicked() {
                    asks.push(Asks::Edit(Edit::All(colours)));
                }
            }
        });
        let clear = Item::new("Clear the palette").icon(Icon::Clear);
        let why = if listed.is_few { "A canvas with few colours keeps at least one" } else { why };
        if clear.on_if(has_any && !listed.is_few).why_off(why).show(ui).clicked() {
            asks.push(Asks::Edit(Edit::All(vec![])));
        }
        ui.separator();
        Item::new("Few colours").icon(Icon::PaintDots).tip("The canvas has only these: change one, and the picture changes").sub(
            ui,
            |ui| {
                let why = "It has only a few already: Use any colour is above them";
                let with = |name, tip| Item::new(name).tip(tip).on_if(!listed.is_few).why_off(why);
                let palette =
                    with("With this palette", "Every pixel takes the nearest of these colours, and changes when that colour does");
                if palette.icon(Icon::PaintDots).show(ui).clicked() {
                    asks.push(Asks::Few(Few::Palette));
                }
                let own = with("With the colours of the picture", "The picture stays as it is, and its colours become the palette");
                if own.icon(Icon::Image).show(ui).clicked() {
                    asks.push(Asks::Few(Few::Own));
                }
            },
        );
        Item::new("Old console").icon(Icon::Chip).tip("Only the colours that it can show").sub(ui, |ui| {
            for machine in &MACHINES {
                let mut is_it = listed.machine == Some(machine);
                if Item::tick(&mut is_it, machine.name).tip(machine.note).show(ui).changed() {
                    asks.push(Asks::Few(if is_it { Few::Machine(machine) } else { Few::Any }));
                }
            }
        });
    }

    /// The files that were chosen.
    fn palette_answers(&mut self, kiln: &mut Requests) {
        if let Some((canvas, asked)) = self.palette_list.reads.take() {
            let mut asked = Some(asked);
            if let Some(path) = Asked::answer(&mut asked).and_then(|paths| paths.into_iter().next()) {
                // Some of these files are not text.
                match std::fs::read(&path).map(|bytes| palette_files::read(&String::from_utf8_lossy(&bytes))) {
                    Ok(list) if list.is_empty() => kiln.say(Level::Error, format!("There are no colours in {}", called(&path))),
                    Ok(list) => self.edit_palette(canvas, &Edit::All(list), None, kiln),
                    Err(why) => kiln.say_more(Level::Error, format!("{} cannot be read", called(&path)), why.to_string()),
                }
            }
            self.palette_list.reads = asked.map(|asked| (canvas, asked));
        }
        if let Some((list, asked)) = self.palette_list.writes.take() {
            let mut asked = Some(asked);
            if let Some(path) = Asked::answer(&mut asked).and_then(|paths| paths.into_iter().next()) {
                match save_file(&path, palette_files::write(&list)) {
                    Ok(()) => kiln.say(Level::Info, format!("Exported {}", called(&path))),
                    Err(why) => kiln.say_more(Level::Error, format!("{} cannot be written", called(&path)), format!("{why:#}")),
                }
            }
            self.palette_list.writes = asked.map(|asked| (list, asked));
        }
    }

    fn ask_how_many(&mut self, ui: &Ui, kiln: &mut Requests) {
        let window = ui.ctx().viewport_id();
        let Some((_, canvas)) = self.palette_list.extracts.filter(|(of, _)| *of == window) else { return };
        let many = &mut self.palette_list.extracted;
        let dialog = Dialog::new("Extract a palette").main("Extract").icon(Icon::Eyedropper).tip("They take the place of the palette");
        let answer = dialog.show(ui.ctx(), |ui, _| {
            ui.horizontal(|ui| {
                Number::new(many, "Colours").range(EXTRACTS).show(ui);
                ui.label("How many of the most used colours to take");
            });
        });
        if answer != Answer::Waiting {
            self.palette_list.extracts = None;
        }
        if answer == Answer::Main {
            let many = self.palette_list.extracted;
            self.extract_palette(canvas, many, kiln);
        }
    }
}

fn called(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn stop_tip(listed: &Listed) -> &'static str {
    match listed.node {
        Some(_) => "Cuts the wire that brings these colours",
        None => "The picture stays as it is, and every colour can be painted again",
    }
}

/// What holds for a canvas with few colours, and what the old console cannot show of it.
fn about_few(ui: &mut Ui, size: [u32; 2], listed: &Listed) {
    if !listed.is_few {
        return;
    }
    let small = |words: String| RichText::new(words).size(text::SMALL);
    let colours = count(listed.colours.len(), "colour");
    let words = match (listed.machine, listed.node) {
        (Some(machine), _) => format!("This canvas has only {colours}, for {}", machine.name),
        (_, Some(node)) => format!("This canvas has only the {colours} of the node “{node}”"),
        _ => format!("This canvas has only these {colours}"),
    };
    let tip = "Change a colour and the picture changes. Soft edges, opacity and effects can show other colours";
    ui.label(small(words).color(TEXT_SECONDARY)).on_hover_text(tip);
    if let Some(machine) = listed.machine {
        let used: Vec<_> = listed.colours.iter().map(|[r, g, b]| ([*r, *g, *b, u8::MAX], 1)).collect();
        for problem in machine.problems(size, &used) {
            ui.label(small(problem).color(WARNING));
        }
    }
}
