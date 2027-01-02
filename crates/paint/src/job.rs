//! What is done to a canvas with selections, and everything on the pixels of a layer that is no stroke: fills, gradients, pieces
//! that are carried, and the box that transforms them.

use kiln_brushes::Pen;
use kiln_layers::{Edit, Pixels};
use kiln_selections::{Keeper, Selection};

use crate::drawn::{Does, Drawn};
use crate::painting::{On, Painting, pixels_of};

/// Something that is done to the pixels of a layer.
#[derive(Clone, Debug)]
pub struct Job {
    pub on: On,
    /// What the user reads of its step.
    pub name: &'static str,
    /// The colours it paints with, for a canvas with few colours.
    pub inks: Vec<[u8; 3]>,
    /// Painting and filters change only what is selected, and the layer may keep its opacity. Nothing of that holds for pixels
    /// that are moved.
    pub edit: Edit,
    /// It changes all of the layer, whatever is selected.
    pub everywhere: bool,
}

impl Job {
    /// Something that is painted.
    pub fn new(on: On, name: &'static str) -> Job {
        Job { on, name, inks: vec![], edit: Edit::Paint, everywhere: false }
    }
    /// One that moves pixels.
    pub fn moves(on: On, name: &'static str) -> Job {
        Job { edit: Edit::Transform, ..Job::new(on, name) }
    }
    /// The colours that it paints with.
    pub fn with(self, inks: impl IntoIterator<Item = [u8; 3]>) -> Job {
        Job { inks: inks.into_iter().collect(), ..self }
    }
}

impl Painting {
    /// What is selected now.
    pub fn selection(&self) -> Option<&Selection> {
        self.selection.as_ref()
    }

    /// Selects something else. This is no step yet: see [`Painting::end_select`].
    pub fn select(&mut self, selection: Option<Selection>) {
        self.selection = selection;
    }

    /// Makes one step of what was selected since the last one.
    pub fn end_select(&mut self, name: &str) {
        if !self.is_drawing() {
            self.keep(Some(name));
        }
    }

    /// Begins a job. It is drawn with [`Painting::draw_job`], and ends like a stroke, with [`Painting::lift`] or
    /// [`Painting::cancel`]. Without one, it says why not.
    pub fn begin_job(&mut self, job: Job) -> Result<(), &'static str> {
        let keeps_opacity = self.to_draw(job.edit, job.on)?.keep_alpha && !job.on.mask;
        self.cancel();
        let before = pixels_of(&mut self.layers, job.on).ok_or("This layer has no pixels to paint on")?.clone();
        let selection = self.selection.as_ref().filter(|_| !job.everywhere);
        let keeper = Keeper::new(&before, selection, keeps_opacity).filter(|_| job.edit != Edit::Transform);
        let Job { on, name, inks, .. } = job;
        // Where the pen is says nothing here.
        let last = Pen::mouse((0.0, 0.0), 0.0);
        self.stroke = Some(Drawn { on, name, inks, before, keeper, last, does: Does::Job });
        Ok(())
    }

    /// Draws the job again, on the pixels from before it.
    pub fn draw_job(&mut self, draw: impl FnOnce(&mut Pixels)) {
        self.with_stroke(|drawn, pixels| drawn.anew(pixels, draw));
    }

    /// Goes on with what was drawn of it. `draw` gets the pixels from before it too, and keeps to the selection itself.
    pub fn go_on(&mut self, draw: impl FnOnce(&mut Pixels, &Pixels)) {
        self.with_stroke(|drawn, pixels| draw(pixels, &drawn.before));
    }

    /// Does all of a job at once, as one step.
    pub fn work(&mut self, job: Job, draw: impl FnOnce(&mut Pixels)) -> Result<(), &'static str> {
        self.begin_job(job)?;
        self.draw_job(draw);
        self.lift(0.0);
        Ok(())
    }
}
