//! What the user does with layers, from the panel, a menu or a key. Each is one step to undo.
use crate::module::Sheets;
use egui::ViewportId;
use kiln_base::blend::Blend;
use kiln_layers::received::Lies;
use kiln_layers::{Edit, Kind, Layer, Layers, Pixels, Place};
use kiln_nodes::id::Id;
use std::collections::HashMap;

/// A switch of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Switch {
    Clipped,
    KeepAlpha,
    LockPixels,
    LockPosition,
    Isolated,
}

/// Why nothing can be done yet with a layer that a wire brings.
pub(crate) const NO_PICTURE: &str = "No picture came for this layer yet";

/// See the top of the file. Where no layer is named, it is done to those that are picked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    New(Place),
    Folder,
    Duplicate,
    /// Several that are picked become one, or the current one goes into the one below.
    Merge,
    MergeShown,
    /// Makes one layer of a folder.
    Flatten,
    Up,
    Down,
    BringBack,
    Delete,
    Group,
    Ungroup,
    Clip,
    ToPaint,
    /// Lays one that came by a wire there.
    Place(Id, Lies),
    /// Gives a layer a dot of its own on the canvas, or takes it.
    Dot(Id),
    /// Makes one that came by a wire only to look at, or not.
    OnlyHere,
    Switch(Switch),
    Blend(Blend),
    Tint(Option<[u8; 3]>),
    Opacity(f32),
    /// Shows a layer or hides it.
    Show(Id),
    ShowAlone(Id),
    Move(Vec<Id>, Place, Id),
    Rename(HashMap<Id, String>),
}

impl Act {
    /// Whether it goes on for as long as the button is down.
    fn slides(&self) -> bool {
        matches!(self, Act::Opacity(_) | Act::Tint(Some(_)) | Act::Place(..))
    }
}

impl Sheets {
    /// The layers that are picked with the current one, the topmost first: at least that one.
    pub fn targets(&self) -> Vec<Id> {
        let layers = self.painting.layers();
        let is_picked = |layer: &&Layer| self.picked.contains(&layer.id);
        let picked: Vec<Id> = layers.list().iter().rev().filter(is_picked).map(|layer| layer.id).collect();
        if picked.len() > 1 { picked } else { self.layer().into_iter().collect() }
    }

    /// Makes this the layer that is painted on, and the only one that is picked.
    pub fn take_layer(&mut self, id: Id) {
        self.layer = Some(id);
        self.picked.clear();
    }

