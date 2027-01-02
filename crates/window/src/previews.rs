//! Still pictures of the canvases whose document nobody opened. They are in `cache/`, made when a document is saved, or here
//! when one is missing or older than its file.
use crate::disk::{self, PICTURE};
use crate::module::Kind;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use kiln_base::files::written_at;
use kiln_nodes::board::{Board, Place};
use kiln_nodes::id::Id;
use kiln_pictures::open::decode_rgba;
use kiln_project::project::Project;
use kiln_system::background::{self, Job};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// What there is of a canvas.
enum Shown {
    /// It is drawn, so it is wanted.
    Asked,
    Ready(TextureHandle),
    /// There is nothing to draw, or it failed: it is not tried in every frame.
    Nothing,
}

/// The pictures of one document.
type Made = Vec<(Place, Option<ColorImage>)>;

/// A document whose pictures are wanted.
pub(crate) struct Wanted {
    pub kind: &'static Kind,
    pub file: PathBuf,
    pub board: Board,
}

/// The pictures that were needed since the project opened.
#[derive(Default)]
pub(crate) struct Previews {
    known: HashMap<Place, Shown>,
    /// One document at a time.
    job: Option<Job<Made>>,
}

impl Previews {
    /// The picture of a canvas. None while it is made, and when there is none.
    pub fn get(&mut self, canvas: Place) -> Option<&TextureHandle> {
        match self.known.entry(canvas).or_insert(Shown::Asked) {
            Shown::Ready(picture) => Some(picture),
            _ => None,
        }
    }

    /// Forgets those of a document: it is another one now.
    pub fn forget(&mut self, document: Id) {
        self.known.retain(|canvas, _| canvas.document != document);
    }

    /// Takes what was made, and begins with the next document. `find` gives what is known of one.
    pub fn go_on(&mut self, ctx: &Context, project: &Project, find: impl FnOnce(Id) -> Option<Wanted>) {
        if let Some(made) = background::take(&mut self.job) {
            for (canvas, picture) in made.unwrap_or_default() {
                let shown = picture.map_or(Shown::Nothing, |picture| {
                    let mut options = TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                    // One that is smaller than it may be has every pixel of its canvas: those stay square.
                    if picture.resolution().into_iter().max().is_some_and(|side| side < PICTURE as usize) {
                        options.magnification = egui::TextureFilter::Nearest;
                    }
                    Shown::Ready(ctx.load_texture("kiln_preview", picture, options))
                });
                // Forgotten meanwhile, it is asked for again.
                if self.known.contains_key(&canvas) {
                    self.known.insert(canvas, shown);
                }
            }
        }
        if self.job.is_some() {
            return;
        }
        let Some(document) = self.known.iter().find(|(_, shown)| matches!(shown, Shown::Asked)).map(|(canvas, _)| canvas.document) else {
            return;
        };
        let asked = self.known.iter_mut().filter(|(canvas, shown)| canvas.document == document && matches!(shown, Shown::Asked));
        // What the thread does not answer stays without a picture.
        let canvases: Vec<Place> = asked.map(|(canvas, shown)| (*canvas, *shown = Shown::Nothing).0).collect();
        let Some(wanted) = find(document) else { return };
        let (project, wake) = (project.clone(), ctx.clone());
        self.job = Some(background::start(move || wake.request_repaint(), move || make(&project, &wanted, canvases)));
    }
}

/// Reads the pictures of a document, and draws them first when one is missing or older than the file.
fn make(project: &Project, wanted: &Wanted, canvases: Vec<Place>) -> Made {
    let Wanted { kind, file, board } = wanted;
    let changed = written_at(file);
    let path = |canvas: &Place| disk::picture_of(project, kind, canvas.item.id()).ok();
    let is_new = |canvas: &Place| path(canvas).and_then(|path| written_at(&path)) >= changed && changed.is_some();
    if !canvases.iter().all(is_new)
        && let Some(files) = &kind.files
        && let Ok((loaded, _)) = disk::load(files, file, board.id)
    {
        let _ = disk::keep_pictures(project, kind, &loaded, board);
    }
    canvases.into_iter().map(|canvas| (canvas, path(&canvas).and_then(|path| read(&path)))).collect()
}

fn read(file: &Path) -> Option<ColorImage> {
    let (w, h, rgba) = decode_rgba(&fs::read(file).ok()?)?;
    (w.max(h) <= 2 * PICTURE).then(|| ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba))
}
