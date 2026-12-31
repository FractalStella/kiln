//! The files that the File and Booklet nodes of the board stand for. The Export card lists and saves them (exporting.rs).
use super::booklet::{Book, BookFmt, names_line, page_names};
use super::dots::Dot;
use super::exporting::MAX_SIDE;
use super::links::{Arrow, End};
use super::loads::may_replace;
use super::nodes::{Kind, Node, Value, batch::*, new_version};
use super::*;
use crate::gfx::sprite_sheet;
use crate::modules::{Level, PictureTags, notify};
use crate::util::text::{file_name, numbered_name};
use anyhow::Context as _;
use std::path::{Path, PathBuf};

/// The sizes a File node offers, by the place of its setting.
const SIZES: [(usize, u32); 3] = [(0, 1), (1, 2), (2, 4)];
const ALL_VERSIONS: usize = 3;
/// The Booklet node's "One ZIP file" tick.
pub(super) const ONE_ZIP: usize = 3;
/// The quality of a booklet's pictures when it does not keep every pixel.
const QUALITY: u8 = 90;

/// A File or Booklet node, as the Export card names it.
pub(super) struct Listed {
    pub node: u32,
    pub file: String,
    /// The name it saves under, without an ending: `file` is only for showing.
    pub stem: String,
    /// What goes into it, and the files it becomes, for the Export card to say.
    pub from: String,
    pub saves: String,
    /// Why there is nothing to save yet.
    pub off: Option<&'static str>,
}

struct Pictures {
    stem: String,
    batch: Batch,
    /// The names of the variations, or of the Switch's pictures, when each is a file.
    versions: Vec<String>,
    times: Vec<u32>,
    tags: HashMap<u32, PictureTags>,
}

enum Saves {
    Pictures(Box<Pictures>),
    Booklet(Book, BookFmt, Option<u8>),
    /// A booklet's pages as pictures of their own.
    Pages(Book),
}

/// Files that wait for a folder, and then for a yes when some are there already.
#[derive(Default)]
pub(super) struct Sending(Option<(Vec<Saves>, Option<PathBuf>)>);

const FOLDER: &str = "paint_board_files";

impl Pictures {
    /// The name of one file: only what there is more than one of is in it.
    fn name(&self, version: usize, times: u32) -> String {
        let version = self.versions.get(version).map_or(String::new(), |v| format!(" {v}"));
        let size = if times == 1 { String::new() } else { format!("@{times}x") };
        format!("{}{version}{size}.png", self.stem)
    }
    fn names(&self) -> Vec<String> {
        (0..self.versions.len().max(1)).flat_map(|v| self.times.iter().map(move |t| self.name(v, *t))).collect()
    }
    /// Saves all of them, each where `path` says.
    fn write(&self, path: impl Fn(String) -> PathBuf) -> anyhow::Result<usize> {
        let mut made = 0;
        self.batch.run(|version, value| {
            let Some(Value::Picture(p)) = value else { anyhow::bail!("{} has no picture: look at the nodes before it", self.stem) };
            anyhow::ensure!(
                p.w.max(p.h) * self.times.iter().max().unwrap_or(&1) <= MAX_SIDE as u32,
                "{} would be too large: tick a smaller size",
                self.stem
            );
            let tags = PictureTags { dpi: p.dpi, ..self.tags.get(&p.id).copied().unwrap_or_default() };
            for times in &self.times {
                let to = path(self.name(version, *times));
                let big = if *times == 1 { p.rgba.to_vec() } else { sprite_sheet::upscale(&p.rgba, p.w, p.h, *times) };
                let png = crate::imgfmt::png_tagged(p.w * times, p.h * times, &big, tags)?;
                if let Some(places) = &p.places {
                    let list = to.with_extension("frames.json");
                    if !may_replace(&list) {
                        anyhow::bail!("{} is not a frames file from Kiln: move it, or give the File node another name", list.display());
                    }
                    save(&list, places.json(*times).as_bytes())?;
                }
                save(&to, &png)?;
                made += 1;
            }
            Ok(())
        })?;
        Ok(made)
    }
}

fn save(to: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    crate::util::files::save_file(to, bytes).with_context(|| format!("Could not write {}", to.display()))
}

