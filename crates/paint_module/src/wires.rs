//! What a canvas gives and takes by wires: its picture, those of single layers, and layers that follow something else.
use crate::module::Sheets;
use kiln_layers::correction::Correction;
use kiln_layers::received::{Came, Lies, Lost as LostLayer, Received};
use kiln_layers::{Given as Mixed, Kind, Layer, Layers, Pixels, Place};
use kiln_nodes::board::{Adds, Content, Free, Given, Lost, New, Work};
use kiln_nodes::follow::Passed;
use kiln_nodes::form::{Form, Thing, is};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, WHOLE};
use kiln_paint::LostPalette;
use kiln_paint_nodes::forms::{CORRECTION, Corrects, PICTURE, Picture};
use kiln_paint_nodes::palette::{PALETTE, Palette, main_of};
use kiln_paint_nodes::palettes::PALETTE_KIND;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The key of the dots of layers, on both sides.
const LAYER: &str = "layer";
/// The key of the dot for the colours of a canvas.
const COLOURS: &str = "palette";
/// The version of what brings nothing, see [`Content::has`].
const NOTHING: u64 = 0;

/// The pictures that went out the last time, by their layer, to make only what changed again. None is the whole canvas.
pub(crate) type Out = Arc<Mutex<HashMap<Option<Id>, Mixed>>>;

/// The layer that a wire goes to.
fn received(layers: &Layers, dot: &Dot) -> Option<Id> {
    dot.of.filter(|id| dot.key == LAYER && layers.get(*id).is_some_and(|layer| layer.from.is_some()))
}

