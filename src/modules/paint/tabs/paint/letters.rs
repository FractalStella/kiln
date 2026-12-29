//! The Text and Panels tools: what is picked on the canvas, and how a change of it reaches its layer. The settings and the
//! canvas change `Letters::block` and `Letters::sheet`; `letter_sync` and `panel_sync` write them to the layer once a frame,
//! and take over what the layer has when something else changed it (undo). The drawing is `gfx/lettering`.
use super::layers::{self, TextLayer};
use super::{Doc, Paint, Tool};
use crate::gfx::lettering::layout::laid;
use crate::gfx::lettering::panels::Sheet;
use crate::gfx::lettering::styles::Style;
use crate::gfx::lettering::{Align, Block, Fit, Look, Pt, Warp, cut_at, draw, fonts};
use eframe::egui::{self, Pos2};

mod bubble_rows;
mod canvas;
mod font_picker;
mod panel_canvas;
mod panel_rows;
mod previews;
mod rows;
mod typing;

pub(super) use panel_rows::PANELS;
pub(super) use rows::TEXT;

/// The file with the styles the user keeps, for the whole app.
const STYLES: &str = "paint_text_styles.json";

/// The Text and Panels tools' state.
pub(super) struct Letters {
    /// The picked block as the settings show it; with none picked, what the next one starts with.
    pub(super) block: Block,
    /// The block as the layer had it when the two were last in step.
    seen: Option<Block>,
    /// The picked block: its layer's uid and its place in it.
    pub(super) at: Option<(u32, usize)>,
    /// The layer that was current last frame: coming to a text layer picks its block.
    looked: Option<u32>,
    typing: bool,
    /// The caret and the other end of the marked letters, as bytes of the words.
    caret: usize,
    anchor: usize,
    /// Where on its line the caret set out from, while it goes over lines.
    goal: Option<f32>,
    focus: bool,
    /// The next change is an undo step of its own.
    pub(super) fresh: bool,
    /// The size follows the canvas until it is set by hand.
    auto_size: bool,
    grip: Option<canvas::Grip>,
    /// The middle lines of the canvas a dragged block sits on.
    centred: [bool; 2],
    /// The main colour last frame: a new one goes to the picked letters.
    colour: [u8; 4],
    /// A font of the picked block was still being made when it was drawn.
    waiting: bool,
    mine: Option<Vec<Style>>,
    find: String,
    /// The last frame the list of fonts was open.
    listed: u64,
    previews: previews::Previews,
    /// The panels as the settings show them, or what the next page starts with.
    pub(super) sheet: Sheet,
    sheet_seen: Option<Sheet>,
    sheet_of: Option<u32>,
    pub(super) panel: Option<usize>,
    hold: Option<panel_canvas::Hold>,
    /// The canvas size the next page's measures were made for.
    sheet_size: (i32, i32),
    /// The current layer has none under it to draw on.
    lowest: bool,
    /// The user's own style (its place) that waits for a yes to be deleted.
    leaving: Option<usize>,
    /// The last change while typing was a setting, not words.
    styling: bool,
    /// What the settings asked for that needs the canvas.
    wants: Vec<Want>,
}

/// Something a button of the settings asks for, done where the canvas is at hand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Want {
    /// The panels of this layout (`panels::LAYOUTS`).
    Layout(usize),
    /// A selection round the picked panel.
    SelectPanel,
    /// A new layer under the panels with the picked panel selected.
    DrawInPanel,
    DeletePanel,
}

impl Default for Letters {
    fn default() -> Letters {
        Letters {
            block: Block::new([0.0; 2], Look::default()),
            seen: None,
            at: None,
            looked: None,
            typing: false,
            caret: 0,
            anchor: 0,
            goal: None,
            focus: false,
            fresh: true,
            auto_size: true,
            grip: None,
            centred: [false; 2],
            colour: [0; 4],
            waiting: false,
            mine: None,
            find: String::new(),
            listed: 0,
            previews: Default::default(),
            sheet: Sheet::default(),
            sheet_seen: None,
            sheet_of: None,
            panel: None,
            hold: None,
            sheet_size: (0, 0),
            lowest: false,
            leaving: None,
            styling: false,
            wants: vec![],
        }
    }
}