    /// Why a merge is not possible now. None when it is.
    pub fn merge_why_not(&self) -> Option<&'static str> {
        let (layers, targets) = (self.painting.layers(), self.targets());
        match targets[..] {
            [one] => layers.below(one).err(),
            [] => Some("This canvas has no layer"),
            _ => layers.merge_why_not(&targets),
        }
    }

    /// Does it. `held` is the window in which a button is down, as a slider is then still dragged. Says why when it cannot be done.
    pub fn act(&mut self, act: Act, held: Option<ViewportId>) -> Result<(), &'static str> {
        if self.painting.is_drawing() {
            return Err("Finish the stroke first");
        }
        let (Some(current), targets) = (self.layer(), self.targets()) else { return Err("This canvas has no layer") };
        let is_open = !self.folded.contains(&current);
        self.slides = held.filter(|_| act.slides());
        let is_over = self.slides.is_none();
        // These two keep what is gone, to bring it back.
        match act {
            Act::Merge => {
                if let Some(why) = self.merge_why_not() {
                    return Err(why);
                }
                let ids = if let [one] = targets[..] { vec![self.painting.layers().below(one)?, one] } else { targets };
                let merged = self.painting.merge(&ids)?;
                self.take_layer(merged);
                return Ok(());
            }
            Act::MergeShown => {
                let merged = self.painting.merge(&self.painting.layers().shown())?;
                self.take_layer(merged);
                return Ok(());
            }
            Act::Flatten => {
                let layer = self.painting.flatten(current).ok_or("Pick a folder to make one layer of it")?;
                self.take_layer(layer);
                return Ok(());
            }
            Act::Delete => {
                let next = beside(self.painting.layers(), &targets);
                if !self.painting.remove(&targets) {
                    return Err("Something has to stay: a canvas has at least one layer");
                }
                self.picked.clear();
                self.layer = next;
                return Ok(());
            }
            Act::BringBack => {
                let back = self.painting.bring_back().ok_or("No layer was deleted that is not there again")?;
                self.take_layer(back);
                return Ok(());
            }
            _ => {}
        }
        let is_alone = matches!(act, Act::ShowAlone(_));
        let mut alone = if is_alone { self.alone.take() } else { None };
        let taken = self.painting.change(is_over, |layers| {
            Ok(match act {
                Act::New(place) => {
                    let layer = Layer::new(layers.free_name("Layer"), Kind::Paint(Pixels::new(layers.size())));
                    let is_folder = layers.get(current).is_some_and(Layer::is_folder);
                    layers.add(layer, if place == Place::Above && is_folder && is_open { Place::Into } else { place }, current)
                }
                Act::Folder => layers.add(Layer::new(layers.free_name("Folder"), Kind::Folder { isolated: false }), Place::Above, current),
                Act::Duplicate => {
                    // From the topmost on, so that each copy is right above its own.
                    let copies: Vec<Id> = layers.outermost(&targets).into_iter().filter_map(|id| layers.duplicate(id)).collect();
                    copies.first().copied()
                }
                Act::Up | Act::Down => layers.shift(current, act == Act::Up).then_some(current),
                Act::Group => layers.group(&targets),
                Act::Ungroup => return if layers.ungroup(&targets) { Ok(None) } else { Err("Pick a folder to take it apart") },
                Act::Clip => {
                    let on = targets.iter().any(|id| layers.get(*id).is_some_and(|layer| !layer.clipped));
                    targets.iter().for_each(|id| layers.get_mut(*id).into_iter().for_each(|layer| layer.clipped = on));
                    return Ok(None);
                }
                Act::ToPaint => {
                    let is_waiting = |layer: &Layer| matches!(&layer.kind, Kind::Received(received) if received.source().is_none());
                    if layers.get(current).is_some_and(is_waiting) {
                        return Err(NO_PICTURE);
                    }
                    layers.to_paint(current).then_some(current)
                }
                Act::Place(id, lies) => {
                    if let Some(why) = layers.why_not(Edit::Transform, id, false) {
                        return Err(why);
                    }
                    layers.place_received(id, lies);
                    return Ok(None);
                }
                Act::Dot(id) => {
                    layers.get_mut(id).into_iter().for_each(|layer| layer.has_dot = !layer.has_dot);
                    return Ok(None);
                }
                Act::OnlyHere => {
                    layers.get_mut(current).into_iter().for_each(|layer| layer.only_here = !layer.only_here);
                    return Ok(None);
                }
                Act::Show(id) => {
                    // The other layers that are picked go along.
                    let on = layers.get(id).is_some_and(|layer| !layer.shown);
                    let all = if targets.contains(&id) { targets.clone() } else { vec![id] };
                    all.iter().for_each(|id| layers.get_mut(*id).into_iter().for_each(|layer| layer.shown = on));
                    return Ok(None);
                }
                Act::ShowAlone(id) => {
                    alone = layers.show_alone(id, alone.take());
                    return Ok(None);
                }
                Act::Move(ids, place, to) => {
                    layers.move_to(&ids, place, to);
                    return Ok(None);
                }
                Act::Rename(names) => {
                    for (id, name) in names {
                        layers.get_mut(id).into_iter().for_each(|layer| layer.name.clone_from(&name));
                    }
                    return Ok(None);
                }
                Act::Switch(_) | Act::Blend(_) | Act::Tint(_) | Act::Opacity(_) => {
                    layers.get_mut(current).into_iter().for_each(|layer| set(layer, &act));
                    Some(current)
                }
                Act::Merge | Act::MergeShown | Act::Flatten | Act::Delete | Act::BringBack => None,
            })
        });
        if is_alone {
            self.alone = alone;
        }
        match taken {
            Some(Ok(Some(id))) if id != current => self.take_layer(id),
            Some(Err(why)) => return Err(why),
            _ => {}
        }
        Ok(())
    }

    /// Ends what a slider changes, when it was let go or its window went.
    pub fn settle(&mut self) {
        if self.slides.take().is_some() {
            self.painting.change(true, |_| ());
        }
    }

    /// Whether the current layer can be painted on.
    pub fn refuses(&self, id: Id) -> Option<&'static str> {
        self.painting.layers().why_not(Edit::Paint, id, false)
    }
}

/// Sets one thing on a layer.
fn set(layer: &mut Layer, act: &Act) {
    match act {
        Act::Blend(blend) => layer.blend = *blend,
        Act::Tint(tint) => layer.tint = *tint,
        Act::Opacity(opacity) => layer.opacity = opacity.clamp(0.0, 1.0),
        Act::Switch(switch) => match switch {
            Switch::Clipped => layer.clipped = !layer.clipped,
            Switch::KeepAlpha => layer.keep_alpha = !layer.keep_alpha,
            Switch::LockPixels => layer.lock_pixels = !layer.lock_pixels,
            Switch::LockPosition => layer.lock_position = !layer.lock_position,
            Switch::Isolated => {
                if let Kind::Folder { isolated } = &mut layer.kind {
                    *isolated = !*isolated;
                }
            }
        },
        _ => {}
    }
}

/// The layer to go on with when these are deleted: the one below them, or else the one above.
fn beside(layers: &Layers, gone: &[Id]) -> Option<Id> {
    let goes = |layer: &&Layer| gone.iter().any(|id| *id == layer.id || layers.is_inside(layer.id, *id));
    let top = layers.place(*gone.first()?)?;
    let stays = |layer: &&Layer| !goes(layer);
    let below = layers.list()[..top].iter().rev().find(stays);
    below.or_else(|| layers.list()[top..].iter().find(stays)).map(|layer| layer.id)
}
