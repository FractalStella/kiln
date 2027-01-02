//! What a step is called in the History panel.

use crate::layer::{Kind, Layer};
use crate::layers::Layers;

impl Layers {
    /// What was done to come from `before` to these, such as "Paint on Hat". Undo asks for it with
    /// `kiln_undo::Undo::keep_with`; a tool that knows better gives a name itself.
    pub fn step_name(before: &Layers, now: &Layers) -> String {
        let missing = |from: &Layers, other: &Layers| {
            // A folder stands for what is in it, and is above it.
            from.list().iter().rev().find(|layer| other.get(layer.id).is_none()).cloned()
        };
        if let Some(new) = missing(now, before) {
            let word = match new.kind {
                Kind::Folder { .. } => "folder",
                Kind::Correction(_) => "correction layer",
                Kind::Fill(_) => "fill layer",
                Kind::Rulers(_) => "ruler layer",
                Kind::Flats(_) => "flats layer",
                Kind::Paint(_) | Kind::Received(_) | Kind::Unknown(..) => "layer",
            };
            return format!("New {word}: {}", new.name);
        }
        if let Some(gone) = missing(before, now) {
            return format!("Delete {}", gone.name);
        }
        if before.space != now.space {
            return format!("Mix colours as {}", if now.space == Default::default() { "light" } else { "numbers" });
        }
        if before.colours() != now.colours() {
            return "Colours of the canvas".into();
        }
        if before.guides != now.guides {
            return "Guides".into();
        }
        let pairs = || now.list().iter().filter_map(|now| Some((before.get(now.id)?, now)));
        // A layer that went into a folder moved, whatever that changed in the list.
        if pairs().any(|(was, now)| was.folder != now.folder) {
            return "Move layer".into();
        }
        pairs().find_map(|(was, now)| changed(was, now)).unwrap_or_else(|| "Move layer".into())
    }
}

/// What changed in a layer. None when nothing did.
fn changed(was: &Layer, now: &Layer) -> Option<String> {
    let name = &now.name;
    let kind = || match (&was.kind, &now.kind) {
        (Kind::Fill(was), Kind::Fill(now)) => (was.fill() != now.fill()).then(|| format!("Fill of {name}")),
        (Kind::Correction(_), Kind::Correction(_)) if was.from.is_some() && now.from.is_none() => Some(format!("Make {name} mine")),
        (Kind::Correction(was), Kind::Correction(now)) => (was != now).then(|| format!("Correction of {name}")),
        (Kind::Folder { isolated: was }, Kind::Folder { isolated }) => {
            (was != isolated).then(|| format!("{} {name}", if *isolated { "Isolate" } else { "Pass through" }))
        }
        (Kind::Paint(was), Kind::Paint(now)) => (was != now).then(|| format!("Paint on {name}")),
        (Kind::Received(was), Kind::Received(now)) => (was != now).then(|| format!("Place {name}")),
        (Kind::Rulers(was), Kind::Rulers(now)) => {
            (was != now).then(|| format!("{} of {name}", if was.symmetry == now.symmetry { "Rulers" } else { "Symmetry" }))
        }
        (Kind::Flats(was), Kind::Flats(now)) => (was != now).then(|| format!("Scribbles of {name}")),
        (Kind::Received(_), _) => Some(format!("Make {name} mine")),
        // A tool changes none of these, only the colours of the whole canvas do.
        (Kind::Unknown(..), Kind::Unknown(..)) => None,
        _ => Some(format!("Turn {name} into paint")),
    };
    let mask = || match (&was.mask, &now.mask) {
        (None, Some(_)) => Some(format!("Add mask on {name}")),
        (Some(_), None) if was.kind != now.kind => Some(format!("Apply the mask of {name}")),
        (Some(_), None) => Some(format!("Delete mask on {name}")),
        (Some(was), Some(now)) if was.on != now.on => Some(format!("Turn {name} mask {}", if now.on { "on" } else { "off" })),
        (Some(was), Some(now)) => (was.pixels != now.pixels).then(|| format!("Paint on the mask of {name}")),
        (None, None) => None,
    };
    let locks = |layer: &Layer| (layer.keep_alpha, layer.lock_pixels, layer.lock_position);
    let of = |is_other: bool, what: &str| is_other.then(|| format!("{what} {name}"));
    of(was.name != now.name, "Rename to")
        .or_else(|| of(was.shown != now.shown, if now.shown { "Show" } else { "Hide" }))
        .or_else(|| of(was.opacity != now.opacity, "Opacity of"))
        .or_else(|| of(was.blend != now.blend, "Blend mode of"))
        .or_else(|| of(locks(was) != locks(now), "Lock on"))
        .or_else(|| of(was.effects.is_drawn() && !now.effects.is_drawn() && was.kind != now.kind, "Apply the effects of"))
        .or_else(mask)
        .or_else(kind)
        .or_else(|| of(was.tint != now.tint, "Colour of"))
        .or_else(|| of(was.clipped != now.clipped, if now.clipped { "Clip" } else { "Unclip" }))
        .or_else(|| of(was.effects != now.effects, "Effects of"))
        .or_else(|| of(was.reference != now.reference, "Reference layer"))
        .or_else(|| of(was.only_here != now.only_here, if now.only_here { "Only look at" } else { "Use in exports" }))
        .or_else(|| of(was.has_dot != now.has_dot, if now.has_dot { "Give a dot to" } else { "Take the dot of" }))
        .or_else(|| of(was != now, "Change"))
}