impl Content for Sheets {
    fn gives(&self) -> Vec<Given> {
        let layers = self.painting.layers();
        let whole = Given { dot: Dot::new(WHOLE), name: "Picture".into(), form: PICTURE };
        // From the top down, as in the Layers panel.
        let own = layers.list().iter().rev().filter(|layer| layer.has_dot && !layers.is_private(layer.id));
        let own = own.map(|layer| Given { dot: Dot::of(LAYER, layer.id), name: layer.name.clone(), form: PICTURE });
        std::iter::once(whole).chain(own).collect()
    }
    fn takes(&self) -> Vec<Free> {
        let palette = Free { dot: Dot::new(COLOURS), name: "Palette".into() };
        let is_free = self.painting.layers().palette.is_none();
        [Free { dot: Dot::new(LAYER), name: "New layer".into() }].into_iter().chain(is_free.then_some(palette)).collect()
    }
    fn receives(&self) -> Vec<(Dot, From)> {
        let layers = self.painting.layers();
        let own = layers.list().iter().rev().filter_map(|layer| Some((Dot::of(LAYER, layer.id), layer.from.clone()?)));
        own.chain(layers.palette.iter().map(|palette| (Dot::new(COLOURS), palette.from.clone()))).collect()
    }
    fn refuses(&self, into: &Dot, form: &Form) -> Option<String> {
        if into.key == COLOURS {
            return (*form != PALETTE).then(|| format!("This takes a palette, and the wire brings a {}", form.name));
        }
        // A layer that is there stays what it is.
        let fits = match received(self.painting.layers(), into).and_then(|id| self.painting.layers().get(id)).map(|layer| &layer.kind) {
            None => &[PICTURE, CORRECTION][..],
            Some(Kind::Correction(_)) => &[CORRECTION],
            Some(_) => &[PICTURE],
        };
        let names = || fits.iter().map(|form| format!("a {}", form.name)).collect::<Vec<_>>().join(" or ");
        (!fits.contains(form)).then(|| format!("This takes {}, and the wire brings a {}", names(), form.name))
    }
    fn is_guide(&self, into: &Dot) -> bool {
        into.of.is_some_and(|id| self.painting.layers().is_private(id))
    }
    fn takes_guide(&self, into: &Dot, form: &Form) -> bool {
        // A layer that is there stays what it is.
        into.of.is_none() && into.key == LAYER && *form == PICTURE
    }
    fn take(&mut self, into: &Dot, new: &New) -> Dot {
        if into.key == COLOURS {
            self.painting.wire_palette(new.from);
            return into.clone();
        }
        let layers = self.painting.layers();
        let size = layers.size();
        // What it corrects comes with the first answer: until then it changes nothing.
        let kind = match Correction::new("curves").filter(|_| new.form == CORRECTION) {
            Some(nothing) => Kind::Correction(nothing),
            None => Kind::Received(Received::new(Lies::waiting(size), size)),
        };
        let named = Layer::new(layers.free_name_like(new.name), kind);
        let layer = Layer { from: Some(new.from.clone()), only_here: new.is_guide, ..named };
        let Some(current) = self.layer() else { return into.clone() };
        let id = layer.id;
        self.painting.wire(|layers| layers.add(layer.clone(), Place::Above, current));
        self.take_layer(id);
        Dot::of(LAYER, id)
    }
    fn follow(&mut self, into: &Dot, from: &From) {
        if into.key == COLOURS {
            return self.painting.follow_palette(from);
        }
        let Some(id) = received(self.painting.layers(), into) else { return };
        self.painting.wire(|layers| layers.get_mut(id).into_iter().for_each(|layer| layer.from = Some(from.clone())));
    }
    fn lose(&mut self, into: &Dot) -> Option<Lost> {
        if into.key == COLOURS {
            let lost = self.painting.lose_palette()?;
            return Some(Lost { bytes: lost.bytes(), held: Box::new(lost) });
        }
        let id = received(self.painting.layers(), into)?;
        let lost = self.painting.lose(id)?;
        Some(Lost { bytes: lost.bytes(), held: Box::new(lost) })
    }
    fn give_back(&mut self, lost: Lost) {
        match lost.held.downcast::<LostPalette>() {
            Ok(lost) => self.painting.give_back_palette(*lost),
            Err(held) => {
                if let Ok(lost) = held.downcast::<LostLayer>() {
                    self.painting.wire(|layers| layers.give_back(&lost));
                }
            }
        }
    }
    fn has(&self, into: &Dot) -> Option<u64> {
        if into.key == COLOURS {
            return self.painting.layers().palette.as_ref()?.brought.0;
        }
        self.painting.layers().get(received(self.painting.layers(), into)?)?.brought.0
    }
    fn receive(&mut self, into: &Dot, passed: Option<&Passed>) {
        let version = passed.map_or(NOTHING, |passed| passed.version);
        if into.key == COLOURS {
            let palette = passed.and_then(|passed| is::<Palette>(&*passed.thing));
            return self.painting.receive_palette(palette.map(|palette| &palette.0[..]), version);
        }
        let Some(id) = into.of else { return };
        let came = passed.and_then(|passed| {
            let picture = is::<Picture>(&*passed.thing).map(|picture| Came::Picture(picture.0.clone()));
            picture.or_else(|| is::<Corrects>(&*passed.thing).map(|corrects| Came::Correction(corrects.0.clone())))
        });
        self.painting.receive(id, came.unwrap_or(Came::Nothing), version);
    }
    /// A palette without colours begins with those of the canvas, so that it does not change.
    fn begins(&self, into: &Dot) -> Option<Arc<dyn Thing>> {
        /// A canvas with more colours than this gives its main ones: nobody could find one among them.
        const EXACT: usize = 64;
        const MAIN: usize = 16;
        if into.key != COLOURS {
            return None;
        }
        let layers = self.painting.settled();
        if let Some(own) = layers.colours() {
            return Some(Arc::new(Palette::from_list(own.list())));
        }
        let used: Vec<[u8; 3]> = layers.used_colours().into_iter().map(|(colour, _)| colour).collect();
        let found = if used.len() > EXACT { main_of(&Mixed::default().picture(layers, None), MAIN) } else { used };
        (!found.is_empty()).then(|| Arc::new(Palette::new(&found)) as Arc<dyn Thing>)
    }
    fn adds(&self) -> Vec<Adds> {
        vec![Adds {
            kind: PALETTE_KIND,
            into: Dot::new(COLOURS),
            name: "Make a palette of its colours",
            tip: "Adds a palette with the colours of this canvas. Change one there, and the canvas changes with it. One with more than 64 colours gets its 16 main ones",
            why_off: self.painting.layers().palette.as_ref().map(|_| "It follows a palette already"),
        }]
    }
    fn is_open(&self) -> bool {
        self.is_open
    }
    fn shows(&self, dots: &[Dot]) -> Work {
        let (layers, out, dots) = (self.painting.settled().clone(), self.out.clone(), dots.to_vec());
        Box::new(move || {
            let mut out = out.lock().unwrap_or_else(PoisonError::into_inner);
            out.retain(|id, _| id.is_none_or(|id| layers.get(id).is_some()));
            let mut show = |dot: &Dot| -> Option<Arc<dyn Thing>> {
                let layer = match dot.key.as_str() {
                    WHOLE => None,
                    LAYER => Some(dot.of.filter(|id| layers.get(*id).is_some_and(|layer| layer.has_dot))?),
                    _ => return None,
                };
                let picture: Pixels = out.entry(layer).or_default().picture(&layers, layer);
                Some(Arc::new(Picture(picture)))
            };
            Ok(dots.iter().map(&mut show).collect())
        })
    }
    fn version(&self) -> u64 {
        self.painting.version()
    }
}