impl Saves {
    /// Takes another name while one of its files would have a name in `taken`.
    fn keep_clear_of(&mut self, taken: &[String]) {
        let own = self.stem().clone();
        let mut n = 1;
        while self.names().iter().any(|a| taken.iter().any(|b| a.eq_ignore_ascii_case(b))) {
            n += 1;
            *self.stem() = format!("{own} {n}");
        }
    }
    fn stem(&mut self) -> &mut String {
        match self {
            Saves::Pictures(p) => &mut p.stem,
            Saves::Booklet(book, ..) | Saves::Pages(book) => &mut book.name,
        }
    }
    fn names(&self) -> Vec<String> {
        match self {
            Saves::Pictures(p) => p.names(),
            Saves::Booklet(book, fmt, _) => vec![format!("{}.{}", book.name, fmt.ext())],
            Saves::Pages(book) => page_names(&book.name, book.sheets.len()),
        }
    }
    fn write(&self, path: impl Fn(String) -> PathBuf) -> anyhow::Result<usize> {
        match self {
            Saves::Pictures(p) => p.write(path),
            Saves::Booklet(book, fmt, quality) => {
                let bytes = book.write(*fmt, *quality).context("The booklet could not be made")?;
                save(&path(format!("{}.{}", book.name, fmt.ext())), &bytes).map(|()| 1)
            }
            Saves::Pages(book) => {
                for (k, name) in page_names(&book.name, book.sheets.len()).into_iter().enumerate() {
                    save(&path(name), &book.page_png(k)?)?;
                }
                Ok(book.sheets.len())
            }
        }
    }
}

fn write_all(all: &[Saves], dir: &Path) -> anyhow::Result<String> {
    let mut made = 0;
    for s in all {
        made += s.write(|name| dir.join(name))?;
    }
    Ok(crate::util::text::pl(format!("Saved {made} file(s) in {}", dir.display())))
}

impl Paint {
    /// The File and Booklet nodes on the board, from the top left.
    pub(super) fn board_files(&self, cx: &TabCtx) -> Vec<Listed> {
        let mut nodes: Vec<&Node> = self.joined.links.nodes.iter().filter(|n| matches!(n.kind, Kind::File | Kind::Booklet)).collect();
        nodes.sort_by_key(|n| (n.at[1], n.at[0]));
        let mut taken: Vec<String> = vec![];
        let one = |n: &Node| {
            let stem = numbered_name(&self.file_stem(cx, n), " ", |s| taken.iter().any(|t| t.eq_ignore_ascii_case(s)));
            taken.push(stem.clone());
            let size = n.kind == Kind::File && SIZES.iter().all(|(set, _)| !n.ticked(*set));
            let off = if self.joined.links.inputs(n.id).next().is_none() {
                Some(n.kind.spec().wants)
            } else if size {
                Some("Tick a size in this File node first")
            } else {
                None
            };
            let (from, saves) = self.says(cx, n, &stem);
            Listed { node: n.id, file: node_file(n, &stem), stem, from, saves, off }
        };
        nodes.into_iter().map(one).collect()
    }

    /// What goes into an export node, and the files it saves.
    fn says(&self, cx: &TabCtx, node: &Node, stem: &str) -> (String, String) {
        let Some(wire) = self.wires_into(node.id).next() else { return Default::default() };
        if node.kind == Kind::File {
            let sizes = SIZES.into_iter().filter(|(set, _)| node.ticked(*set));
            let names: Vec<String> = sizes.map(|(_, t)| if t == 1 { format!("{stem}.png") } else { format!("{stem}@{t}x.png") }).collect();
            let each = if node.ticked(ALL_VERSIONS) { ", for each variation" } else { "" };
            return (self.output_name(wire.from, wire.out, cx), format!("{}{each}", names_line(&names)));
        }
        let pages = match wire.from {
            End::Canvas(c) => self.joined.links.chain(c).len(),
            End::Node(_) => 0,
        };
        let names = if loose(node) { page_names(stem, pages) } else { vec![node_file(node, stem)] };
        (crate::util::text::pl(format!("A booklet of {pages} page(s)")), names_line(&names))
    }

