//! Paint's Export card: this canvas as a picture, an animation or a layered file, or the booklet it is in.
use super::booklet::{BookFmt, names_line, page_names};
use super::file_formats::ExportFmt;
use super::timelapse::{self, FORMATS, MIN_FRAMES};
use super::*;
use crate::texgen::animenc;
use crate::ui::export_card::{self, ExportCard, Format};

/// What the card saves: the canvas as a file, or the recording of it being painted (`timelapse.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Out {
    File(ExportFmt),
    Timelapse(animenc::Format),
    /// The canvases joined with this one (`booklet.rs`).
    Booklet(BookFmt),
    /// What one File or Booklet node of the board stands for, or all of them (`board_files.rs`).
    Board(Option<u32>),
}

impl Out {
    /// Rows the card keeps free for the longest choice (`ExportFmt::rows_to_keep`); a timelapse has one, its length.
    fn rows_to_keep(self) -> usize {
        match self {
            Out::File(f) => f.rows_to_keep(),
            Out::Timelapse(_) => ExportFmt::Png.rows().saturating_sub(1),
            Out::Board(_) => ExportFmt::Png.rows(),
            Out::Booklet(f) => ExportFmt::Png.rows().saturating_sub(if f.may_shrink() { 2 } else { 1 }),
        }
    }
}

/// Sizes for pixel art that must stay crisp where it is shown bigger.
const TIMES: [(u32, &str, &str); 4] = [
    (1, "1x", "The canvas's own size"),
    (2, "2x", "Twice as big, every pixel a hard square"),
    (4, "4x", "Four times as big, every pixel a hard square"),
    (8, "8x", "Eight times as big, every pixel a hard square"),
];
/// The longest side an enlarged export may have: past it the picture alone takes a gigabyte of memory.
pub(super) const MAX_SIDE: i32 = 16384;

/// A line of the card that says something: one line, whole under the pointer, so the card keeps its size.
fn told(ui: &mut egui::Ui, label: &str, words: &str) {
    crate::theme::kit::prop_row(ui, label, "", |ui| {
        ui.add(egui::Label::new(egui::RichText::new(words).color(crate::theme::TEXT_MUTED)).truncate()).on_hover_text(words);
    });
}

fn quality_row(ui: &mut egui::Ui, quality: &mut u8) {
    let mut q = f32::from(*quality);
    crate::theme::kit::prop_row(ui, "Quality", "", |ui| ui.add(crate::theme::slider(&mut q, 1.0..=100.0).integer().suffix(" %")));
    *quality = q.round() as u8;
}

impl Paint {
    /// Paint's main action at the right end of the shell's top bar (`Tab::bar_end`): Export.
    pub(super) fn shell_bar_end(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.with_doc(|p, doc| p.export_card(ui, cx, doc));
    }