impl Letters {
    /// Forgets what is picked, for another canvas.
    pub(super) fn drop_pick(&mut self) {
        self.unpick();
        self.looked = None;
        (self.sheet_seen, self.sheet_of, self.panel, self.hold) = (None, None, None, None);
    }
    /// Lets go of the block. The next one starts with its look, its effects and its kind of bubble.
    fn unpick(&mut self) {
        (self.at, self.seen, self.typing, self.grip, self.waiting) = (None, None, false, None, false);
        let b = &mut self.block;
        let look = b.look().clone();
        *b = Block { words: String::new(), turn: 0.0, warp: Warp::None, bend: 0.0, ..std::mem::take(b) };
        b.spans.truncate(1);
        b.mend();
        b.restyle(0..0, |s| {
            s.look = look.clone();
            s.ruby.clear();
        });
        if let Fit::Width(_) = b.fit {
            b.fit = Fit::Free;
        }
        if let Some(b) = &mut b.bubble {
            b.stretch = [1.0; 2];
            b.tails.clear();
        }
    }
    fn pick(&mut self, uid: u32, n: usize) {
        (self.at, self.seen, self.typing, self.grip, self.waiting) = (Some((uid, n)), None, false, None, false);
        self.auto_size = false;
    }
    fn type_at(&mut self, caret: usize) {
        (self.typing, self.focus, self.fresh) = (true, true, true);
        (self.caret, self.anchor, self.goal) = (caret, caret, None);
    }
    /// The marked letters, as bytes of the words; empty when none are.
    fn marked(&self) -> std::ops::Range<usize> {
        if !self.typing {
            return 0..0;
        }
        let cut = |i: usize| {
            let i = i.min(self.block.words.len());
            (0..=i).rev().find(|i| self.block.words.is_char_boundary(*i)).unwrap_or(0)
        };
        cut(self.caret.min(self.anchor))..cut(self.caret.max(self.anchor))
    }
    /// Changes the look of the marked letters, or of the whole block.
    fn restyle(&mut self, change: impl Fn(&mut Look)) {
        let marked = self.marked();
        self.block.restyle(marked, |s| change(&mut s.look));
    }
    /// The look the settings show: that of the first marked letter, or of the one before the caret.
    fn look(&self) -> &Look {
        let at = if self.typing { (self.marked().start + usize::from(!self.marked().is_empty())).max(1) } else { 0 };
        self.block.spans.get(self.block.span_at(at)).map_or(self.block.look(), |s| &s.look)
    }
    /// Gives the block a bubble or takes it away, and sets the words for it.
    fn set_bubble(&mut self, bubble: Option<crate::gfx::lettering::bubble::Bubble>) {
        crate::gfx::lettering::layout::in_place(&mut self.block, |b| {
            if b.bubble.is_none() && bubble.is_some() {
                (b.align, b.fit) = (Align::Centre, Fit::Bubble);
            } else if b.bubble.is_some() && bubble.is_none() && b.fit == Fit::Bubble {
                b.fit = Fit::Free;
            }
            b.bubble = bubble;
        });
        self.block.at = self.block.at.map(f32::round);
    }
}

/// The text layer on top under a point of the picture, and what `find` finds in it.
fn topmost<T>(d: &Doc, find: impl Fn(&TextLayer) -> Option<T>) -> Option<(usize, T)> {
    (0..d.stack.list.len()).rev().find_map(|k| {
        let l = &d.stack.list[k];
        let t = l.text.as_ref().filter(|_| l.shown && !d.stack.hidden_by_folder(k))?;
        Some((k, find(t)?))
    })
}

