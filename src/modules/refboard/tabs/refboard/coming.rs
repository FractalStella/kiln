//! What comes onto the board from outside: files, links, the clipboard and PureRef boards. All of it is read in the
//! background and placed when it is there, where it was asked for.
use super::pictures::Packed;
use super::{Item, NOTE_SIZE, RefBoard, grid, pur};
use crate::modules::{Level, Working, notify, working};
use crate::ui::dialog::{Answer, Dialog};
use crate::util::picture_link::{Link, fetch, picture_link};
use crate::util::text::pl;
use eframe::egui::{self, Pos2, Vec2, pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// A new picture's longest side on the board, at most.
const NEW_SIDE: f32 = 420.0;
const NOT_A_PICTURE: &str = "That link is not a picture Kiln can read. On a web page, use Copy Image rather than Copy Link";

/// A picture that was read, ready for the board.
pub(super) struct New {
    pub file: Packed,
    pub size: (u32, u32),
    pub name: String,
    pub source: String,
}

impl New {
    /// None when the bytes are no picture Kiln knows. The pixels are only read later, for the screen.
    pub(super) fn read(bytes: Vec<u8>, name: String, source: String) -> Option<New> {
        let size = crate::imgfmt::size_of(&bytes)?;
        Some(New { file: Packed::new(bytes), size, name, source })
    }
}

pub(super) enum Came {
    Picture(New),
    Board(Box<PurBoard>),
    Failed(String),
}

/// A PureRef board that was read, with the size of each of its pictures (None: not readable).
pub(super) struct PurBoard {
    path: PathBuf,
    board: pur::Board,
    sizes: Vec<Option<(u32, u32)>>,
}

/// Something being read in the background.
pub(super) struct Coming {
    from: Receiver<Vec<Came>>,
    /// Where it goes on the board; None is the middle of the view.
    at: Option<Pos2>,
    _shown: Working,
}

/// Where a file came from, as the board remembers it: its place in the project, or only its name. A board can be shared,
/// and the rest of the path is about this computer.
fn origin_of_file(path: &Path) -> String {
    let project = crate::modules::project_path().and_then(|p| if p.is_dir() { Some(p) } else { p.parent().map(Path::to_path_buf) });
    let inside = project.and_then(|p| crate::ui::files::place::relative(&p, path)).filter(|p| !p.is_empty());
    inside.unwrap_or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// A link without what can follow the page's address, which can hold a sign-in.
pub(super) fn origin_of_link(url: &str) -> String {
    let plain = url.split(['?', '#']).next().unwrap_or_default();
    match plain.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
            let host = host.rsplit('@').next().unwrap_or_default();
            format!("{scheme}://{host}/{path}").trim_end_matches('/').to_string()
        }
        None => plain.to_string(),
    }
}

fn read_file(path: &Path) -> Came {
    let shown = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pur")) {
        return read_pur(path, false);
    }
    match std::fs::read(path) {
        Err(e) => Came::Failed(format!("{shown} could not be read: {e}")),
        Ok(bytes) => match New::read(bytes, shown.clone(), origin_of_file(path)) {
            Some(new) => Came::Picture(new),
            None => Came::Failed(format!("{shown} is not a picture Kiln can read")),
        },
    }
}

/// `anywhere`: the user allowed the pictures it links to outside its own folder.
fn read_pur(path: &Path, anywhere: bool) -> Came {
    match std::fs::read(path).map_err(anyhow::Error::from).and_then(|b| pur::read(&b, path.parent(), anywhere)) {
        Ok(board) => {
            let sizes = board.pictures.iter().map(|p| crate::imgfmt::size_of(p.bytes())).collect();
            Came::Board(Box::new(PurBoard { path: path.to_path_buf(), board, sizes }))
        }
        Err(e) => Came::Failed(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())),
    }
}

fn link_picture(bytes: Vec<u8>, source: String) -> Came {
    New::read(bytes, String::new(), source).map_or_else(|| Came::Failed(NOT_A_PICTURE.into()), Came::Picture)
}

impl RefBoard {
    fn read_in_background(&mut self, what: String, at: Option<Pos2>, job: impl FnOnce() -> Vec<Came> + Send + 'static) {
        let (send, from) = channel();
        let wake = crate::ui::files::ctx();
        std::thread::spawn(move || {
            // Refused only when the board was closed meanwhile.
            let _ = send.send(job());
            if let Some(c) = wake {
                c.request_repaint();
            }
        });
        self.coming.push(Coming { from, at, _shown: working(what) });
    }

