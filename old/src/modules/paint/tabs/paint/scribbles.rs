//! The Scribble flats tool: rough colour strokes go to a flats layer (`layers/flats_layer.rs`), and after each one a worker
//! turns them into flat colours under the lines (`gfx::flats`).
use super::layers::{Flats, Ink, Scribble};
use super::*;
use crate::gfx::flats::Lines;
use crate::ui::background::{self, Pending};
use crate::util::geom::P;

/// What a stroke of the tool does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Does {
    /// Says which colour goes here.
    #[default]
    Colour,
    /// Says that nothing goes here.
    Empty,
    /// Takes scribbles away.
    Rub,
}

/// A stroke being drawn.
pub(super) struct Scribbling {
    does: Does,
    ink: Ink,
    width: f32,
    path: Vec<P>,
}

/// The line art as last read, with the mark it had then (`LineArt::mark`).
type Read = (u64, Arc<Lines>);

/// Everything a worker needs to colour one flats layer.
struct Job {
    flats: Arc<Flats>,
    size: (usize, usize),
    lines: Art,
}

enum Art {
    Read(Read),
    Picture(u64, Vec<u8>),
}

struct Made {
    flats: Arc<Flats>,
    lines: Read,
    px: Vec<u8>,
}

impl Job {
    /// None when layer `k` has no lines to follow.
    fn new(d: &Doc, k: usize, flats: Arc<Flats>, read: Option<&Read>) -> Option<Job> {
        let art = d.stack.line_art(k, &d.buf)?;
        let lines = match read {
            Some(r) if r.0 == art.mark => Art::Read(r.clone()),
            _ => Art::Picture(art.mark, d.stack.line_picture(&art, &d.buf)),
        };
        Some(Job { flats, size: (d.buf.w as usize, d.buf.h as usize), lines })
    }
    fn run(self) -> Option<Made> {
        let (w, h) = self.size;
        let lines = match self.lines {
            Art::Read(r) => r,
            Art::Picture(mark, px) => (mark, Arc::new(Lines::read(&px, w, h, &|| false)?)),
        };
        let px = self.flats.paint(&lines.1, w, h);
        Some(Made { flats: self.flats, lines, px })
    }
}

#[derive(Default)]
struct Work {
    read: Option<Read>,
    slot: Option<Pending<Option<Made>>>,
    began: Option<Instant>,
    /// There were no lines the last time, and the user was told.
    lineless: bool,
}

/// The work on each flats layer, by canvas and layer.
#[derive(Default)]
pub(super) struct Scribbles {
    works: HashMap<(u32, u32), Work>,
    /// The tool bar's Update was pressed, where the canvas is not at hand.
    pub(super) again: bool,
    /// The canvas has flats to update, for the tool bar.
    pub(super) there: bool,
}

impl Scribbles {
    /// How long until the work under way on canvas `id` has taken so long that the status bar says so; None without any.
    pub(super) fn shows_in(&self, id: u32) -> Option<Duration> {
        let busy = self.works.iter().filter(|((doc, _), w)| *doc == id && w.slot.is_some());
        busy.filter_map(|(_, w)| w.began).map(|t| background::SLOW.saturating_sub(t.elapsed())).min()
    }
}