impl Paint {
    /// The two tools' part of a canvas event; `inside` is whether a press may start on the canvas. True when used.
    pub(super) fn lettering_event(&mut self, e: &egui::Event, d: &mut Doc, inside: bool, mods: egui::Modifiers) -> bool {
        self.letter_event(e, d, inside, mods) || self.panel_event(e, d, inside, mods)
    }
    pub(super) fn lettering_cursor(&self, at: Pos2) -> Option<super::cursor::Look> {
        match self.tool {
            Tool::Text => self.letter_cursor(at),
            Tool::Panel => self.panel_cursor(at),
            _ => None,
        }
    }
    /// The two tools' part of Paint's fixed keys (input.rs). True when used.
    pub(super) fn lettering_key(&mut self, d: &mut Doc, key: egui::Key, shift: bool) -> bool {
        match self.tool {
            Tool::Text => self.letter_key(d, key, shift),
            Tool::Panel => self.panel_key(d, key),
            _ => false,
        }
    }
    fn letter_screen(&self, p: Pt) -> Pos2 {
        self.to_screen(p[0], p[1])
    }

    /// Every frame, before the canvas is drawn: brings the picked words and panels in step with their layers.
    pub(super) fn text_ui(&mut self, ctx: &egui::Context, d: &mut Doc) {
        let free = self.dialog.is_none() && self.live.is_none() && self.pick.xform.is_none();
        for want in std::mem::take(&mut self.text.wants) {
            self.panel_want(d, want);
        }
        if self.tool == Tool::Text {
            self.letter_pick_current(d);
            self.letter_sync(ctx, d);
            if self.text.typing && free {
                self.letter_typing(ctx, d);
            }
            self.letter_sync(ctx, d);
        } else {
            self.letter_leave(d);
            self.text.looked = None;
        }
        self.panel_tick(ctx, d);
        // With no words being typed each change of a setting is its own step, a slider drag one for the whole drag.
        if !self.text.typing && !ctx.input(|i| i.pointer.any_down()) {
            self.text.fresh = true;
        }
        if self.text.styling && !ctx.input(|i| i.pointer.any_down()) {
            // The next setting is a step of its own, and so are the next words.
            self.text.fresh = true;
        }
    }

    /// A text layer that becomes the current one has its block picked, so the settings show it.
    fn letter_pick_current(&mut self, d: &mut Doc) {
        let now = d.stack.list[d.stack.active].uid;
        if self.text.at.is_some_and(|(u, _)| u != now) {
            self.letter_leave(d);
        }
        if self.text.looked != Some(now) {
            self.text.looked = Some(now);
            let layer = &d.stack.list[d.stack.active];
            let count = layer.text.as_ref().filter(|_| layer.shown).map_or(0, |t| t.blocks.len());
            if count > 0 && self.text.at.is_none() {
                self.text.pick(now, count - 1);
            }
        }
    }

    /// Lets go of the picked block. One left with no words and no bubble goes, and its layer when nothing is left on it; the
    /// layer that is current stays current.
    fn letter_leave(&mut self, d: &mut Doc) {
        let Some((uid, _)) = self.text.at else { return };
        self.text.unpick();
        let back = d.stack.list[d.stack.active].uid;
        let place = |d: &Doc, uid: u32| d.stack.list.iter().position(|l| l.uid == uid);
        let Some(k) = place(d, uid) else { return };
        let Some(t) = &d.stack.list[k].text else { return };
        let empty = |b: &Block| b.blank() && b.bubble.is_none();
        if !t.blocks.iter().any(empty) {
            return;
        }
        let mut left = t.clone();
        left.blocks.retain(|b| !empty(b));
        d.stack.switch(&mut d.buf, k);
        if left.blank() {
            d.stack.remove(&mut d.buf);
        } else {
            d.stack.retext(&mut d.buf, left, true);
        }
        if let Some(k) = place(d, back) {
            d.stack.switch(&mut d.buf, k);
        }
        Self::mark_changed(d);
    }