    pub(super) fn add_files(&mut self, paths: Vec<PathBuf>, at: Option<Pos2>) {
        if !paths.is_empty() {
            let what = format!("Reading {} for the board", pl(format!("{} file(s)", paths.len())));
            self.read_in_background(what, at, move || paths.iter().map(|p| read_file(p)).collect());
        }
    }

    pub(super) fn paste(&mut self) {
        let at = self.pointer;
        match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
            Ok(img) => {
                let (w, h, px) = (img.width as u32, img.height as u32, img.bytes.into_owned());
                self.read_in_background("Reading the clipboard".into(), at, move || {
                    vec![match crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8) {
                        Ok(png) => link_picture(png, "The clipboard".into()),
                        Err(e) => Came::Failed(format!("The picture on the clipboard could not be read: {e}")),
                    }]
                });
            }
            Err(_) => match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(text) if !text.trim().is_empty() => self.paste_text(&text),
                _ => notify(Level::Info, "There is nothing to paste. Copy an image, a picture link or some text first"),
            },
        }
    }

    pub(super) fn paste_text(&mut self, text: &str) {
        let at = self.pointer;
        match picture_link(text) {
            Some(Link::File(path)) => self.add_files(vec![path], at),
            Some(Link::Data(data)) => self.read_in_background("Reading the pasted picture".into(), at, move || {
                vec![link_picture(crate::util::text::unb64_lossy(data.trim()), "Pasted picture data".into())]
            }),
            Some(Link::Web(url)) => self.read_in_background("Fetching the picture".into(), at, move || {
                vec![match fetch(&url) {
                    Ok(bytes) => link_picture(bytes, origin_of_link(&url)),
                    Err(e) => Came::Failed(format!("{e:#}")),
                }]
            }),
            None => {
                let at = at.unwrap_or_else(|| self.middle());
                self.note(text.trim(), at);
            }
        }
    }

    /// Places what the background has read; true when there was something.
    pub(super) fn receive(&mut self) -> bool {
        let mut done = vec![];
        self.coming.retain(|c| match c.from.try_recv() {
            Ok(came) => {
                done.push((came, c.at));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                notify(Level::Warn, "A picture could not be read");
                false
            }
        });
        let any = !done.is_empty();
        for (came, at) in done {
            let mut new = vec![];
            for one in came {
                match one {
                    Came::Picture(p) => new.push(p),
                    Came::Board(b) if b.board.outside.is_empty() => self.place_board(&b),
                    Came::Board(b) => self.asking.push_back(b),
                    Came::Failed(why) => notify(Level::Warn, why),
                }
            }
            self.place(new, at);
        }
        any
    }

    /// Puts new pictures in a grid about `at`, one step for undo. An empty board then shows them all.
    pub(super) fn place(&mut self, new: Vec<New>, at: Option<Pos2>) {
        if new.is_empty() {
            return;
        }
        if self.doc.items.is_empty() {
            self.todo.push("fit");
        }
        let mut items: Vec<Item> = Vec::with_capacity(new.len());
        for p in new {
            self.doc.next += 1;
            let (w, h) = p.size;
            let scale = (NEW_SIDE / w.max(h) as f32).min(1.0);
            let (id, file) = (self.doc.next, Some(p.file));
            items.push(Item { id, scale, w, h, file, name: p.name, source: p.source, ..Item::default() });
        }
        let places = grid(&items.iter().map(Item::size).collect::<Vec<_>>());
        let all = places.iter().zip(&items).fold(Vec2::ZERO, |far, (p, it)| far.max(*p + it.size()));
        let corner = at.unwrap_or_else(|| self.middle()) - all / 2.0;
        for (it, p) in items.iter_mut().zip(places) {
            (it.x, it.y) = (corner.x + p.x, corner.y + p.y);
        }
        self.sel = items.last().map(|i| i.id);
        self.doc.items.extend(items);
    }

    /// A PureRef board goes beside what is there, as it was arranged.
    fn place_board(&mut self, from: &PurBoard) {
        let board = &from.board;
        let (mut left, mut top) = (f32::MAX, f32::MAX);
        for it in &board.placed {
            left = left.min((it.center[0] - it.size[0] / 2.0) as f32);
            top = top.min((it.center[1] - it.size[1] / 2.0) as f32);
        }
        let right = self.doc.items.iter().map(|i| i.rect().right()).fold(f32::MIN, f32::max);
        let shift = if self.doc.items.is_empty() { vec2(0.0, 0.0) } else { vec2(right + 60.0 - left, -top) };
        let source = origin_of_file(&from.path);
        let (mut pictures, mut notes, mut unreadable) = (0usize, 0usize, 0usize);
        for it in &board.placed {
            let mut item = Item {
                id: self.doc.next + 1,
                angle: it.angle as f32,
                flip: it.flip,
                grey: it.grey,
                opacity: it.opacity.clamp(0.05, 1.0) as f32,
                locked: it.locked,
                comment: it.comment.clone(),
                name: it.name.clone(),
                ..Item::default()
            };
            let size = vec2(it.size[0] as f32, it.size[1] as f32);
            let centre = pos2(it.center[0] as f32, it.center[1] as f32) + shift;
            item.x = centre.x - size.x / 2.0;
            item.y = centre.y - size.y / 2.0;
            if let Some(text) = &it.note {
                item.text = text.clone();
                item.scale = (size.x / NOTE_SIZE.x).max(0.05);
                item.stretch = (size.y / NOTE_SIZE.y / item.scale).max(0.05);
                notes += 1;
            } else if let Some(((w, h), k)) = it.picture.and_then(|k| Some((from.sizes[k]?, k))) {
                (item.w, item.h) = (w, h);
                item.crop = it.crop.map(|c| c as f32);
                let visible = vec2(w as f32 * (item.crop[2] - item.crop[0]), h as f32 * (item.crop[3] - item.crop[1]));
                item.scale = (size.x / visible.x.max(1.0)).max(0.001);
                item.stretch = (size.y / visible.y.max(1.0) / item.scale).max(0.01);
                item.source = source.clone();
                item.file = Some(board.pictures[k].clone());
                pictures += 1;
            } else {
                unreadable += 1;
                continue;
            }
            self.doc.next += 1;
            self.doc.items.push(item);
        }
        self.todo.push("fit");
        let mut said = format!("Opened {}", pl(format!("{pictures} picture(s)")));
        if notes > 0 {
            said.push_str(&format!(" and {}", pl(format!("{notes} note(s)"))));
        }
        said.push_str(" from the PureRef board");
        let skipped = board.missing + unreadable;
        if skipped > 0 {
            said.push_str(&format!(
                ". {} could not be loaded (linked files that are gone or were left out, or formats Kiln cannot read)",
                pl(format!("{skipped} picture(s)"))
            ));
        }
        if board.drawings > 0 {
            said.push_str(&format!(". {} left out: Kiln does not read drawings", pl(format!("{} drawing(s)", board.drawings))));
        }
        notify(if skipped > 0 || board.drawings > 0 { Level::Warn } else { Level::Success }, said);
    }

    /// Asks before reading the pictures a PureRef board links to outside its own folder.
    pub(super) fn ask_about_links(&mut self, ctx: &egui::Context) {
        let Some(from) = self.asking.front() else { return };
        let outside = &from.board.outside;
        let answer = Dialog::new("Pictures in other folders").main("Read them").cancel("Leave them out").show(ctx, |ui, _| {
            ui.label(format!(
                "This board links to {} outside its own folder. Reading them copies them into the board.",
                pl(format!("{} picture(s)", outside.len()))
            ));
            let mut folders: Vec<String> = outside.iter().filter_map(|p| Some(p.parent()?.display().to_string())).collect();
            folders.sort();
            folders.dedup();
            for folder in folders.iter().take(5) {
                ui.add(egui::Label::new(egui::RichText::new(folder).color(crate::theme::TEXT_SECONDARY)).truncate());
            }
            if folders.len() > 5 {
                ui.label(pl(format!("and {} more folder(s)", folders.len() - 5)));
            }
        });
        match answer {
            Answer::Waiting => {}
            Answer::Main => {
                let path = from.path.clone();
                self.asking.pop_front();
                self.read_in_background("Reading the PureRef board".into(), None, move || vec![read_pur(&path, true)]);
            }
            _ => {
                if let Some(from) = self.asking.pop_front() {
                    self.place_board(&from);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/coming/tests.rs"]
mod tests;
