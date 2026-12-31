//! A layer's settings in one place: copying a layer, undo, the unsaved check and the saved file all go through
//! `Meta`. Its functions name every field, so a setting added here and forgotten in one of them does not compile.
use super::{Correction, Decal, Effects, Fill, Flats, Layer, Linked, RulerLayer, TextLayer, default_tint};
use crate::gfx::sprite_sheet::MS_RANGE;
use serde_json::{Value, json};
use std::sync::Arc;

/// Everything a layer is but its pixels (they have their own history) and its fold state (a panel setting, not work).
#[derive(Clone, PartialEq)]
pub(super) struct Meta {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) shown: bool,
    pub(super) opacity: f32,
    pub(super) mode: u8,
    pub(super) clipped: bool,
    pub(super) keep_alpha: bool,
    pub(super) lock_pixels: bool,
    pub(super) lock_pos: bool,
    pub(super) reference: bool,
    pub(super) tint_on: bool,
    pub(super) tint: [u8; 3],
    pub(super) folder: bool,
    pub(super) isolated: bool,
    pub(super) frame: Option<u32>,
    pub(super) parent: u32,
    pub(super) fill: Option<Fill>,
    pub(super) text: Option<TextLayer>,
    pub(super) rulers: Option<RulerLayer>,
    pub(super) correction: Option<Arc<Correction>>,
    pub(super) linked: Option<Linked>,
    pub(super) gives: bool,
    pub(super) guide: bool,
    pub(super) flats: Option<Arc<Flats>>,
    pub(super) decal: Option<Arc<Decal>>,
    pub(super) effects: Effects,
    pub(super) mask_id: u32,
    pub(super) mask_on: bool,
    pub(super) panel: u32,
}

