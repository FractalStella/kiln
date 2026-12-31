//! What each tool draws with: the Brush tool's library brush, the smooth eraser's own brush, and the size and tip of
//! every tool that stamps pixels or draws shapes. Every change of brush goes through here, so the brush is the one
//! record of what a brush stroke does: Dither, Clone stamp and Healing brush are what their brush paints
//! (`live::Paints`), not tools of their own.
use super::tools::{Tool, brush_or_soft, brush_with_pictures};
use crate::gfx::brush::{kiln, model::Brush};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The size and tip shape of a tool that stamps hard pixels or draws a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tip {
    pub size: i32,
    /// A round tip; off is square.
    pub round: bool,
}

impl Default for Tip {
    fn default() -> Self {
        Tip { size: 1, round: false }
    }
}

impl Tip {
    /// The tip a tool starts with: the eraser is bigger than a one-pixel pencil.
    fn first(tool: Tool) -> Tip {
        match tool {
            Tool::Eraser => Tip { size: ERASER_SIZE, round: false },
            Tool::Flats => Tip { size: SCRIBBLE_SIZE, round: true },
            _ => Tip::default(),
        }
    }
}

/// The pixel eraser's first size.
const ERASER_SIZE: i32 = 8;
/// The first width of a scribble: it needs no aim, only to be seen.
const SCRIBBLE_SIZE: i32 = 16;

/// See the file's doc.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolKit {
    /// The Brush tool's brush: any library brush.
    #[serde(serialize_with = "brush_with_pictures", deserialize_with = "brush_or_soft")]
    brush: Brush,
    /// The smooth eraser's own brush (card 140).
    #[serde(serialize_with = "brush_with_pictures", deserialize_with = "brush_or_soft")]
    eraser: Brush,
    /// Each pixel or shape tool's own size and tip; a tool not listed has `Tip::first`.
    tips: BTreeMap<Tool, Tip>,
    /// Settings changed on a library brush since it was picked, by uuid (QA-0088): coming back to it finds them again.
    tweaks: BTreeMap<String, Brush>,
    /// The new stored version of the current brush, when the Brushes module changed it while Paint holds changes to
    /// it (QA-0241): offered, never forced.
    #[serde(skip)]
    changed_outside: Option<Brush>,
    /// The brush in use before a pinned brush was picked, for the Brush button to go back to.
    #[serde(skip)]
    before_pin: Option<String>,
    /// Locked brush settings: the brush settings sections that keep their values when another brush is picked.
    locked: Vec<String>,
}

impl Default for ToolKit {
    fn default() -> Self {
        ToolKit {
            brush: kiln::default_brush(),
            eraser: kiln::default_brush(),
            tips: BTreeMap::new(),
            tweaks: BTreeMap::new(),
            changed_outside: None,
            before_pin: None,
            locked: vec![],
        }
    }
}

impl ToolKit {
    /// The Brush tool's brush.
    pub fn brush(&self) -> &Brush {
        &self.brush
    }

    /// The brush `tool` draws with: the smooth eraser has its own, every other tool reads the Brush tool's (the
    /// Lasso fill takes its opacity and steadiness).
    pub fn brush_for(&self, tool: Tool) -> &Brush {
        if tool == Tool::Eraser { &self.eraser } else { &self.brush }
    }

    /// The brush `tool` draws with, to change its settings. Changes stay on it until another brush is picked, then
    /// wait in `tweaks` for its return.
    pub fn brush_for_mut(&mut self, tool: Tool) -> &mut Brush {
        if tool == Tool::Eraser { &mut self.eraser } else { &mut self.brush }
    }

    pub fn tip(&self, tool: Tool) -> Tip {
        self.tips.get(&tool).copied().unwrap_or_else(|| Tip::first(tool))
    }

    pub fn tip_mut(&mut self, tool: Tool) -> &mut Tip {
        self.tips.entry(tool).or_insert_with(|| Tip::first(tool))
    }

    /// Makes `b` the Brush tool's brush. The brush being left keeps its changed settings, so coming back to it finds
    /// them again; one back to how it is stored keeps nothing (QA-0088). `stored` finds a brush as it is stored.
    pub fn pick(&mut self, b: Brush, stored: &dyn Fn(&str) -> Option<Brush>) {
        let left = std::mem::replace(&mut self.brush, kiln::default_brush());
        let kept = if self.locked.is_empty() { None } else { Some(left.clone()) };
        match stored(&left.uuid) {
            Some(original) if original == left => drop(self.tweaks.remove(&left.uuid)),
            Some(_) => drop(self.tweaks.insert(left.uuid.clone(), left)),
            None => {}
        }
        self.brush = self.tweaks.get(&b.uuid).cloned().unwrap_or(b);
        if let Some(kept) = kept {
            self.brush.keep_locked(&kept, &self.locked);
        }
        if self.changed_outside.as_ref().is_some_and(|c| c.uuid != self.brush.uuid) {
            self.changed_outside = None;
        }
    }

