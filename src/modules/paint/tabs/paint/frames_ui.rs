//! The Frames dock (UI plan 8.3): the frames of an animated canvas side by side, with their times, playing and the
//! onion skin. What a frame is lives in `layers/frames.rs`; the buttons run Paint's actions, so they follow the same
//! rules as its keys (an open transform is kept first, an open adjustment blocks them).
use super::*;
use crate::gfx::sprite_sheet::{Frames, MS, MS_RANGE};
use crate::project::assets::{Kind, Provided};
use crate::theme::{look, size};

/// The dock's name in the dock tree (`docks::PANELS`).
pub(super) const PANEL: &str = "frames";

/// The largest side of a frame's kept picture, in pixels: sharp enough to play on the canvas, small enough to keep
/// many.
const SHOT_SIDE: usize = 1024;
/// How strongly the frame before shows over the current one.
const ONION: u8 = 80;
/// A frame in the strip is as tall as the dock leaves, up to this many tall rows.
const CARD_ROWS_MAX: f32 = 4.0;
/// How many squares of the checkerboard fit across a card.
const CARD_CHECKS: f32 = 6.0;
/// The Library is offered an animation of up to this many pixels in all its frames: their pictures are kept, and made
/// again as they change, while Paint is open.
const LIBRARY_PIXELS: usize = 1 << 23;

/// The least height of the dock's body: the controls, one row of frames and its scroll bar.
pub(super) fn least_body() -> f32 {
    size::CONTROL + size::ROW_TALL + size::GAP_L + size::GAP_M * 2.0
}

/// A frame's picture, kept until what it shows changes.
struct Shot {
    doc: u32,
    uid: u32,
    /// Without the layers that show on every frame.
    alone: bool,
    key: u64,
    tex: egui::TextureHandle,
}

/// An animated canvas as the Library gets it.
struct Animation {
    w: u32,
    h: u32,
    ms: Vec<u32>,
    pictures: Vec<Arc<Vec<u8>>>,
}
impl Animation {
    fn frames(&self) -> Frames {
        Frames { w: self.w, h: self.h, pictures: self.pictures.iter().map(|p| p.to_vec()).collect(), ms: self.ms.clone() }
    }
}

/// Whether the Library gets `d`: it moves and is not too big to keep drawn.
fn for_library(d: &Doc) -> bool {
    let n = d.stack.playing().len();
    n > 0 && d.buf.w as usize * d.buf.h as usize * n <= LIBRARY_PIXELS
}

pub(super) struct FramesView {
    onion: bool,
    /// When playing started, in the interface's seconds; None while stopped.
    since: Option<f64>,
    shots: Vec<Shot>,
    /// The pass that made a shot last: one a pass, so a change to a long animation does not stop the drawing.
    made: u64,
    /// The canvas and frame that showed last (`frames_upkeep`).
    shown: (u32, u32),
    /// The animations by canvas, shared with what the Library holds so it always reads the latest.
    made_for_library: Arc<Mutex<HashMap<u32, Animation>>>,
    /// Each open canvas's frames drawn for it, by `Stack::shown_key`.
    drawn: HashMap<u32, HashMap<u64, Arc<Vec<u8>>>>,
    /// The state of each canvas's layers that `made_for_library` shows.
    given: HashMap<u32, u64>,
}
impl Default for FramesView {
    fn default() -> Self {
        FramesView {
            onion: true,
            since: None,
            shots: vec![],
            made: 0,
            shown: (0, 0),
            made_for_library: Arc::default(),
            drawn: HashMap::new(),
            given: HashMap::new(),
        }
    }
}

/// Runs the frame action `id`; false when it is not one.
pub(super) fn run(id: &str, s: &mut layers::Stack, b: &mut PixBuf) -> bool {
    match id {
        "new_frame" => s.add_frame(b),
        "copy_frame" => s.copy_frame(b),
        "delete_frame" => s.delete_frame(b),
        "frame_earlier" => s.move_frame(b, false),
        "frame_later" => s.move_frame(b, true),
        "next_frame" => s.step_frame(b, 1),
        "prev_frame" => s.step_frame(b, -1),
        _ => return false,
    }
    true
}