impl Meta {
    pub(super) fn of(l: &Layer) -> Meta {
        Meta {
            uid: l.uid,
            name: l.name.clone(),
            shown: l.shown,
            opacity: l.opacity,
            mode: l.mode,
            clipped: l.clipped,
            keep_alpha: l.keep_alpha,
            lock_pixels: l.lock_pixels,
            lock_pos: l.lock_pos,
            reference: l.reference,
            tint_on: l.tint_on,
            tint: l.tint,
            folder: l.folder,
            isolated: l.isolated,
            frame: l.frame,
            parent: l.parent,
            fill: l.fill,
            text: l.text.clone(),
            rulers: l.rulers.clone(),
            correction: l.correction.clone(),
            linked: l.linked.clone(),
            gives: l.gives,
            guide: l.guide,
            flats: l.flats.clone(),
            decal: l.decal.clone(),
            effects: l.effects,
            mask_id: l.mask_id,
            mask_on: l.mask_on,
            panel: l.panel,
        }
    }
    /// Gives `l` these settings; it keeps its own uid.
    pub(super) fn put(&self, l: &mut Layer) {
        let Meta {
            uid: _,
            name,
            shown,
            opacity,
            mode,
            clipped,
            keep_alpha,
            lock_pixels,
            lock_pos,
            reference,
            tint_on,
            tint,
            folder,
            isolated,
            frame,
            parent,
            fill,
            text,
            rulers,
            correction,
            linked,
            gives,
            guide,
            flats,
            decal,
            effects,
            mask_id,
            mask_on,
            panel,
        } = self;
        l.name = name.clone();
        l.shown = *shown;
        l.opacity = *opacity;
        l.mode = *mode;
        l.clipped = *clipped;
        l.keep_alpha = *keep_alpha;
        l.lock_pixels = *lock_pixels;
        l.lock_pos = *lock_pos;
        l.reference = *reference;
        l.tint_on = *tint_on;
        l.tint = *tint;
        l.folder = *folder;
        l.isolated = *isolated;
        l.frame = *frame;
        l.parent = *parent;
        l.fill = *fill;
        l.text = text.clone();
        l.rulers = rulers.clone();
        l.correction = correction.clone();
        l.linked = linked.clone();
        l.gives = *gives;
        l.guide = *guide;
        l.flats = flats.clone();
        l.decal = decal.clone();
        l.effects = *effects;
        l.mask_id = *mask_id;
        l.mask_on = *mask_on;
        l.panel = *panel;
    }
    /// What the unsaved check looks at.
    pub(super) fn hash(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let Meta {
            uid,
            name,
            shown,
            opacity,
            mode,
            clipped,
            keep_alpha,
            lock_pixels,
            lock_pos,
            reference,
            tint_on,
            tint,
            folder,
            isolated,
            frame,
            parent,
            fill,
            text,
            rulers,
            correction,
            linked,
            gives,
            guide,
            flats,
            decal,
            effects,
            mask_id,
            mask_on,
            panel,
        } = self;
        (uid, name, shown, opacity.to_bits(), mode, clipped, keep_alpha, lock_pixels, lock_pos, reference).hash(h);
        (tint_on, tint, folder, isolated, frame, parent, fill, text, linked, effects, mask_id).hash(h);
        (mask_on, gives, guide, panel).hash(h);
        // A ruler has no hash of its own (its points are floats): what the file would hold stands for it.
        rulers.as_ref().map(|r| r.json().to_string()).hash(h);
        correction.as_ref().map(|c| c.mark()).hash(h);
        flats.as_ref().map(|f| f.mark()).hash(h);
        decal.as_ref().map(|d| d.mark()).hash(h);
    }
    /// The settings as saved. `parent` is the folder's place in the saved list; the mask is saved as a picture, and
    /// its number says there is one.
    pub(super) fn json(&self, parent: Option<usize>) -> Value {
        let Meta {
            uid: _,
            name,
            shown,
            opacity,
            mode,
            clipped,
            keep_alpha,
            lock_pixels,
            lock_pos,
            reference,
            tint_on,
            tint,
            folder,
            isolated,
            frame,
            parent: _,
            fill,
            text,
            rulers,
            correction,
            linked,
            gives,
            guide,
            flats,
            decal,
            effects,
            mask_id: _,
            mask_on,
            panel,
        } = self;
        json!({
            "name": name, "shown": shown, "opacity": opacity, "mode": mode, "clipped": clipped, "keep_alpha": keep_alpha,
            "lock_pixels": lock_pixels, "lock_pos": lock_pos, "reference": reference, "tint_on": tint_on, "tint": tint,
            "folder": folder, "isolated": isolated, "frame": frame, "parent": parent, "fill": fill.as_ref().map(Fill::json),
            "text": text.as_ref().map(super::text_layer::json), "rulers": rulers.as_ref().map(RulerLayer::json),
            "correction": correction.as_ref().map(|c| c.json()), "linked": linked, "gives": gives, "guide": guide,
            "flats": flats.as_ref().map(|f| f.json()), "decal": decal.as_deref(),
            "fx": (*effects != Effects::default()).then(|| effects.json()), "mask_on": mask_on, "panel": panel,
        })
    }
    /// The saved settings `m` of layer `uid`; what is missing (an older file) or wrong is as in a new layer.
    pub(super) fn read(uid: u32, m: &Value) -> Meta {
        let on = |key: &str, unset: bool| m[key].as_bool().unwrap_or(unset);
        Meta {
            uid,
            panel: m["panel"].as_u64().unwrap_or(0) as u32,
            name: m["name"].as_str().unwrap_or("Layer").to_string(),
            shown: on("shown", true),
            opacity: m["opacity"].as_f64().unwrap_or(1.0) as f32,
            mode: m["mode"].as_u64().unwrap_or(0) as u8,
            clipped: on("clipped", false),
            keep_alpha: on("keep_alpha", false),
            lock_pixels: on("lock_pixels", false),
            lock_pos: on("lock_pos", false),
            reference: on("reference", false),
            tint_on: on("tint_on", false),
            tint: serde_json::from_value(m["tint"].clone()).unwrap_or_else(|_| default_tint()),
            folder: on("folder", false),
            // Folders saved before pass through was there were all isolated: they keep their look.
            isolated: on("isolated", true),
            frame: m["frame"].as_u64().map(|ms| (ms as u32).clamp(*MS_RANGE.start(), *MS_RANGE.end())),
            // Saved as the folder's index; uids of a loaded stack are index + 1.
            parent: m["parent"].as_u64().map_or(0, |p| p as u32 + 1),
            fill: Fill::from_json(&m["fill"]),
            text: super::text_layer::from_json(&m["text"]),
            rulers: RulerLayer::from_json(&m["rulers"]),
            correction: Correction::from_json(&m["correction"]),
            linked: serde_json::from_value(m["linked"].clone()).ok(),
            gives: m["gives"].as_bool().unwrap_or(false),
            guide: m["guide"].as_bool().unwrap_or(false),
            flats: Flats::from_json(&m["flats"]),
            decal: serde_json::from_value(m["decal"].clone()).ok().map(Arc::new),
            effects: Effects::from_json(&m["fx"]),
            // Set with the mask's picture.
            mask_id: 0,
            mask_on: on("mask_on", true),
        }
    }
}