    /// Writes the picked block to its layer when it changed here, or reads it when it changed there.
    fn letter_sync(&mut self, ctx: &egui::Context, d: &mut Doc) {
        let colour = self.paint_colour(1);
        let new_colour = std::mem::replace(&mut self.text.colour, colour) != colour;
        let t = &mut self.text;
        let Some((_, n)) = t.at else { return };
        let layer = &d.stack.list[d.stack.active];
        let Some(now) = layer.text.as_ref().and_then(|t| t.blocks.get(n)) else {
            t.unpick();
            return;
        };
        if t.seen.as_ref() != Some(now) {
            (t.block, t.seen) = (now.clone(), Some(now.clone()));
            (t.caret, t.anchor) = (cut_at(&t.block.words, t.caret), cut_at(&t.block.words, t.anchor));
        } else if new_colour && colour[3] > 0 {
            t.restyle(|l| l.ink = colour);
        }
        let coming = |b: &Block| b.spans.iter().any(|s| matches!(fonts::state(&s.look.font), fonts::State::Coming));
        if layer.lock_pos && t.block.at != now.at {
            t.block.at = now.at;
            self.status = "This layer's position is locked: unlock it in the Layers panel to move its words".into();
        }
        let changed = t.block != *now;
        let arrived = t.waiting && !coming(&t.block);
        if changed && layer.lock_pixels {
            t.block = now.clone();
            t.typing = false;
            self.status = "This text layer's pixels are locked: unlock it in the Layers panel to change its words".into();
            return;
        }
        // While typing, words are one step; a setting changed in between is its own, a slider drag one for the whole drag.
        let styled = t.typing && changed && t.block.words == now.words;
        if t.typing && changed && styled != t.styling {
            (t.styling, t.fresh) = (styled, true);
        }
        if changed || arrived {
            let Some(mut all) = layer.text.clone() else { return };
            all.blocks[n] = t.block.clone();
            t.seen = Some(t.block.clone());
            t.waiting = coming(&t.block);
            d.stack.retext(&mut d.buf, all, changed && std::mem::take(&mut t.fresh));
            Self::mark_changed(d);
        }
        if self.text.waiting {
            /// How soon to look again whether a font is ready.
            const AGAIN: std::time::Duration = std::time::Duration::from_millis(60);
            ctx.request_repaint_after(AGAIN);
        }
    }

    /// Starts a block at `p` of the picture and types in it: on a layer of its own, or with `join` on the current text layer.
    fn letter_new(&mut self, d: &mut Doc, p: Pt, second: bool, join: bool) {
        self.letter_leave(d);
        let ink = self.paint_colour(if second { 2 } else { 1 });
        let size = self.text.auto_size.then(|| layers::text_default_size(d.buf.w, d.buf.h));
        let mut b = self.text.block.clone();
        b.restyle(0..0, |s| {
            s.look.ink = if ink[3] > 0 { ink } else { s.look.ink };
            s.look.size = size.unwrap_or(s.look.size);
        });
        // The press is the middle of the first letter's height, as with a pen.
        let half = b.size() * 0.6;
        b.at = if b.bubble.is_some() {
            p
        } else if b.column {
            [p[0] + half, p[1]]
        } else {
            [p[0], p[1] - half]
        };
        b.at = b.at.map(f32::round);
        let here = &d.stack.list[d.stack.active];
        if let Some(mut t) = here.text.clone().filter(|_| join && !here.lock_pixels) {
            t.blocks.push(b);
            d.stack.retext(&mut d.buf, t, true);
        } else {
            d.stack.add_text(&mut d.buf, TextLayer::of(b));
        }
        let l = &d.stack.list[d.stack.active];
        let n = l.text.as_ref().map_or(0, |t| t.blocks.len().saturating_sub(1));
        self.text.pick(l.uid, n);
        self.text.looked = Some(l.uid);
        self.text.type_at(0);
        Self::mark_changed(d);
    }

    /// Takes the picked block away, and its layer when nothing else is on it.
    fn letter_delete(&mut self, d: &mut Doc) {
        let Some((_, n)) = self.text.at else { return };
        let Some(mut t) = d.stack.list[d.stack.active].text.clone().filter(|t| n < t.blocks.len()) else { return };
        self.text.unpick();
        t.blocks.remove(n);
        if t.blank() {
            d.stack.remove(&mut d.buf);
            self.text.looked = Some(d.stack.list[d.stack.active].uid);
        } else {
            d.stack.retext(&mut d.buf, t, true);
        }
        Self::mark_changed(d);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/letters/tests.rs"]
mod tests;