    /// Whether a Booklet node saves the booklet that `canvas` is in.
    pub(super) fn has_book_node(&self, canvas: u32) -> bool {
        let links = &self.joined.links;
        let books = links.nodes.iter().filter(|n| n.kind == Kind::Booklet).flat_map(|n| links.inputs(n.id));
        books.filter_map(|from| if let End::Canvas(c) = from { Some(c) } else { None }).any(|c| links.chain(c).contains(&canvas))
    }

    pub(super) fn file_name_of(&self, cx: &TabCtx, node: &Node) -> String {
        node_file(node, &self.file_stem(cx, node))
    }

    /// The name a File or Booklet node saves under: its own, or that of what goes in.
    pub(super) fn file_stem(&self, cx: &TabCtx, node: &Node) -> String {
        if !node.text.trim().is_empty() {
            return file_name(&node.text, "picture");
        }
        let from = self.wires_into(node.id).next().map(|a| self.output_name(a.from, a.out, cx));
        file_name(&from.unwrap_or_default().replace(": ", " "), if node.kind == Kind::File { "picture" } else { "booklet" })
    }

    fn wires_into(&self, node: u32) -> impl Iterator<Item = &Arrow> {
        self.joined.links.arrows.iter().filter(move |a| a.to == End::Node(node))
    }

    /// Asks where the files of node `only`, or of all that have some, go, and saves them there.
    pub(super) fn send_files(&mut self, cx: &TabCtx, doc: Option<&Doc>, only: Option<u32>) {
        let listed = self.board_files(cx).into_iter().filter(|l| l.off.is_none() && only.is_none_or(|o| o == l.node));
        let mut all: Vec<Saves> = vec![];
        for l in listed {
            let Some(mut s) = self.saves(cx, doc, &l) else { continue };
            s.keep_clear_of(&all.iter().flat_map(Saves::names).collect::<Vec<_>>());
            all.push(s);
        }
        let names: Vec<String> = all.iter().flat_map(Saves::names).collect();
        if let [name] = names.as_slice() {
            let name = name.clone();
            let ext = name.rsplit('.').next().unwrap_or_default().to_string();
            crate::ui::files::save(
                move || crate::ui::files::Dialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(&name),
                move |p| {
                    all.iter().try_for_each(|s| s.write(|_| p.to_path_buf()).map(drop))?;
                    Ok(format!("Saved {}", p.display()))
                },
            );
        } else if !names.is_empty() {
            self.joined.sending = Sending(Some((all, None)));
            crate::ui::files::export_folder(FOLDER, || crate::ui::files::Dialog::new().set_title("Folder for the artboard's files"));
        }
    }

    /// Asks for the folder a booklet's pages go into, one picture each.
    pub(super) fn send_pages(&mut self, mut book: Book) {
        book.name = file_name(&book.name, "booklet");
        self.joined.sending = Sending(Some((vec![Saves::Pages(book)], None)));
        crate::ui::files::export_folder(FOLDER, || crate::ui::files::Dialog::new().set_title("Folder for the booklet's pages"));
    }