    fn export_card(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>) {
        let (mut picked, mut quality, mut colour, mut times) = self.canvases.export_pick;
        let recorded = doc.as_ref().and_then(|d| self.lapse.timelapse.get(&d.id)).map_or(0, |r| r.frames.len());
        let mut short = self.lapse.timelapse_short;
        let pages = self.booklet_of_current().len();
        let mut lossless = self.canvases.export_lossless;
        let mut zip = self.canvases.export_zip;
        let chain = self.booklet_of_current();
        let tab = |id: u32| cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
        let ends = [chain.first(), chain.last()].map(|c| c.map_or(String::new(), |c| tab(*c)));
        // The booklet picked for one canvas is not there for a canvas on its own.
        if pages == 0 && matches!(picked, Out::Booklet(_)) {
            picked = Out::File(ExportFmt::Png);
        }
        self.sending_ui(ui.ctx());
        let board = if self.board.board_on { self.board_files(cx) } else { vec![] };
        let ready = board.iter().filter(|l| l.off.is_none()).count();
        let there = |out: Out| match out {
            Out::Board(Some(node)) => board.iter().any(|l| l.node == node),
            Out::Board(None) => board.len() > 1,
            _ => true,
        };
        // One way to save a booklet: its node, when it has one.
        let own_node = !board.is_empty() && doc.as_ref().is_some_and(|d| self.has_book_node(d.id));
        if !there(picked) || own_node && matches!(picked, Out::Booklet(_)) {
            picked = Out::File(ExportFmt::Png);
        }
        let card = ExportCard::new("paint", "Save this canvas as a picture, an animation, a layered file, a timelapse or a booklet")
            .keep_rows(picked.rows_to_keep())
            .nothing_when(doc.is_none(), "Make or open a canvas first");
        // The name typed for this canvas; another canvas starts from its own.
        let id = doc.as_ref().map(|d| d.id);
        let typed = self.canvases.export_name.take().filter(|(of, _)| Some(*of) == id).map(|(_, name)| name);
        let own = id.and_then(|id| cx.shared.texture(id)).map_or(String::new(), |t| t.name.clone());
        let mut name = typed.unwrap_or_else(|| own.clone());
        let mut out = picked;
        let pressed = card.show(ui, |ui, end| {
            let Some(d) = doc.as_ref() else { return };
            // Linear data (normal maps, masks) is never converted, so it has no profile to pick (QA F5).
            let linear = cx.shared.texture(d.id).is_some_and(|t| t.tags.linear);
            let frames = d.stack.frames().len();
            // The files of the artboard have the names their nodes say.
            let named = !matches!(picked, Out::Board(_));
            let mut of_node = match picked {
                Out::Board(Some(n)) => board.iter().find(|l| l.node == n).map_or(String::new(), |l| l.stem.clone()),
                Out::Board(None) => "Each node's own name".to_string(),
                _ => String::new(),
            };
            crate::theme::enabled_group(ui, named, "Its node on the artboard names this file", |ui| {
                export_card::name_row(ui, if named { &mut name } else { &mut of_node }, "my_picture");
            });
            // Why each timelapse file cannot be saved, when it cannot.
            let why = FORMATS.map(|f| {
                if recorded < MIN_FRAMES {
                    Some("Nothing recorded on this canvas yet: start it in the Timelapse window, then paint".to_string())
                } else {
                    (!animenc::video_available(f))
                        .then(|| format!("{} needs ffmpeg with its encoder. {}", f.label(), crate::ffmpeg::install_hint()))
                }
            });
            let names = FORMATS.map(|f| format!("Timelapse {}", f.label()));
            let mut list: Vec<_> = ExportFmt::ALL
                .map(|f| {
                    Format::new(Out::File(f), f.label(), f.tip())
                        .group("This canvas")
                        .off_when(f.has_frames() && frames < 2, "This canvas has one frame: add more first")
                })
                .into();
            for ((f, name), why) in FORMATS.into_iter().zip(&names).zip(&why) {
                let about = "The painting being made, as recorded in the Timelapse window";
                let row = Format::new(Out::Timelapse(f), name, about).group("Timelapse");
                list.push(row.off_when(why.is_some(), why.as_deref().unwrap_or_default()));
            }
            list.extend(BookFmt::ALL.map(|f| {
                let row = Format::new(Out::Booklet(f), f.label(), f.tip()).group("Booklet: the joined pages");
                let why = if own_node {
                    "Its Booklet node on the artboard saves it, below"
                } else {
                    "Join this canvas to another one on the artboards first"
                };
                row.off_when(pages == 0 || own_node, why)
            }));
            list.extend(board.iter().map(|l| {
                let row = Format::new(Out::Board(Some(l.node)), &l.file, "As its node on the artboard is set").group("Export nodes");
                row.off_when(l.off.is_some(), l.off.unwrap_or_default())
            }));
            if board.len() > 1 {
                let row = Format::new(Out::Board(None), "Every file on the artboard", "Every export node's file, into one folder")
                    .group("Export nodes");
                list.push(row.off_when(ready == 0, "Join pictures to the File nodes first"));
            }
            out = export_card::formats(ui, &mut picked, &list);
            let stem = if name.trim().is_empty() { "texture" } else { name.trim() };
            let (what, saves) = match out {
                Out::File(f) => (format!("This canvas, {} ({} × {} px)", own, d.buf.w, d.buf.h), format!("{stem}.{}", f.ext())),
                Out::Timelapse(f) => (format!("The recording of {own}"), format!("{stem}.{}", f.ext())),
                Out::Booklet(f) => {
                    let names = if f == BookFmt::Pictures && !zip { page_names(stem, pages) } else { vec![format!("{stem}.{}", f.ext())] };
                    (crate::util::text::pl(format!("{pages} page(s), {} to {}", ends[0], ends[1])), names_line(&names))
                }
                Out::Board(Some(n)) => {
                    board.iter().find(|l| l.node == n).map_or_else(Default::default, |l| (l.from.clone(), l.saves.clone()))
                }
                Out::Board(None) => {
                    let all: Vec<&str> = board.iter().filter(|l| l.off.is_none()).map(|l| l.file.as_str()).collect();
                    (crate::util::text::pl(format!("{ready} export node(s)")), all.join(", "))
                }
            };
            told(ui, "What", &what);
            told(ui, "Saves", &saves);
            let fmt = match out {
                Out::File(f) => f,
                Out::Timelapse(f) => {
                    let full = format!("Every frame: {:.0} s", timelapse::length_secs(recorded, false));
                    let few = format!("Spread over the whole recording: {:.0} s", timelapse::length_secs(recorded, true));
                    crate::theme::kit::prop_row(ui, "Length", "", |ui| {
                        crate::theme::segmented(ui, &mut short, &[(false, "Full", &full), (true, "Short", &few)])
                    });
                    end.main(format!("Export {}…", f.label()));
                    return;
                }
                Out::Board(node) => {
                    let file = node.and_then(|n| board.iter().find(|l| l.node == n)).map(|l| l.file.as_str());
                    end.main(format!("Export {}…", file.unwrap_or("every file")));
                    return;
                }
                Out::Booklet(f) => {
                    if f.may_shrink() {
                        crate::theme::kit::switch(ui, &mut lossless, "Keep every pixel", "Larger files, for printing");
                        let why = "Every pixel is kept, so there is no quality to choose";
                        crate::theme::enabled_group(ui, !lossless, why, |ui| quality_row(ui, &mut quality));
                    }
                    if f == BookFmt::Pictures {
                        crate::theme::kit::switch(ui, &mut zip, "One ZIP file", "Off: the pictures go into a folder you choose");
                    }
                    end.main(format!("Export booklet as {}…", f.label()));
                    return;
                }
            };
            if fmt.has_quality() {
                quality_row(ui, &mut quality);
            }
            let across = if fmt == ExportFmt::Sheet { frames as i32 } else { 1 };
            let longest = (d.buf.w * across).max(d.buf.h);
            // A canvas grown since the last export may no longer fit the size kept from it.
            if longest * times as i32 > MAX_SIDE {
                times = 1;
            }
            let sizes: Vec<_> = TIMES.into_iter().filter(|(n, ..)| longest * *n as i32 <= MAX_SIDE).collect();
            if fmt.has_times() && sizes.len() > 1 {
                crate::theme::kit::prop_row(ui, "Size", "", |ui| crate::theme::segmented(ui, &mut times, &sizes));
            }
            if fmt.has_palette() {
                let (off, tip) =
                    ("Index this canvas's colours first, in the menu of its palette", "The file holds the palette, in its order");
                crate::theme::enabled_group(ui, d.stack.colours.is_some(), off, |ui| {
                    crate::theme::kit::switch(ui, &mut colour.indexed, "Indexed colours", tip);
                });
            }
            // Colour profile and depth (QA-0209).
            let whole = !(fmt.has_palette() && colour.indexed && d.stack.colours.is_some());
            crate::theme::enabled_group(ui, whole, "An indexed file has 8-bit sRGB colours", |ui| {
                if fmt.has_profile() && !linear {
                    crate::theme::kit::prop_row(ui, "Colours", "The colour profile written into the file", |ui| {
                        crate::theme::kit::ComboBox::from_id_salt("paint_export_space").selected_text(colour.space.label()).show_ui(
                            ui,
                            |ui| {
                                for s in crate::util::colour_space::Space::ALL {
                                    crate::theme::kit::selectable_value(ui, &mut colour.space, s, s.label());
                                }
                            },
                        );
                    });
                }
                if fmt.has_deep() {
                    crate::theme::kit::switch(ui, &mut colour.deep, "16-bit", "");
                }
            });
            end.main(format!("Export {}…", fmt.label()));
        });
        self.canvases.export_pick = (picked, quality, colour, times);
        self.lapse.timelapse_short = short;
        self.canvases.export_lossless = lossless;
        self.canvases.export_zip = zip;
        if let Some(d) = doc.as_mut() {
            if pressed {
                let tags = cx.shared.texture(d.id).map(|t| t.tags).unwrap_or_default();
                let n = name.trim();
                let n = if n.is_empty() { "texture" } else { n };
                self.scribbles_settle(d);
                match out {
                    Out::File(fmt) => self.export_as(d, n, fmt, quality, tags, colour, times),
                    Out::Timelapse(f) => self.timelapse_export(d.id, n, f),
                    Out::Booklet(f) => {
                        let small = f.may_shrink() && !lossless;
                        let book = self.book(cx, Some(d), self.booklet_of_current(), n.to_string());
                        if f == BookFmt::Pictures && !zip {
                            self.send_pages(book);
                        } else {
                            self.export_booklet(book, f, small.then_some(quality));
                        }
                    }
                    Out::Board(node) => self.send_files(cx, Some(d), node),
                }
            }
            // Only a name the user typed is kept: the canvas may be renamed later.
            self.canvases.export_name = (name != own).then_some((d.id, name));
        }
    }
}

