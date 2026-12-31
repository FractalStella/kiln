//! A booklet of joined canvases as a file: a PDF to read or to print and fold, a comic archive, or its pages as pictures.
//! links.rs says which canvases belong together, `gfx::booklet::pages` in what order they are printed.
use super::*;
use crate::formats::pdf;
use crate::gfx::booklet::pages::{self, Face, Part, Role};
use crate::util::text::xml_text;
use anyhow::Context as _;
use rayon::prelude::*;
use std::io::Write as _;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BookFmt {
    Pdf,
    Print,
    Cbz,
    Pictures,
}

impl BookFmt {
    pub const ALL: [BookFmt; 4] = [BookFmt::Pdf, BookFmt::Print, BookFmt::Cbz, BookFmt::Pictures];
    pub fn label(self) -> &'static str {
        match self {
            BookFmt::Pdf => "PDF",
            BookFmt::Print => "PDF to print",
            BookFmt::Cbz => "CBZ",
            BookFmt::Pictures => "PNG pages",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            BookFmt::Pdf => "Every canvas a page, in reading order",
            BookFmt::Print => "Two pages on each side of a sheet, in the order for folding. Print on both sides, flipped on the short edge",
            BookFmt::Cbz => "A comic archive, for comic readers",
            BookFmt::Pictures => "A numbered picture for each page, as print shops ask for",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            BookFmt::Pdf | BookFmt::Print => "pdf",
            BookFmt::Cbz => "cbz",
            BookFmt::Pictures => "zip",
        }
    }
    /// Its pictures can be made smaller; the others keep every pixel.
    pub fn may_shrink(self) -> bool {
        self != BookFmt::Pictures
    }
}

/// A canvas as the booklet takes it, with nothing borrowed from Paint.
pub struct Sheet {
    pub role: Role,
    pub w: u32,
    pub h: u32,
    pub tags: PictureTags,
    pub rgba: Arc<Vec<u8>>,
}

pub struct Book {
    pub name: String,
    pub sheets: Vec<Sheet>,
    pub right_to_left: bool,
}

/// The files of `n` pages saved one by one.
pub(super) fn page_names(name: &str, n: usize) -> Vec<String> {
    (1..=n).map(|k| format!("{name} {k:03}.png")).collect()
}

/// `names` on one line: all of a few, the first and the last of many.
pub(super) fn names_line(names: &[String]) -> String {
    match names {
        [first, _, .., last] if names.len() > 3 => crate::util::text::pl(format!("{first} … {last} ({} file(s))", names.len())),
        _ => names.join(", "),
    }
}

/// Points in an inch, the unit of a PDF.
const POINTS: f32 = 72.0;

impl Book {
    fn points(sheet: &Sheet) -> [f32; 2] {
        [sheet.w, sheet.h].map(|v| v as f32 * POINTS / sheet.tags.dpi.max(1) as f32)
    }

    pub fn write(&self, fmt: BookFmt, quality: Option<u8>) -> anyhow::Result<Vec<u8>> {
        match fmt {
            BookFmt::Pdf | BookFmt::Print => self.pdf(fmt == BookFmt::Print, quality),
            BookFmt::Cbz => self.zip(quality, true),
            BookFmt::Pictures => self.zip(None, false),
        }
    }