impl Paint {
    /// Every open animated canvas for the Library: its frames, their strip and its SpriteFrames. Only what they are
    /// called is made here; the pictures are the ones `animation_upkeep` made last, so a canvas joins once it has them.
    pub(super) fn animations_given(&self) -> Vec<Provided> {
        let Ok(made) = self.frames.made_for_library.lock() else { return vec![] };
        let mut ready: Vec<(u32, String)> =
            made.iter().map(|(id, a)| (*id, crate::util::text::pl(format!("{} × {}, {} frame(s)", a.w, a.h, a.pictures.len())))).collect();
        ready.sort_by_key(|(id, _)| *id);
        let item = |(id, detail): (u32, String)| {
            let made = self.frames.made_for_library.clone();
            Provided {
                source: actions::TAB.into(),
                kind: Kind::Tex,
                // The Library tells its items apart by their names.
                name: format!("Animation {id}"),
                detail,
                files: Arc::new(move || {
                    made.lock().ok().and_then(|m| m.get(&id).map(Animation::frames)).map_or(vec![], |f| f.files(&format!("sprite_{id}")))
                }),
            }
        };
        ready.into_iter().map(item).collect()
    }

    /// Draws the changed frames of the open canvases for the Library, one a pass, `current` first, and only between
    /// strokes, so painting never waits for it. An open adjustment or a lifted selection is not in the picture yet:
    /// they wait too. `current` is out of `canvases.docs` while Paint draws.
    pub(super) fn animation_upkeep(&mut self, ctx: &egui::Context, current: &Doc) {
        if ctx.input(|i| i.pointer.any_down()) || self.live.is_some() || self.pick.float.is_some() {
            return;
        }
        let docs = &self.canvases.docs;
        let open = |id: &u32| *id == current.id || docs.contains_key(id);
        let frames = &mut self.frames;
        let Ok(mut made) = frames.made_for_library.lock() else { return };
        made.retain(|id, _| open(id));
        frames.drawn.retain(|id, _| open(id));
        frames.given.retain(|id, _| open(id));
        let state = |d: &Doc| {
            use std::hash::Hasher;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            d.stack.revision(&d.buf, &mut h);
            h.finish()
        };
        let others = docs.values().filter(|d| d.id != current.id);
        let stale = std::iter::once(current).chain(others).map(|d| (d, state(d))).find(|(d, now)| frames.given.get(&d.id) != Some(now));
        let Some((d, now)) = stale else { return };
        if !for_library(d) {
            made.remove(&d.id);
            frames.drawn.remove(&d.id);
            frames.given.insert(d.id, now);
            return;
        }
        // Another canvas may be waiting behind this one.
        ctx.request_repaint();
        let playing = d.stack.playing();
        let keys: Vec<_> = playing.iter().map(|s| (s, d.stack.shown_key(&d.buf, s))).collect();
        let drawn = frames.drawn.entry(d.id).or_default();
        drawn.retain(|key, _| keys.iter().any(|k| k.1 == *key));
        if let Some((k, key)) = keys.iter().find(|k| !drawn.contains_key(&k.1)) {
            drawn.insert(*key, Arc::new(d.stack.shown_flat(&d.buf, k)));
        }
        let pictures: Vec<_> = keys.iter().filter_map(|k| drawn.get(&k.1).cloned()).collect();
        if pictures.len() == keys.len() {
            made.insert(d.id, Animation { w: d.buf.w as u32, h: d.buf.h as u32, ms: playing.iter().map(|s| s.ms).collect(), pictures });
            frames.given.insert(d.id, now);
        }
    }