impl Paint {
    /// The canvas whose picture in the game is called like the file: the one in front at the first save, and that one
    /// from then on, so that a save with another canvas in front never puts its picture in the place of the first.
    pub(super) fn main_canvas(&self) -> Option<u32> {
        self.canvases.main.or(self.canvases.cur)
    }

    /// The pictures of the open canvases for the game: `hero.png` for the main one, `hero sword.png` for a canvas "sword".
    /// A closed canvas keeps the picture it has there.
    pub(super) fn game_pictures(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        use crate::auto_export::ForgeFile;
        self.canvases.main = self.main_canvas();
        let mut names = std::collections::HashSet::new();
        let mut out = vec![];
        for id in self.canvases.open.clone() {
            // An animation not looked at since the file opened: its frames are only in the saved layers.
            if !self.canvases.docs.contains_key(&id)
                && self.canvases.kept.get(&id).is_some_and(|kept| layers::moves(&kept.0))
                && let Some(d) = self.load_doc(cx, id)
            {
                self.canvases.kept.remove(&id);
                self.canvases.docs.insert(id, d);
            }
            let Some(texture) = cx.shared.texture(id).filter(|t| !crate::gfx::scene3d::is_starter_texture(t)) else { continue };
            let name = if self.canvases.main == Some(id) {
                stem.to_string()
            } else {
                let own = format!("{stem} {}", crate::util::text::file_name(&texture.name, "canvas"));
                // "Sword" and "sword" are one file on Windows.
                crate::util::text::numbered_name(&own, " ", |n| names.contains(&n.to_lowercase()))
            };
            names.insert(name.to_lowercase());
            // An animated canvas goes out as its sprite sheet, whichever frame shows.
            let doc = self.canvases.docs.get(&id);
            let moving = doc.and_then(|d| d.stack.animation(&d.buf));
            let (w, h, flat) = match (doc, &moving) {
                (Some(d), Some(f)) => (f.strip_w(), d.buf.h as u32, f.strip()),
                (Some(d), None) => (d.buf.w as u32, d.buf.h as u32, self.settled_flat(d)),
                (None, _) => (texture.w, texture.h, texture.rgba.to_vec()),
            };
            let tags = texture.tags;
            out.push(ForgeFile::later("sprites", format!("{name}.png"), move || {
                crate::imgfmt::png_tagged(w, h, &flat, tags).unwrap_or_default()
            }));
            out.extend(moving.map(|f| ForgeFile::new("sprites", format!("{name}.frames.json"), f.json(1).into_bytes())));
        }
        out
    }
}