impl Paint {
    /// What a press with mouse button `button` draws with.
    fn scribble_ink(&self, d: &Doc, button: u8) -> (Does, Ink) {
        let c = self.paint_colour(button);
        // A transparent colour paints nothing, here as with every tool.
        if self.opts.scribble != Does::Colour || c[3] == 0 {
            return (if self.opts.scribble == Does::Rub { Does::Rub } else { Does::Empty }, None);
        }
        let c = d.stack.colours.as_ref().map_or(c, |l| l.nearest(c));
        (Does::Colour, Some([c[0], c[1], c[2]]))
    }
    pub(super) fn scribble_begin(&mut self, d: &mut Doc, at: P, button: u8) {
        let target = d.stack.flats_target().map(|k| &d.stack.list[k]);
        if target.is_some_and(|l| l.lock_pixels) {
            self.status = LOCKED.into();
            return;
        }
        if target.is_some_and(|l| !l.shown) {
            self.status = "The flats layer is hidden: show it to scribble on it".into();
            return;
        }
        let (does, ink) = self.scribble_ink(d, button);
        if target.is_none() && does != Does::Colour {
            self.status = "Scribble a colour over some lines first".into();
            return;
        }
        if let Some(c) = ink {
            self.push_recent(c);
        }
        self.drag = Some(Drag::Scribble(Scribbling { does, ink, width: self.tool_tip().size as f32, path: vec![at] }));
    }
    pub(super) fn scribble_follow(&mut self, at: P) {
        if let Some(Drag::Scribble(s)) = &mut self.drag {
            s.path.push(at);
        }
    }
    pub(super) fn scribble_end(&mut self, d: &mut Doc, s: Scribbling) {
        let target = d.stack.flats_target();
        let flats = target.and_then(|k| d.stack.list[k].flats.clone());
        let (Some(k), Some(flats)) = (target, flats) else {
            if s.does == Does::Colour && !d.stack.add_flats(&mut d.buf, Scribble::drawn(s.ink, s.width, &s.path)) {
                self.status = "There are no lines to follow yet: draw some, then scribble colours over them".into();
            }
            return;
        };
        let now = match s.does {
            Does::Rub => flats.rubbed(&s.path, s.width),
            _ => Some(flats.with(Scribble::drawn(s.ink, s.width, &s.path))),
        };
        if let Some(now) = now {
            d.stack.switch(&mut d.buf, k);
            d.stack.set_flats(k, now);
        }
    }

    /// Shows the colours that are ready and starts the work on scribbles that changed, by hand or by undo. One work at a
    /// time for each layer: what is drawn meanwhile goes into the next.
    pub(super) fn scribbles_upkeep(&mut self, d: &mut Doc) {
        if std::mem::take(&mut self.scribbles.again) {
            self.scribbles_again(d);
        }
        for k in 0..d.stack.list.len() {
            let uid = d.stack.list[k].uid;
            if d.stack.list[k].flats.is_none() {
                continue;
            }
            let work = self.scribbles.works.entry((d.id, uid)).or_default();
            if let Some(made) = background::done(&mut work.slot) {
                match made.flatten() {
                    Some(made) => Self::scribbles_show(d, work, uid, made),
                    None => {
                        // Tried again with the next stroke, not every frame.
                        d.stack.list[k].flats_fit();
                        self.status = format!(
                            "The colours of {} could not be worked out: scribble again or press Update flats",
                            d.stack.list[k].name
                        );
                    }
                }
            }
            if work.slot.is_some() {
                continue;
            }
            let Some(flats) = d.stack.list[k].flats_due().cloned() else { continue };
            match Job::new(d, k, flats, work.read.as_ref()) {
                Some(job) => {
                    work.slot = Some(background::start(move || background::aside(|| job.run())));
                    (work.began, work.lineless) = (Some(Instant::now()), false);
                }
                // Its lines may be hidden, or on a frame that is not shown: it waits for them.
                None => {
                    if self.tool == Tool::Flats && !std::mem::replace(&mut work.lineless, true) {
                        self.status =
                            "This flats layer has no lines to follow: show the layer they are on, or make it the reference".into();
                    }
                }
            }
        }
        // The lines as read are as big as the picture: they are kept while the tool is in hand. Work on a canvas that was
        // left is let go: its flats stay due and start again when it is back.
        let (id, in_use) = (d.id, self.tool == Tool::Flats);
        let there = |uid: u32| d.stack.list.iter().any(|l| l.uid == uid);
        self.scribbles.works.retain(|(doc, uid), w| *doc == id && there(*uid) && (in_use || w.slot.is_some()));
    }
    fn scribbles_show(d: &mut Doc, work: &mut Work, uid: u32, made: Made) {
        work.read = Some(made.lines);
        d.stack.show_flats(&mut d.buf, uid, made.flats, made.px);
        Self::mark_changed(d);
    }
    /// Waits for the colours of every scribble, before a change of the layers reads or drops them.
    pub(super) fn scribbles_settle(&mut self, d: &mut Doc) {
        for k in 0..d.stack.list.len() {
            let uid = d.stack.list[k].uid;
            let work = self.scribbles.works.entry((d.id, uid)).or_default();
            if let Some(made) = work.slot.take().and_then(|s| s.recv().ok()).flatten() {
                Self::scribbles_show(d, work, uid, made);
            }
            let Some(flats) = d.stack.list[k].flats_due().cloned() else { continue };
            if let Some(made) = Job::new(d, k, flats, work.read.as_ref()).and_then(Job::run) {
                Self::scribbles_show(d, work, uid, made);
            }
        }
    }
    /// Reads the lines again and colours the flats layer anew, for lines that changed since the last scribble. No undo step:
    /// the colours follow the lines and scribbles there are, and undoing those brings back what they made.
    fn scribbles_again(&mut self, d: &mut Doc) {
        let Some(k) = d.stack.flats_target() else { return };
        if d.stack.list[k].lock_pixels {
            self.status = LOCKED.into();
            return;
        }
        d.stack.list[k].flats_stale();
    }