    /// Whether the brush settings section `sec` is locked.
    pub fn is_locked(&self, sec: &str) -> bool {
        self.locked.iter().any(|s| s == sec)
    }

    /// Locks or unlocks the brush settings section `sec`: while locked, other brushes picked keep its values.
    pub fn lock(&mut self, sec: &str, on: bool) {
        self.locked.retain(|s| s != sec);
        if on {
            self.locked.push(sec.to_string());
        }
    }

    /// Picks the pinned brush `b`. `from_unpinned` is true when the brush in use is not a pinned one: it is kept for
    /// `back_from_pin`.
    pub fn pick_pinned(&mut self, b: Brush, from_unpinned: bool, stored: &dyn Fn(&str) -> Option<Brush>) {
        if from_unpinned {
            self.before_pin = Some(self.brush.uuid.clone());
        }
        self.pick(b, stored);
    }

    /// Goes back to the brush in use before the pinned ones, or the default brush.
    pub fn back_from_pin(&mut self, stored: &dyn Fn(&str) -> Option<Brush>) {
        let back = self.before_pin.take().and_then(|id| stored(&id)).unwrap_or_else(kiln::default_brush);
        self.pick(back, stored);
    }

    /// Puts the Brush tool's brush back to how it is stored, forgetting its changes.
    pub fn reset(&mut self, stored: &dyn Fn(&str) -> Option<Brush>) {
        if let Some(original) = stored(&self.brush.uuid) {
            self.tweaks.remove(&original.uuid);
            self.brush = original;
            self.changed_outside = None;
        }
    }

    /// Whether the Brush tool's brush differs from how it is stored.
    pub fn edited(&self, stored: &dyn Fn(&str) -> Option<Brush>) -> bool {
        stored(&self.brush.uuid).is_some_and(|b| !b.same_as(&self.brush))
    }

    /// The library changed the stored brush `before` into `now`. The current brush follows it unless Paint holds
    /// changes to it, which stay, with the new version offered (`changed_outside`, QA-0241).
    pub fn stored_changed(&mut self, before: &Brush, now: Brush) {
        if self.brush.uuid != now.uuid || *before == now {
            return;
        }
        if self.brush == *before {
            self.brush = now;
            self.changed_outside = None;
        } else {
            self.changed_outside = Some(now);
        }
    }

    /// The Brushes module's new version of the current brush, while Paint holds changes to it.
    pub fn changed_outside(&self) -> Option<&Brush> {
        self.changed_outside.as_ref().filter(|c| c.uuid == self.brush.uuid)
    }

    /// Takes the Brushes module's version of the current brush, dropping Paint's changes to it.
    pub fn take_changed_outside(&mut self) {
        if let Some(b) = self.changed_outside.take().filter(|c| c.uuid == self.brush.uuid) {
            self.tweaks.remove(&b.uuid);
            self.brush = b;
        }
    }

    /// The brush `uuid` with the changes made to it here, if it has any or is the current one.
    pub fn held(&self, uuid: &str) -> Option<&Brush> {
        if self.brush.uuid == uuid { Some(&self.brush) } else { self.tweaks.get(uuid) }
    }

    /// The current brush was stored as `b` (saved over itself, or as a new brush): it is now the stored version.
    pub fn saved(&mut self, b: Brush) {
        self.tweaks.remove(&b.uuid);
        self.changed_outside = None;
        self.brush = b;
    }

    /// The brush `uuid` was deleted from the library: its changes go, and the Brush tool draws with the default
    /// brush if it was the current one.
    pub fn deleted(&mut self, uuid: &str) {
        self.tweaks.remove(uuid);
        if self.brush.uuid == uuid {
            self.brush = kiln::default_brush();
            self.changed_outside = None;
        }
    }

    /// The kit a Paint state saved before the kit holds (`state.json`): its brushes and sizes lived in `opts`, its
    /// changed brushes in `brush_tweaks`. The pencil's size and tip were shared by the shape tools.
    pub fn from_old_state(state: &serde_json::Value) -> ToolKit {
        let opts = &state["opts"];
        let brush = |key: &str| opts.get(key).and_then(|v| brush_or_soft(v.clone()).ok());
        let number = |key: &str| opts.get(key).and_then(|v| v.as_i64()).map(|n| n as i32);
        let switch = |key: &str| opts.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
        let mut kit = ToolKit::default();
        if let Some(b) = brush("brush") {
            kit.brush = b;
        }
        if let Some(b) = brush("eraser_brush") {
            kit.eraser = b;
        }
        let pixel = Tip { size: number("size").unwrap_or(1), round: switch("round") };
        for t in [Tool::Pencil, Tool::Line, Tool::Shape] {
            kit.tips.insert(t, pixel);
        }
        kit.tips.insert(Tool::Eraser, Tip { size: number("eraser_size").unwrap_or(ERASER_SIZE), round: switch("eraser_round") });
        kit.tweaks = serde_json::from_value(state["brush_tweaks"].clone()).unwrap_or_default();
        kit
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/tool_kit/tests.rs"]
mod tests;