    fn pdf(&self, to_print: bool, quality: Option<u8>) -> anyhow::Result<Vec<u8>> {
        let pictures = self
            .sheets
            .par_iter()
            .map(|s| match quality {
                Some(q) => pdf::Picture::jpeg(s.w, s.h, &s.rgba, q, s.tags.dpi),
                None => pdf::Picture::lossless(s.w, s.h, &crate::imgfmt::over_white(&s.rgba)),
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let pages = if to_print { self.printed() } else { self.read() };
        Ok(pdf::write(&pages, pictures, pdf::Reading { facing: false, right_to_left: self.right_to_left }))
    }

    /// A page for each canvas, as large as it is.
    fn read(&self) -> Vec<pdf::Page> {
        let page = |(k, s): (usize, &Sheet)| {
            let size = Self::points(s);
            pdf::Page { size, placed: vec![pdf::Placed { picture: k, at: [0.0; 2], size, window: None }] }
        };
        self.sheets.iter().enumerate().map(page).collect()
    }

    /// The sides of the sheets as they are printed, two pages beside each other.
    fn printed(&self) -> Vec<pdf::Page> {
        let roles: Vec<Role> = self.sheets.iter().map(|s| s.role).collect();
        let faces = pages::faces(&roles);
        let Some(first) = self.sheets.iter().find(|s| s.role != Role::Double).or(self.sheets.first()) else { return vec![] };
        let [mut w, h] = Self::points(first);
        if first.role == Role::Double {
            w *= 0.5;
        }
        let side = |[left, right]: [usize; 2]| {
            let placed = [(left, 0.0), (right, w)].into_iter().filter_map(|(face, x)| self.placed(faces[face], [x, 0.0, w, h])).collect();
            pdf::Page { size: [w * 2.0, h], placed }
        };
        pages::folded(faces.len(), self.right_to_left).into_iter().map(side).collect()
    }

    /// A face in its half of a sheet: as large as fits, in the middle.
    fn placed(&self, face: Face, cell: [f32; 4]) -> Option<pdf::Placed> {
        let (picture, part) = face?;
        let sheet = &self.sheets[picture];
        let [from, to] = part.span(self.right_to_left);
        let (pw, ph) = (sheet.w as f32 * (to - from), sheet.h as f32);
        let [x, y, w, h] = cell;
        let scale = (w / pw).min(h / ph);
        let at = [x + (w - pw * scale) * 0.5, y + (h - ph * scale) * 0.5];
        // Half of a double page: the whole picture is placed, and the window shows its half.
        let window = (part != Part::Whole).then_some([at[0], at[1], pw * scale, ph * scale]);
        let whole = sheet.w as f32 * scale;
        Some(pdf::Placed { picture, at: [at[0] - whole * from, at[1]], size: [whole, ph * scale], window })
    }

    fn zip(&self, quality: Option<u8>, comic: bool) -> anyhow::Result<Vec<u8>> {
        let ext = if quality.is_some() { "jpg" } else { "png" };
        let pictures = self
            .sheets
            .par_iter()
            .map(|s| match quality {
                Some(q) => crate::imgfmt::jpeg(s.w, s.h, &s.rgba, q, s.tags.dpi, crate::util::colour_space::Space::Srgb),
                None => crate::imgfmt::png_tagged(s.w, s.h, &s.rgba, s.tags),
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        // The pictures are packed already.
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        if comic {
            z.start_file("ComicInfo.xml", stored)?;
            z.write_all(self.comic_info().as_bytes())?;
        }
        for (n, picture) in pictures.into_iter().enumerate() {
            z.start_file(format!("{:03}.{ext}", n + 1), stored)?;
            z.write_all(&picture)?;
        }
        Ok(z.finish().context("closing the archive")?.into_inner())
    }

    /// Page `k` as a picture of its own, for pages saved without a ZIP.
    pub fn page_png(&self, k: usize) -> anyhow::Result<Vec<u8>> {
        let s = &self.sheets[k];
        crate::imgfmt::png_tagged(s.w, s.h, &s.rgba, s.tags)
    }

    /// What comic readers read beside the pictures: the title, which way it is read, and which pages are covers or
    /// double.
    fn comic_info(&self) -> String {
        let mut pages = String::new();
        for (n, s) in self.sheets.iter().enumerate() {
            let kind = match s.role {
                Role::Cover => " Type=\"FrontCover\"",
                Role::BackCover => " Type=\"BackCover\"",
                Role::Double => " DoublePage=\"true\"",
                Role::Page => "",
            };
            pages.push_str(&format!("<Page Image=\"{n}\"{kind} ImageWidth=\"{}\" ImageHeight=\"{}\"/>", s.w, s.h));
        }
        let manga = if self.right_to_left { "YesAndRightToLeft" } else { "No" };
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo><Title>{}</Title><PageCount>{}</PageCount><Manga>{manga}</Manga><Pages>{pages}</Pages></ComicInfo>",
            xml_text(&self.name),
            self.sheets.len(),
        )
    }
}

impl Paint {
    /// The canvases joined with the current one, in reading order; empty when it is on its own.
    pub(super) fn booklet_of_current(&self) -> Vec<u32> {
        let chain = self.canvases.cur.map(|c| self.joined.links.chain(c)).unwrap_or_default();
        if chain.len() > 1 { chain } else { vec![] }
    }

    /// Canvas `id` as it is now, when it was drawn on a moment ago and is not all shared yet.
    pub(super) fn fresh_picture(&self, doc: Option<&Doc>, id: u32) -> Option<(u32, u32, Arc<Vec<u8>>)> {
        let d = doc.filter(|d| d.id == id).or_else(|| self.canvases.docs.get(&id)).filter(|d| d.push_at.get().is_some())?;
        Some((d.buf.w as u32, d.buf.h as u32, Arc::new(self.settled_flat(d))))
    }

    /// The canvases `ids` as a booklet, with their pictures as they are now.
    pub(super) fn book(&self, cx: &TabCtx, doc: Option<&Doc>, ids: Vec<u32>, name: String) -> Book {
        let sheet = |id: u32| {
            let t = cx.shared.texture(id)?;
            let (w, h, rgba) = self.fresh_picture(doc, id).unwrap_or_else(|| (t.w, t.h, t.rgba.clone()));
            Some(Sheet { role: self.joined.links.role(id), w, h, tags: t.tags, rgba })
        };
        let sheets = ids.into_iter().filter_map(sheet).collect();
        Book { name, sheets, right_to_left: self.joined.links.right_to_left }
    }

    pub(super) fn export_booklet(&self, book: Book, fmt: BookFmt, quality: Option<u8>) {
        let file = format!("{}.{}", crate::util::text::file_name(&book.name, "booklet"), fmt.ext());
        crate::ui::files::save(
            move || crate::ui::files::Dialog::new().add_filter(fmt.label(), &[fmt.ext()]).set_file_name(&file),
            move |p| {
                let bytes = book.write(fmt, quality).context("The booklet could not be made")?;
                crate::util::files::save_file(p, &bytes).with_context(|| format!("Could not write {}", p.display()))?;
                Ok(format!("Saved {}", p.display()))
            },
        );
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/booklet/tests.rs"]
mod tests;
