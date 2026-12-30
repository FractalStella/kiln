//! Boards in files: what is written, and what comes in from another one.
use super::*;
use crate::ui::background;
use std::path::{Path, PathBuf};

/// One part of a file of Board: a file of its own keeps them under "board/".
pub(super) fn entry<'a>(e: &'a HashMap<String, Vec<u8>>, name: &str) -> Option<&'a Vec<u8>> {
    e.get(name).or_else(|| e.get(&format!("board/{name}")))
}

/// The boards of another file, and their pictures by the numbers these have in it.
pub(super) struct Came {
    pub boards: Vec<Bd>,
    pub pictures: HashMap<u32, Img>,
}

/// `here` are the pictures of this project, which need not be read again.
pub(super) fn read_boards(e: &HashMap<String, Vec<u8>>, here: &HashMap<u32, Img>) -> Result<Came, String> {
    let doc = match (entry(e, "boards.json"), entry(e, "board.json")) {
        (Some(b), _) => serde_json::from_slice::<Doc>(b),
        (None, Some(b)) => serde_json::from_slice::<Legacy>(b).map(migrate),
        (None, None) => return Err("there is no board in it".into()),
    };
    let mut doc = doc.map_err(|e| e.to_string())?;
    if doc.boards.is_empty() {
        return Err("there is no board in it".into());
    }
    repair(&mut doc);
    let ids: HashSet<u32> = doc.boards.iter().flat_map(Bd::cards).flat_map(|c| &c.images).copied().collect();
    let picture = |id: u32| {
        let png = entry(e, &format!("img/{id}.png"))?;
        Some((id, here.values().find(|m| *m.png == *png).cloned().unwrap_or_else(|| Img::read(png))))
    };
    Ok(Came { pictures: ids.into_iter().filter_map(picture).collect(), boards: doc.boards })
}

/// The boards in the file at `path`, and when it was written.
pub(super) fn read_file(path: &Path, here: &HashMap<u32, Img>) -> Result<(Option<SystemTime>, Came), String> {
    let written = crate::util::files::written_at(path);
    let entries = crate::project::load_doc(path).map_err(|e| e.to_string())?;
    Ok((written, read_boards(&entries, here)?))
}

/// What is written of a project's boards: the boards, and each picture on their cards.
fn entries(doc: &Doc, imgs: &HashMap<u32, Img>) -> Vec<(String, Vec<u8>)> {
    let mut v = vec![("boards.json".to_string(), serde_json::to_vec(doc).unwrap_or_default())];
    // Two cards can have the same picture.
    let mut done = HashSet::new();
    for id in doc.boards.iter().flat_map(Bd::cards).flat_map(|c| &c.images) {
        if let Some(m) = imgs.get(id).filter(|_| done.insert(*id)) {
            v.push((format!("img/{id}.png"), (*m.png).clone()));
        }
    }
    v
}

/// What is written of one board in a file of its own.
pub(super) fn own_file(mut board: Bd, next_img: u32, imgs: &HashMap<u32, Img>) -> Vec<(String, Vec<u8>)> {
    board.link.clear();
    // Its public page stays with the project it is in.
    board.share = Share::default();
    let doc = Doc { v: 2, boards: vec![board], next_img };
    entries(&doc, imgs).into_iter().map(|(name, bytes)| (format!("board/{name}"), bytes)).collect()
}

/// A file that was picked to open its boards, read in the background.
pub(super) struct Opened {
    path: PathBuf,
    /// The board stays in the file.
    live: bool,
    read: Result<(Option<SystemTime>, Came), String>,
}

impl Board {
    /// What the file dialogs answered since the last frame.
    pub(super) fn take_files(&mut self) {
        if let Some(p) = crate::ui::files::take("board_live_new") {
            let p = if p.extension().is_some() { p } else { p.with_extension("kboard") };
            let k = self.live.target.take().unwrap_or(self.active).min(self.doc.boards.len() - 1);
            // Nothing is known of the file yet, so what is here is written.
            self.go_live(k, &p, None);
        }
        if let Some(p) = crate::ui::files::take("board_live_open") {
            self.open_file(p, true);
        }
        for p in crate::ui::files::take_many("board_import").into_iter().flatten() {
            self.open_file(p, false);
        }
        while let Some(opened) = self.coming.front_mut().and_then(background::done) {
            self.coming.pop_front();
            if let Some(opened) = opened {
                self.opened(opened);
            }
        }
        if let Some(ps) = crate::ui::files::take_many("board_imgs")
            && let Some(card) = self.asked.pictures.take()
        {
            for p in ps {
                match std::fs::read(&p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) {
                    Some((w, h, px)) => self.add_image_to(card, w, h, px),
                    None => notify(Level::Warn, format!("Couldn't read {}", p.display())),
                }
            }
        }
        if let Some(p) = crate::ui::files::take(panel::PICK_FILE)
            && let Some((b, id)) = self.asked.file.take()
            && let Some(c) = self.doc.boards.get_mut(b).and_then(|bd| card_mut(bd, id))
        {
            panel::link_file(c, &p);
        }
    }
    fn open_file(&mut self, path: PathBuf, live: bool) {
        let here = self.imgs.clone();
        self.coming.push_back(Some(background::start(move || Opened { read: read_file(&path, &here), path, live })));
    }
    fn opened(&mut self, Opened { path, live, read }: Opened) {
        if live && self.show_live(&path) {
            return;
        }
        let (written, came) = match read {
            Ok(read) => read,
            Err(e) => return notify(Level::Error, format!("Couldn't open {}: {e}", path.display())),
        };
        let n = self.import(came);
        if !live {
            let opened = crate::util::text::pl(format!("Opened {n} board(s)"));
            return notify(Level::Success, format!("{opened} from {}", path.display()));
        }
        self.active = self.doc.boards.len() - n;
        self.go_live(self.active, &path, written);
        notify(Level::Success, format!("{} is live: changes here and in the file keep each other up to date", path.display()));
    }
    /// Adds the boards of another file. Gives how many there were.
    pub(super) fn import(&mut self, came: Came) -> usize {
        let n = came.boards.len();
        self.commit_now();
        for mut bd in came.boards {
            // The live file and the public page of a board stay with the project that board is in.
            bd.link.clear();
            bd.share = Share::default();
            self.adopt_pictures(&mut bd, &came.pictures);
            self.push_board(bd);
        }
        n
    }
    /// What is written of the whole project.
    pub(super) fn all_entries(&self) -> Vec<(String, Vec<u8>)> {
        entries(&Doc { v: 2, ..self.doc.clone() }, &self.imgs)
    }
}
