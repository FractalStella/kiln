//! Where the picture changed between two copies of the layers. Nobody has to note it while working: squares that are the same
//! in memory are the same.

use kiln_nodes::id::Id;

use crate::area::Area;
use crate::layer::Layer;
use crate::layers::Layers;
use crate::pixels::Pixels;

/// What has to be mixed again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Nothing,
    /// Only pixels changed, and they show here.
    Area(Area),
    /// Settings changed, or the order of the layers.
    All,
}

impl Change {
    /// The area on a canvas of this size. None for nothing.
    pub fn area(self, size: [u32; 2]) -> Option<Area> {
        let area = match self {
            Change::Nothing => return None,
            Change::Area(area) => area.meet(&Area::whole(size)),
            Change::All => Area::whole(size),
        };
        (!area.is_empty()).then_some(area)
    }
}

impl Layers {
    /// Where the picture differs from that of `before`.
    pub fn change_since(&self, before: &Layers) -> Change {
        // A bent picture has no mixed colours on a canvas with few.
        let is_few = |layers: &Layers| layers.colours().is_some();
        if (self.size(), self.space, is_few(self)) != (before.size(), before.space, is_few(before)) {
            return Change::All;
        }
        self.change_in(before, self.list(), before.list(), None)
    }

    /// The same for what `folder` shows by itself, its effects not counted. Also for a layer that is no folder.
    pub(crate) fn change_inside(&self, before: &Layers, folder: Id) -> Change {
        if self.size() != before.size() {
            return Change::All;
        }
        self.change_in(before, self.with_inside(folder), before.with_inside(folder), Some(folder))
    }

    /// Compares two lists of layers. What changed in one shows as far around it as its effects reach, and those of the folders
    /// it is in, up to `folder`.
    fn change_in(&self, before: &Layers, now: &[Layer], was: &[Layer], folder: Option<Id>) -> Change {
        // The effects of this one do not count, so turning them changes nothing here. They are compared by the caller.
        let is_same = |(now, was): (&Layer, &Layer)| now.is_same_but_pixels(was);
        if now.len() != was.len() || !now.iter().zip(was).all(is_same) {
            return Change::All;
        }
        let mut all = Area::default();
        for (now, was) in now.iter().zip(was) {
            let mask = |layer: &Layer| layer.mask.clone().map(|mask| mask.pixels);
            let pixels = changed(now.pixels(), was.pixels()).join(&changed(mask(now).as_ref(), mask(was).as_ref()));
            if pixels.is_empty() {
                continue;
            }
            let outer = self.folders_of(now.id).take_while(|outer| Some(outer.id) != folder);
            let own = (Some(now.id) != folder).then_some(now);
            let effects: i32 = own.into_iter().chain(outer).map(|layer| layer.effects.reach()).sum();
            all = all.join(&pixels.grown(effects + self.wiggle_of(now.id).map_or(0, |wiggle| wiggle.reach())));
        }
        debug_assert_eq!(self.size(), before.size());
        if all.is_empty() { Change::Nothing } else { Change::Area(all) }
    }
}

/// Where two pictures differ, in whole squares.
fn changed(now: Option<&Pixels>, was: Option<&Pixels>) -> Area {
    match (now, was) {
        (Some(now), Some(was)) => now.changed_since(was).iter().fold(Area::default(), |all, part| all.join(&part.area)),
        (Some(all), None) | (None, Some(all)) => all.area(),
        (None, None) => Area::default(),
    }
}
