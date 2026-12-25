//! Print and scan: saving the template pages, and reading the filled ones back, both in the background.
use super::*;
use anyhow::Context;
use std::path::{Path, PathBuf};

/// What comes back from the background.
pub(super) enum Done {
    /// These template pages are written.
    Printed(sheet::Layout),
    /// These characters were read from filled pages.
    Read(Vec<(char, Vec<u8>)>),
}

/// Stands between the font's name and the page's number in the name of a template page.
const TEMPLATE: &str = "-template";

/// The page a file is, from the name Kiln gave it ("My-Font-template-02"), counted from 0. Pure.
pub(super) fn page_in_name(stem: &str) -> Option<usize> {
    let (_, number) = stem.rsplit_once(TEMPLATE)?;
    let digits: String = number.strip_prefix('-')?.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<usize>().ok()?.checked_sub(1)
}

/// Writes the pages of `layout` into a new folder in `chosen`; says what was saved.
pub(super) fn write_pages(chosen: &Path, layout: &sheet::Layout, doc: &Doc, faint: bool) -> anyhow::Result<String> {
    let name = format!("{}{TEMPLATE}", slug(&doc.name));
    let dir = crate::util::files::new_folder(chosen, &name).with_context(|| format!("Could not make a folder in {}", chosen.display()))?;
    let labels: HashMap<char, String> = doc.ligs.iter().map(|l| (l.cp, l.seq.clone())).collect();
    let g = sheet::grid(layout.paper, layout.cell);
    for p in 0..layout.pages.len() {
        let page = sheet::render(layout, p, &doc.name, &doc.guides(), faint, &labels);
        let png = crate::imgfmt::png(g.w, g.h, &page, image::ExtendedColorType::Rgb8)?;
        let file = dir.join(format!("{name}-{:02}.png", p + 1));
        crate::util::files::save_file(&file, png).with_context(|| format!("Could not write {}", file.display()))?;
    }
    let pages = pl(format!("{} template page(s)", layout.pages.len()));
    Ok(format!("Saved {pages} in one folder: {}. Print at 100% (no scaling), or draw over them in any paint program", dir.display()))
}

/// The characters found on filled pages; what is wrong with one is told, and the others are still read.
pub(super) fn read_pages(paths: &[PathBuf], layouts: &[sheet::Layout], threshold: f32) -> Vec<(char, Vec<u8>)> {
    let mut found = vec![];
    for (i, path) in paths.iter().enumerate() {
        let _shown = crate::modules::working(format!("Reading the filled pages, {} of {}", i + 1, paths.len()));
        let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
        let name = part(path.file_name());
        let page = crate::imgfmt::open(path)
            .map_err(anyhow::Error::from)
            .and_then(|img| sheet::read(&img.to_rgba8(), layouts, page_in_name(&part(path.file_stem())), threshold));
        let page = match page {
            Ok(page) => page,
            Err(e) => {
                notify(Level::Error, format!("{name}: {e:#}"));
                continue;
            }
        };
        let number = page.page + 1;
        if !page.aligned {
            notify(Level::Warn, format!("{name}: the corner squares were not found, so the picture was read as the whole page {number}"));
        }
        if page.glyphs.is_empty() {
            let why = "If the ink is faint, raise \"Faint ink\"";
            notify(Level::Warn, format!("{name}: no drawing found in the boxes of page {number}. {why}"));
        }
        found.extend(page.glyphs);
    }
    found
}

impl FontTab {
    /// The characters that go on the pages.
    pub(super) fn to_print(&self) -> Vec<char> {
        self.list.iter().copied().filter(|c| !self.only_missing || !self.doc.is_drawn(*c)).collect()
    }
    /// What the background may tell the screen with.
    fn teller(&self) -> impl FnOnce(Done) + Send + use<> {
        let (send, wake) = (self.done.0.clone(), files::ctx());
        move |done| {
            // Refused only when the font was closed meanwhile.
            let _ = send.send(done);
            if let Some(c) = wake {
                c.request_repaint();
            }
        }
    }
    pub(super) fn export_template(&mut self) {
        let list = self.to_print();
        if list.is_empty() {
            let why = if self.only_missing {
                "Every character is already drawn. Turn off \"Only characters not drawn yet\" to print them all"
            } else {
                "Turn on a character set first"
            };
            notify(Level::Warn, why);
            return;
        }
        let cell = sheet::BOXES[(self.doc.box_size as usize).min(2)].1;
        let layout = sheet::paginate(&list, self.doc.paper, cell, self.pages.next_batch);
        self.pages.next_batch = (self.pages.next_batch + 1) & 7;
        let (doc, faint, tell) = (self.doc.clone(), self.faint, self.teller());
        files::save_into(
            || files::Dialog::new().set_title("Where should the template folder go?"),
            move |chosen| {
                let _shown = crate::modules::working("Saving the template pages");
                let said = write_pages(chosen, &layout, &doc, faint)?;
                tell(Done::Printed(layout));
                Ok(said)
            },
        );
    }
    pub(super) fn import_pages(&mut self, mut paths: Vec<PathBuf>) {
        paths.sort();
        let (layouts, threshold, tell) = (self.pages.layouts.clone(), self.threshold, self.teller());
        std::thread::spawn(move || tell(Done::Read(read_pages(&paths, &layouts, threshold))));
    }
    /// Takes in what the background finished, and says whether there was any. A stroke that is going on ends first.
    pub(super) fn take_done(&mut self) -> bool {
        let mut any = false;
        while !self.drawing_now() {
            match self.done.1.try_recv() {
                Ok(Done::Printed(layout)) => {
                    self.pages.layouts.retain(|l| l.batch != layout.batch);
                    self.pages.layouts.push(layout);
                }
                Ok(Done::Read(found)) => self.put_read(found),
                Err(_) => break,
            }
            any = true;
        }
        any
    }
    /// The characters of filled pages become drawings, in one step of undo.
    fn put_read(&mut self, found: Vec<(char, Vec<u8>)>) {
        let Some(first) = found.first().map(|f| f.0) else { return };
        self.keep_step();
        for (c, ink) in found {
            self.doc.draw(c, ink);
        }
        let count = changed(&self.undo.kept().drawings, &self.doc.drawings).len();
        self.keep_step();
        self.sel = first;
        self.view = View::Draw;
        let undo = crate::ui::keymap::reserved_label("undo").unwrap_or_default();
        notify(Level::Success, pl(format!("Imported {count} character(s) ({undo} undoes the import)")));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/pages/tests.rs"]
mod tests;