    /// Goes on with what `send_files` started once the folder is there.
    pub(super) fn sending_ui(&mut self, ctx: &egui::Context) {
        let Some((all, dir)) = &mut self.joined.sending.0 else { return };
        if dir.is_none() {
            *dir = crate::ui::files::take(FOLDER);
            if dir.is_none() {
                if !crate::ui::files::busy(FOLDER) {
                    self.joined.sending.0 = None;
                }
                return;
            }
        }
        let names: Vec<String> = all.iter().flat_map(Saves::names).collect();
        let there = names.iter().filter(|n| dir.as_ref().is_some_and(|d| d.join(n).exists())).count();
        if there > 0 {
            let asks = crate::util::text::pl(format!("{there} file(s) with these names are in that folder already. Replace them?"));
            match crate::ui::dialog::confirm(ctx, "Replace files", asks, "Replace") {
                a if a.waiting() => return,
                crate::ui::dialog::Answer::Main => {}
                _ => {
                    self.joined.sending.0 = None;
                    return;
                }
            }
        }
        if let Some((all, Some(dir))) = self.joined.sending.0.take() {
            std::thread::spawn(move || {
                match write_all(&all, &dir) {
                    Ok(said) => notify(Level::Success, said),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
                crate::ui::files::repaint();
            });
        }
    }

    fn saves(&self, cx: &TabCtx, doc: Option<&Doc>, listed: &Listed) -> Option<Saves> {
        let links = &self.joined.links;
        let node = links.node(listed.node)?;
        let stem = listed.stem.clone();
        let wire = self.wires_into(node.id).next()?;
        if node.kind == Kind::Booklet {
            let End::Canvas(last) = wire.from else { return None };
            let book = self.book(cx, doc, links.chain(last), stem);
            if loose(node) {
                return Some(Saves::Pages(book));
            }
            return Some(Saves::Booklet(book, book_format(node), (!node.ticked(1)).then_some(QUALITY)));
        }
        let (mut steps, mut seen) = (vec![], HashMap::new());
        let last = self.step(cx, doc, wire, &mut steps, &mut seen)?;
        // The last one that the wires into the file come to, a step after all it takes from. A Variations node says what the Switches show.
        let last_of = |kind: Kind| steps.iter().rposition(|s| s.node.kind == kind);
        let switch = node.ticked(ALL_VERSIONS).then(|| last_of(Kind::Variations).or_else(|| last_of(Kind::Switch))).flatten();
        let mut versions: Vec<String> = vec![];
        if let Some(s) = switch {
            let by = &steps[s].node;
            let names: Vec<String> = match by.kind {
                Kind::Variations => by.variations().into_iter().map(String::from).collect(),
                _ => {
                    let pictures = self.wires_into(by.id).filter(|a| a.into.setting().is_none());
                    pictures.map(|a| self.output_name(a.from, a.out, cx).replace(": ", " ")).collect()
                }
            };
            for name in names {
                let name = file_name(&name, "picture");
                let name = numbered_name(&name, " ", |n| versions.iter().any(|v| v.eq_ignore_ascii_case(n)));
                versions.push(name);
            }
        }
        let batch = Batch { steps, last, switch: switch.map(|s| (s, versions.len())) };
        let times = SIZES.into_iter().filter(|(set, _)| node.ticked(*set)).map(|(_, t)| t).collect();
        let tags = cx.shared.textures.iter().map(|t| (t.id, t.tags)).collect();
        Some(Saves::Pictures(Box::new(Pictures { stem, batch, versions, times, tags })))
    }

    /// What the wire `a` brings, with the nodes it takes in `steps`.
    fn step(&self, cx: &TabCtx, doc: Option<&Doc>, a: &Arrow, steps: &mut Vec<Step>, seen: &mut HashMap<u32, usize>) -> Option<Source> {
        let links = &self.joined.links;
        let (End::Node(id), None) = (a.from, links.source_of(a.from, a.out)) else {
            let mut value = self.value_out(cx, a.from, a.out)?;
            // A canvas drawn on a moment ago is not shared yet.
            if let (End::Canvas(canvas), Dot::Main, Value::Picture(p)) = (a.from, a.out, &mut value.value)
                && let Some((w, h, rgba)) = self.fresh_picture(doc, canvas)
            {
                (p.w, p.h, p.rgba, value.rev) = (w, h, rgba, new_version());
            }
            return Some(Source::Ready(value));
        };
        if let Some(at) = seen.get(&id) {
            return Some(Source::Step(*at, a.out));
        }
        let node = links.node(id)?.clone();
        let mut inputs = vec![];
        for a in self.wires_into(id) {
            inputs.push((a.into, self.step(cx, doc, a, steps, seen).unwrap_or(Source::Missing)));
        }
        steps.push(Step { node, inputs });
        seen.insert(id, steps.len() - 1);
        Some(Source::Step(steps.len() - 1, a.out))
    }
}

/// A Booklet node whose pages are saved one by one.
fn loose(node: &Node) -> bool {
    node.kind == Kind::Booklet && book_format(node) == BookFmt::Pictures && !node.ticked(ONE_ZIP)
}

/// What an export node's file is called, with `stem` as its name.
fn node_file(node: &Node, stem: &str) -> String {
    if loose(node) {
        return format!("{stem} pages");
    }
    let ext = if node.kind == Kind::File { "png" } else { book_format(node).ext() };
    format!("{stem}.{ext}")
}

fn book_format(node: &Node) -> BookFmt {
    BookFmt::ALL.get(node.picked(0)).copied().unwrap_or(BookFmt::Pdf)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/board_files/tests.rs"]
mod tests;
