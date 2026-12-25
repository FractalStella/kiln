//! Boards in files: what is written, and what comes in from another one.
use super::*;

/// One part of a file of Board: a file of its own keeps them under "board/".
pub(super) fn entry<'a>(e: &'a HashMap<String, Vec<u8>>, name: &str) -> Option<&'a Vec<u8>> {
    e.get(name).or_else(|| e.get(&format!("board/{name}")))
}

impl Board {
    /// What the file dialogs answered since the last frame.
    pub(super) fn take_files(&mut self) {
        if let Some(p) = crate::ui::files::take("board_live_new") {
            let p = if p.extension().is_some() { p } else { p.with_extension("kboard") };
            let k = self.live.target.take().unwrap_or(self.active).min(self.doc.boards.len() - 1);
            // Nothing is known of the file yet, so what is here is written.
            self.go_live(k, &p, vec![]);
        }
        if let Some(p) = crate::ui::files::take("board_live_open") {
            match crate::project::load_doc(&p) {
                Ok(e) => {
                    let n = self.import(&e);
                    if n == 0 {
                        notify(Level::Warn, format!("No boards in {}", p.display()));
                    } else {
                        let k = self.doc.boards.len() - n;
                        self.active = k;
                        let bytes = self.live_json(k);
                        self.go_live(k, &p, bytes);
                        notify(Level::Success, format!("{} is live: changes here and in the file keep each other up to date", p.display()));
                    }
                }
                Err(e) => notify(Level::Warn, format!("Couldn't open {}: {e}", p.display())),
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
        if let Some(ps) = crate::ui::files::take_many("board_import") {
            for p in ps {
                match crate::project::load_doc(&p) {
                    Ok(e) => {
                        let n = self.import(&e);
                        if n == 0 {
                            notify(Level::Warn, format!("No boards in {}", p.display()));
                        } else {
                            notify(
                                Level::Success,
                                format!("{} from {}", crate::util::text::pl(format!("Opened {n} board(s)")), p.display()),
                            );
                        }
                    }
                    Err(e) => notify(Level::Error, format!("Couldn't open {}: {e}", p.display())),
                }
            }
        }
    }
    /// Adds the boards of another file. Gives how many there were.
    pub(super) fn import(&mut self, e: &HashMap<String, Vec<u8>>) -> usize {
        let doc = match entry(e, "boards.json").and_then(|b| crate::project::parse::<Doc>(b)) {
            Some(d) => Some(d),
            None => entry(e, "board.json").and_then(|b| crate::project::parse::<Legacy>(b)).map(migrate),
        };
        let Some(mut doc) = doc.filter(|d| !d.boards.is_empty()) else { return 0 };
        repair(&mut doc);
        let n = doc.boards.len();
        for mut bd in doc.boards {
            // The live file of a board stays with the project that board is in.
            bd.link.clear();
            self.adopt_pictures(&mut bd, |name| entry(e, name));
            self.add_board(bd);
        }
        n
    }
    pub(super) fn board_entries(&self, ks: &[usize]) -> Vec<(String, Vec<u8>)> {
        self.entries_of(ks, false)
    }
    pub(super) fn entries_of(&self, ks: &[usize], keep_link: bool) -> Vec<(String, Vec<u8>)> {
        let mut doc =
            Doc { v: 2, boards: ks.iter().filter_map(|k| self.doc.boards.get(*k).cloned()).collect(), next_img: self.doc.next_img };
        if !keep_link {
            for bd in &mut doc.boards {
                bd.link.clear();
            }
        }
        let mut v = vec![("boards.json".to_string(), serde_json::to_vec(&doc).unwrap_or_default())];
        // Two cards can have the same picture.
        let mut done = HashSet::new();
        for id in doc.boards.iter().flat_map(Bd::cards).flat_map(|c| &c.images) {
            if let Some(m) = self.imgs.get(id).filter(|_| done.insert(*id)) {
                v.push((format!("img/{id}.png"), (*m.png).clone()));
            }
        }
        v
    }
}