    /// Why the wiggly layers of `d` stay still on the canvas, when they do: only the GPU stack moves them.
    pub(super) fn wiggle_still(&self, d: &Doc) -> Option<&'static str> {
        if !self.opts.gpu_drawing {
            return Some("Turn on GPU drawing to see it move here. Its GIF and sprite sheet move anyway");
        }
        d.stack.draw_plan(&d.buf).is_none().then_some(
            "It stays still here while a layer is clipped to one with a mask or effects, or a folder has a mask. Its GIF and sprite sheet move",
        )
    }
    /// Moves the wiggly layers of the canvases on screen on to the copy whose turn it is, and asks for the next one. Only
    /// while the window has focus, as every quiet animation.
    pub(super) fn wiggle_upkeep(&mut self, ctx: &egui::Context, current: &mut Doc) {
        let (time, focused) = ctx.input(|i| (i.time, i.focused));
        if !focused {
            return;
        }
        let at = (time * 1000.0) as u64;
        let every = u64::from(layers::WIGGLE_MS);
        let picture = (at / every % u64::from(layers::WIGGLE_PICTURES)) as u8;
        let mut moves = current.shown_on_gpu && current.stack.moves();
        current.stack.picture = picture;
        if self.board.board_on {
            for (id, _) in &self.board.board_rects {
                if let Some(d) = self.canvases.docs.get_mut(id) {
                    moves |= d.shown_on_gpu && d.stack.moves();
                    d.stack.picture = picture;
                }
            }
        }
        if moves {
            ctx.request_repaint_after(std::time::Duration::from_millis(every - at % every));
        }
    }

    pub(super) fn play_frames(&mut self, d: &Doc) {
        // Set to the time of the next drawing, which knows the clock.
        self.frames.since = if self.frames.since.is_none() && d.stack.frames().len() > 1 { Some(f64::NAN) } else { None };
    }

    /// Another frame showing changes the canvas's picture, however it came about (a click, a key, undo, the Layers
    /// panel): it is published like a stroke, so the layers saved beside it still make it.
    pub(super) fn frames_upkeep(&mut self, d: &Doc) {
        let now = (d.id, d.stack.frame_uid());
        let was = std::mem::replace(&mut self.frames.shown, now);
        if was.0 != now.0 {
            self.frames.since = None;
        } else if was.1 != now.1 {
            Self::mark_changed(d);
        }
        let list = &d.stack.list;
        self.frames.shots.retain(|s| s.doc == d.id && list.iter().any(|l| l.uid == s.uid));
    }

    /// The picture of frame `k` (an index in the layer list). An out of date one is given while it waits its turn.
    fn frame_shot(&mut self, ctx: &egui::Context, d: &Doc, k: usize, alone: bool) -> Option<egui::TextureHandle> {
        let uid = d.stack.list[k].uid;
        let key = d.stack.frame_key(&d.buf, k, alone);
        let at = self.frames.shots.iter().position(|s| (s.doc, s.uid, s.alone) == (d.id, uid, alone));
        if let Some(s) = at.map(|i| &self.frames.shots[i]) {
            if s.key == key {
                return Some(s.tex.clone());
            }
            // A stroke in progress changes its frame all the time: it is drawn again when the pointer is let go.
            if ctx.input(|i| i.pointer.any_down()) {
                return Some(s.tex.clone());
            }
        }
        let pass = ctx.cumulative_pass_nr();
        if self.frames.made == pass {
            ctx.request_repaint();
            return at.map(|i| self.frames.shots[i].tex.clone());
        }
        self.frames.made = pass;
        let px = d.stack.frame_flat(&d.buf, k, alone);
        let (tw, th, px) = ops::thumb(d.buf.w as usize, d.buf.h as usize, &px, SHOT_SIDE);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        // Hard pixels close up, smooth when small.
        let how = egui::TextureOptions { minification: egui::TextureFilter::Linear, ..egui::TextureOptions::NEAREST };
        let tex = ctx.load_texture(format!("paint_frame_{}_{uid}_{alone}", d.id), img, how);
        let shot = Shot { doc: d.id, uid, alone, key, tex: tex.clone() };
        match at {
            Some(i) => self.frames.shots[i] = shot,
            None => self.frames.shots.push(shot),
        }
        Some(tex)
    }

    /// A press on the canvas while the frames play stops them, and paints nothing. True when used.
    pub(super) fn frames_event(&mut self, e: &egui::Event, inside: bool) -> bool {
        inside && matches!(e, egui::Event::PointerButton { pressed: true, .. }) && self.frames.since.take().is_some()
    }

    /// Over the canvas: the frame playing now, or the onion skin.
    pub(super) fn frames_draw(&mut self, painter: &egui::Painter, d: &Doc) {
        let frames = d.stack.frames();
        if frames.len() < 2 {
            self.frames.since = None;
            return;
        }
        let ctx = painter.ctx().clone();
        let (w, h) = (d.buf.w as f32, d.buf.h as f32);
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| (pos2(u, v), self.to_screen(u * w, v * h)));
        let picture = |tex: &egui::TextureHandle, tint: Color32| {
            let mut m = egui::Mesh::with_texture(tex.id());
            m.vertices = corners.iter().map(|(uv, pos)| egui::epaint::Vertex { pos: *pos, uv: *uv, color: tint }).collect();
            m.indices = vec![0, 1, 2, 0, 2, 3];
            painter.add(egui::Shape::mesh(m));
        };
        if let Some(since) = self.frames.since {
            let now = ctx.input(|i| i.time);
            let since = if since.is_nan() { now } else { since };
            self.frames.since = Some(since);
            let (at, left) = layers::frame_due(&d.stack.frame_times(), ((now - since) * 1000.0) as u64);
            let Some(tex) = self.frame_shot(&ctx, d, frames[at], false) else { return };
            // The canvas under it shows the current frame: a plain ground hides it where this frame is clear.
            painter.add(egui::Shape::convex_polygon(corners.map(|c| c.1).to_vec(), crate::theme::DOCK, EStroke::NONE));
            picture(&tex, crate::theme::NO_TINT);
            ctx.request_repaint_after(std::time::Duration::from_millis(left));
            return;
        }
        let before = d.stack.frame_at().and_then(|f| frames.iter().position(|k| *k == f)).and_then(|at| at.checked_sub(1));
        // Its switch is in the dock: with that hidden, nothing of the animation shows on the canvas.
        if self.frames.onion
            && super::docks::family_open(&ctx, super::docks::FRAMES)
            && !d.stack.mask_view
            && let Some(k) = before
            && let Some(tex) = self.frame_shot(&ctx, d, frames[k], true)
        {
            picture(&tex, crate::theme::a(crate::theme::NO_TINT, ONION));
        }
    }

    pub(super) fn frames_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let frames = d.stack.frames();
        let now = d.stack.frame_at();
        let at = now.and_then(|f| frames.iter().position(|k| *k == f));
        ui.add_space(size::GAP_S);
        ui.horizontal(|ui| {
            ui.add_space(size::INSET);
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            let mut button = |ui: &mut egui::Ui, on: bool, glyph: &str, action: &'static crate::ui::actions::Action| {
                if crate::theme::icon_btn_if(ui, on, glyph, &actions::tip(action)).clicked() {
                    self.queued.push(action.id);
                }
            };
            let many = frames.len() > 1;
            let playing = self.frames.since.is_some();
            button(ui, many, if playing { "stop" } else { "play" }, &actions::PLAY_FRAMES);
            button(ui, true, "plus", &actions::NEW_FRAME);
            button(ui, true, "duplicate", &actions::COPY_FRAME);
            button(ui, at.is_some_and(|k| k > 0), "left", &actions::FRAME_EARLIER);
            button(ui, at.is_some_and(|k| k + 1 < frames.len()), "right", &actions::FRAME_LATER);
            button(ui, many, "delete", &actions::DELETE_FRAME);
            if !many {
                return;
            }
            crate::theme::icon_toggle(ui, &mut self.frames.onion, "onion", "Onion skin: show the frame before faintly");
            if let Some(f) = now {
                let ms = d.stack.list[f].frame.get_or_insert(MS);
                ui.add(crate::theme::drag_value(ms).range(MS_RANGE).suffix(" ms")).on_hover_text("How long this frame shows");
            }
        });
        if frames.is_empty() {
            super::docks::dock_hint(
                ui,
                "New frame turns this picture into the first frame of an animation. A full bottom layer stays behind every frame.",
            );
            return;
        }
        ui.add_space(size::GAP_S);
        let mut picked = None;
        crate::theme::bars_beside(ui);
        egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
            // The scroll bar lies under the cards.
            let tall = (ui.available_height() - size::GAP_L).clamp(size::ROW_TALL, size::ROW_TALL * CARD_ROWS_MAX);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                ui.add_space(size::INSET);
                for (n, k) in frames.iter().enumerate() {
                    if self.frame_card(ui, d, *k, n, tall, now == Some(*k)).clicked() {
                        picked = Some(*k);
                    }
                }
            });
        });
        if let Some(k) = picked {
            self.frames.since = None;
            // Another frame is another layer: an open transform is kept and an adjustment goes, or its preview would stay.
            self.settle(d);
            d.stack.show_frame(&mut d.buf, k);
        }
    }

    /// Frame `k`, the `n`th, in the strip: its picture over a checkerboard and its number in the corner.
    fn frame_card(&mut self, ui: &mut egui::Ui, d: &Doc, k: usize, n: usize, side: f32, current: bool) -> egui::Response {
        let name = &d.stack.list[k].name;
        let (r, resp) = crate::theme::kit::hand_drawn_selected(ui, vec2(side, side), Sense::click(), name, current);
        if !ui.is_rect_visible(r) {
            return resp;
        }
        let tex = self.frame_shot(ui.ctx(), d, k, false);
        crate::app::wallpaper::solid(ui, r, crate::app::wallpaper::Solid::Thumbnail);
        let p = ui.painter();
        crate::ui::canvas2d::checker_with(p, r, side / CARD_CHECKS, crate::theme::CONTROL, crate::theme::DOCK);
        if let Some(t) = tex {
            let fit = t.size_vec2() * (side / t.size_vec2().max_elem().max(1.0));
            let uv = ERect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            p.image(t.id(), ERect::from_center_size(r.center(), fit), uv, crate::theme::NO_TINT);
        }
        let state = look::State::of(&resp, current);
        let ink = state.ink();
        let number = p.layout_no_wrap((n + 1).to_string(), egui::FontId::proportional(crate::theme::text::SMALL), ink);
        let tag = ERect::from_min_size(r.left_top(), number.size() + vec2(size::GAP_S, 0.0));
        p.rect_filled(tag, 0.0, crate::theme::DOCK);
        p.galley(tag.min + vec2(size::GAP_S / 2.0, 0.0), number, ink);
        look::tile_edge(ui.painter(), r, state);
        resp.on_hover_text(format!("{name}, {} ms", d.stack.list[k].frame.unwrap_or(MS)))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/frames_ui/tests.rs"]
mod tests;