    /// The stroke being drawn, and the middle lines of those there are.
    pub(super) fn scribbles_draw(&self, painter: &egui::Painter, d: &Doc) {
        if self.tool != Tool::Flats {
            return;
        }
        let screen = |line: &[P]| -> Vec<Pos2> { line.iter().map(|p| self.to_screen(p[0], p[1])).collect() };
        let colour = |ink: Ink| ink.map(|c| Color32::from_rgb(c[0], c[1], c[2]));
        let flats = d.stack.flats_target().and_then(|k| d.stack.list[k].flats.as_ref());
        // Nobody can rub out what does not show.
        if let Some(flats) = flats.filter(|_| self.opts.show_scribbles || self.opts.scribble == Does::Rub) {
            for s in flats.scribbles() {
                let line = screen(s.points());
                if let [dot] = line[..] {
                    painter.circle_filled(dot, MIDDLE_W + 1.0, crate::theme::BACKGROUND);
                    painter.circle_filled(dot, MIDDLE_W, colour(s.ink()).unwrap_or(crate::theme::TEXT));
                    continue;
                }
                painter.add(egui::Shape::line(line.clone(), EStroke::new(MIDDLE_W * 2.0, crate::theme::BACKGROUND)));
                painter.extend(match colour(s.ink()) {
                    Some(c) => vec![egui::Shape::line(line, EStroke::new(MIDDLE_W, c))],
                    None => egui::Shape::dashed_line(&line, EStroke::new(MIDDLE_W, crate::theme::TEXT), DASH, DASH),
                });
            }
        }
        if let Some(Drag::Scribble(s)) = &self.drag {
            let faint = crate::theme::a(if s.does == Does::Rub { crate::theme::BACKGROUND } else { crate::theme::TEXT_MUTED }, FAINT);
            let (c, wide, line) = (colour(s.ink).unwrap_or(faint), s.width * self.view.zoom, screen(&s.path));
            if s.ink.is_some() || line.len() == 1 {
                for end in line.first().into_iter().chain(line.last()) {
                    painter.circle_filled(*end, wide * 0.5, c);
                }
            }
            painter.add(egui::Shape::line(line, EStroke::new(wide, c)));
        }
    }

    /// The tool's choices in the tool bar.
    pub(super) fn scribble_values(&mut self, ui: &mut egui::Ui) {
        crate::theme::segmented_icons(
            ui,
            &mut self.opts.scribble,
            &[
                (Does::Colour, "brush", "Colour", "Scribble the brush colour roughly where it belongs"),
                (Does::Empty, "dashed", "Empty", "Scribble where nothing should be filled"),
                (Does::Rub, "eraser", "Rub out", "Take scribbles away"),
            ],
        );
    }
}

const LOCKED: &str = "The flats layer's pixels are locked: unlock them in the Layers panel";
/// How wide a scribble's middle line shows, in points; its dashes when it means empty; and how strongly a stroke without a
/// colour shows.
const MIDDLE_W: f32 = 1.5;
const DASH: f32 = 4.0;
const FAINT: u8 = 140;

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/scribbles/tests.rs"]
mod tests;
