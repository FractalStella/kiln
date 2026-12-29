//! The booklet preview: the joined canvases as a printed booklet on a table, in place of the canvas. A page turns with the
//! pointer that drags it, a click or an arrow key turns it over. `gfx::booklet` bends and draws the paper.
use super::booklet::Book;
use super::*;
use crate::gfx::booklet::pages::{self, Face, Role};
use crate::gfx::booklet::paper::{Booklet, HEIGHT, Mesh};
use crate::gfx::booklet::render::{Look, Printed, Renderer, Skin};
use crate::gfx::gfx3d::camera::Cam;
use crate::theme::{self, kit, size};
use crate::ui::background::{self, Pending};
use glam::{Vec2, Vec3};

/// How long a page takes to turn, in seconds.
const TURN_TIME: f32 = 0.7;
/// How far a page is ahead of the next one when several turn, as a part of a turn, and less when there are many.
const APART: f32 = 0.16;
const APART_ALL: f32 = 1.5;
/// The pictures of all pages are kept this small, those near the open pages this large.
const SMALL: u32 = 512;
const SHARP: u32 = 2048;
/// The leaves on each side of the open pages that are kept sharp.
const NEAR: usize = 2;
/// How many pictures are made ready at a time.
const AT_ONCE: usize = 3;
/// The camera: how it looks down, how wide it sees, and the room it leaves round the open booklet.
const PITCH: f32 = 1.05;
const PITCHES: [f32; 2] = [0.2, 1.5];
/// How near and how far a pinch takes the camera, within its planes.
const DISTANCES: [f32; 2] = [0.2, 50.0];
const FOV: f32 = 0.6;
const ROOM: f32 = 1.3;
const SLIDER_W: f32 = 180.0;
/// The part of a page from the fold a drag counts from at least: nearer, a small move would turn it all the way.
const HOLD_FROM: f32 = 0.35;

/// The preview's place in Paint: asked for by the action, made by the next frame.
#[derive(Default)]
pub(super) struct Slot {
    pub(super) open: bool,
    shown: Option<Preview>,
}

struct Preview {
    book: Book,
    /// The canvases it was made from and their revisions: it is made again when they change.
    made_from: Vec<(u32, u32)>,
    faces: Vec<Face>,
    /// A page's width over its height.
    shape: f32,
    /// How far each leaf has turned, and how many are turned once they rest.
    turns: Vec<f32>,
    turned: usize,
    hold: Option<Hold>,
    cam: Cam,
    /// The camera follows the size of the view until it is moved by hand.
    fitted: bool,
    gloss: bool,
    renderer: Renderer,
    small: Vec<Option<Skin>>,
    sharp: HashMap<usize, Skin>,
    /// Pictures on their way: the page's place in the book, and whether it is the sharp one.
    loading: Vec<(usize, bool, Option<Pending<Option<Printed>>>)>,
}

/// A leaf held by the pointer.
struct Hold {
    leaf: usize,
    /// Where on the page it is held, from the fold, as a part of the page's width.
    at: f32,
}

/// Moves the leaves towards `turned` of them being over, each a little after the one before; `held` stays in the hand.
/// True while something moves.
fn advance(turns: &mut [f32], turned: usize, held: Option<usize>, dt: f32) -> bool {
    let n = turns.len();
    let goal = |i: usize| if i < turned { 1.0 } else { 0.0 };
    let going = (0..n).filter(|i| turns[*i] != goal(*i)).count();
    let apart = APART.min(APART_ALL / going.max(1) as f32);
    let step = dt / TURN_TIME;
    // Forward the first leaf leads, backward the last one, so no leaf passes through another.
    for i in 0..n {
        if Some(i) != held && turns[i] < goal(i) {
            let most = if i == 0 || turns[i - 1] >= 1.0 { 1.0 } else { turns[i - 1] - apart };
            turns[i] = (turns[i] + step).min(most).max(turns[i]);
        }
    }
    for i in (0..n).rev() {
        if Some(i) != held && turns[i] > goal(i) {
            let least = if i + 1 == n || turns[i + 1] <= 0.0 { 0.0 } else { turns[i + 1] + apart };
            turns[i] = (turns[i] - step).max(least).min(turns[i]);
        }
    }
    (0..n).any(|i| turns[i] != goal(i))
}

/// How far a leaf held `at` from the fold has turned when the hand is `x` from it, both in page widths along the way of
/// reading.
fn turn_at(at: f32, x: f32) -> f32 {
    (x / at.abs().max(HOLD_FROM)).max(-1.0).min(1.0).acos() / std::f32::consts::PI
}

/// What the open pages are called: "Pages 4–5 of 12".
fn place(faces: usize, turned: usize) -> String {
    match pages::showing(faces, turned) {
        [Some(a), Some(b)] => format!("Pages {}–{} of {faces}", a + 1, b + 1),
        [a, b] => format!("Page {} of {faces}", a.or(b).map_or(0, |f| f + 1)),
    }
}

impl Preview {
    fn new(gpu: &Gpu, book: Book, made_from: Vec<(u32, u32)>, at: usize) -> Preview {
        let roles: Vec<Role> = book.sheets.iter().map(|s| s.role).collect();
        let faces = pages::faces(&roles);
        let first = book.sheets.iter().find(|s| s.role != Role::Double).or(book.sheets.first());
        let shape = first.map_or(1.0, |s| s.w as f32 / s.h.max(1) as f32 * if s.role == Role::Double { 0.5 } else { 1.0 });
        let turned = faces.iter().position(|f| f.is_some_and(|(k, _)| k == at)).map_or(0, pages::turned_to);
        let leaves = faces.len() / 2;
        Preview {
            shape,
            turns: (0..leaves).map(|i| if i < turned { 1.0 } else { 0.0 }).collect(),
            turned,
            hold: None,
            cam: Cam::default(),
            fitted: true,
            gloss: true,
            renderer: Renderer::new(gpu),
            small: book.sheets.iter().map(|_| None).collect(),
            sharp: HashMap::new(),
            loading: vec![],
            faces,
            book,
            made_from,
        }
    }

    fn turn_to(&mut self, turned: usize) {
        self.turned = turned.min(self.turns.len());
    }

    /// To the pages at the right or the left: the right goes on in a booklet read from left to right.
    fn turn_side(&mut self, right: bool) {
        self.turn_to(if right != self.book.right_to_left { self.turned + 1 } else { self.turned.saturating_sub(1) });
    }

    fn can_turn(&self, right: bool) -> bool {
        if right != self.book.right_to_left { self.turned < self.turns.len() } else { self.turned > 0 }
    }

    fn booklet(&self) -> Booklet<'_> {
        Booklet { faces: &self.faces, turns: &self.turns, shape: self.shape, right_to_left: self.book.right_to_left }
    }

    /// The pages that are sharp now: those on and around the open ones.
    fn near(&self) -> Vec<usize> {
        let leaves = self.turned.saturating_sub(NEAR)..(self.turned + NEAR).min(self.turns.len());
        let mut out: Vec<usize> = self.faces[leaves.start * 2..leaves.end * 2].iter().flatten().map(|f| f.0).collect();
        out.dedup();
        out
    }

    /// Makes pictures ready a few at a time: first every page small, then the open ones sharp.
    fn load(&mut self, gpu: &Gpu) {
        let near = self.near();
        self.sharp.retain(|k, _| near.contains(k));
        for (k, sharp, mut slot) in std::mem::take(&mut self.loading) {
            match background::done(&mut slot) {
                None => self.loading.push((k, sharp, slot)),
                // A picture that could not be made stays as it is: blank, or small.
                Some(made) => {
                    let Some(skin) = made.flatten().map(|p| self.renderer.skin(gpu, &p)) else { continue };
                    if !sharp {
                        self.small[k] = Some(skin);
                    } else if near.contains(&k) {
                        self.sharp.insert(k, skin);
                    }
                }
            }
        }
        let large = |k: &usize| self.book.sheets[*k].w.max(self.book.sheets[*k].h) > SMALL;
        let wanted = near
            .iter()
            .map(|k| (*k, false))
            .chain((0..self.small.len()).map(|k| (k, false)))
            .chain(near.iter().filter(|k| large(k)).map(|k| (*k, true)))
            .filter(|(k, sharp)| if *sharp { !self.sharp.contains_key(k) } else { self.small[*k].is_none() });
        for (k, sharp) in wanted.collect::<Vec<_>>() {
            if self.loading.len() >= AT_ONCE {
                break;
            }
            if self.loading.iter().any(|(a, b, _)| (*a, *b) == (k, sharp)) {
                continue;
            }
            let s = &self.book.sheets[k];
            let (w, h, rgba) = (s.w, s.h, s.rgba.clone());
            let side = if sharp { SHARP } else { SMALL };
            self.loading.push((k, sharp, Some(background::start(move || Printed::new(w, h, &rgba, side)))));
        }
    }

    /// The camera that sees the whole open booklet in a view this wide for its height.
    fn fit(&mut self, aspect: f32) {
        let half = (FOV * 0.5).tan();
        let tall = HEIGHT * 0.5 * PITCH.sin();
        let wide = HEIGHT * self.shape / aspect.max(0.1);
        let dist = tall.max(wide) * ROOM / half + HEIGHT * 0.5 * PITCH.cos();
        self.cam = Cam::orbit_about(Vec3::ZERO, 0.0, PITCH, dist, FOV, 0.05, 100.0);
        self.fitted = true;
    }

    /// Where the pointer is over the table, in page widths from the fold along the way of reading; None beside the
    /// booklet when `inside`.
    fn on_table(&self, p: Pos2, rect: ERect, inside: bool) -> Option<f32> {
        let at = (p - rect.center()) / (rect.size() * 0.5);
        let (from, along) = self.cam.ray(Vec2::new(at.x, -at.y), rect.width() / rect.height());
        if along.y > -0.01 {
            return None;
        }
        let hit = from - along * (from.y / along.y);
        let booklet = self.booklet();
        let x = (hit.x - booklet.fold()) / (HEIGHT * self.shape) * if self.book.right_to_left { -1.0 } else { 1.0 };
        let pages = if self.turned == 0 {
            0.0..=1.0
        } else if self.turned == self.turns.len() {
            -1.0..=0.0
        } else {
            -1.0..=1.0
        };
        (!inside || (pages.contains(&x) && hit.z.abs() <= HEIGHT * 0.5)).then_some(x)
    }

    fn pointer(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: ERect) {
        let ctx = ui.ctx();
        let hover = resp.hover_pos().and_then(|p| self.on_table(p, rect, true));
        let space = ctx.input(|i| i.key_down(egui::Key::Space));
        if resp.drag_started_by(egui::PointerButton::Primary)
            && !space
            && let Some(x) = ctx.input(|i| i.pointer.press_origin()).and_then(|p| self.on_table(p, rect, true))
        {
            // The page under the hand comes along: the next one from the far side, the last turned one from the near side.
            let leaf = if x > 0.0 { Some(self.turned) } else { self.turned.checked_sub(1) };
            self.hold = leaf.filter(|l| *l < self.turns.len()).map(|leaf| Hold { leaf, at: x });
        }
        if let Some(Hold { leaf, at }) = self.hold {
            let to = resp.interact_pointer_pos().and_then(|p| self.on_table(p, rect, false)).map(|x| turn_at(at, x));
            if let Some(to) = to {
                let most = if leaf == 0 { 1.0 } else { self.turns[leaf - 1] };
                let least = self.turns.get(leaf + 1).copied().unwrap_or(0.0);
                self.turns[leaf] = to.min(most).max(least);
            }
            if resp.drag_stopped() || !resp.dragged() {
                // Let go, it falls to the side it is nearer to, or was thrown to.
                let speed = ctx.input(|i| i.pointer.velocity().x) * if self.book.right_to_left { -1.0 } else { 1.0 };
                const THROWN: f32 = 300.0;
                let over = if speed.abs() > THROWN { speed < 0.0 } else { self.turns[leaf] > 0.5 };
                self.turn_to(if over { leaf + 1 } else { leaf });
                self.hold = None;
            }
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if resp.dragged_by(egui::PointerButton::Middle) || (space && resp.dragged()) {
            let d = resp.drag_delta();
            self.cam.pan(d.x, d.y, rect.height());
            self.fitted = false;
        } else if resp.dragged() {
            let d = resp.drag_delta();
            self.cam.orbit(d.x, d.y);
            self.cam.pitch = self.cam.pitch.max(PITCHES[0]).min(PITCHES[1]);
            self.fitted = false;
        } else if let Some(x) = hover {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
            if resp.clicked() {
                self.turn_to(if x > 0.0 { self.turned + 1 } else { self.turned.saturating_sub(1) });
            }
        }
        if resp.hovered() {
            // As on the canvas: a wheel zooms, a touchpad's slide moves the view and its pinch zooms.
            let scroll = crate::ui::touchpad::Scroll::of(ctx);
            let pinch = ctx.input(|i| i.zoom_delta());
            if scroll.wheel != 0.0 || scroll.pan != egui::Vec2::ZERO || pinch != 1.0 {
                self.cam.zoom(scroll.wheel);
                self.cam.dist = (self.cam.dist / pinch).max(DISTANCES[0]).min(DISTANCES[1]);
                self.cam.pan(scroll.pan.x, scroll.pan.y, rect.height());
                self.fitted = false;
            }
        }
    }

    fn view(&mut self, ui: &mut egui::Ui, gpu: &Gpu, rs: &egui_wgpu::RenderState) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let resp = kit::name(ui, resp, "Booklet: drag a page to turn it");
        if self.fitted {
            self.fit(rect.width() / rect.height().max(1.0));
        }
        self.pointer(ui, &resp, rect);
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        if advance(&mut self.turns, self.turned, self.hold.as_ref().map(|h| h.leaf), dt) {
            ui.ctx().request_repaint();
        }
        self.load(gpu);
        let mesh: Mesh = self.booklet().mesh();
        let ppp = ui.ctx().pixels_per_point();
        let pixels = ((rect.width() * ppp).round() as u32, (rect.height() * ppp).round() as u32);
        let look = Look { table: theme::BAR, gloss: if self.gloss { 1.0 } else { 0.0 } };
        let (small, sharp) = (&self.small, &self.sharp);
        let id = self.renderer.draw(gpu, rs, pixels, &self.cam, &mesh, look, |k| sharp.get(&k).or(small.get(k)?.as_ref()));
        ui.painter().image(id, rect, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
    }

    /// The bar over the preview. True when it is to close.
    fn bar(&mut self, ui: &mut egui::Ui, right_to_left: &mut bool) -> bool {
        let close = Cell::new(false);
        let roles: Vec<Role> = self.book.sheets.iter().map(|s| s.role).collect();
        let blanks = pages::blanks_added(&roles);
        let this = std::cell::RefCell::new(self);
        let left = |ui: &mut egui::Ui| {
            if theme::btn_icon(ui, "close", "Close preview (Esc)").clicked() {
                close.set(true);
            }
        };
        let centre = |ui: &mut egui::Ui| {
            let mut p = this.borrow_mut();
            let arrow = |ui: &mut egui::Ui, p: &mut Preview, right: bool| {
                let tip = if right != p.book.right_to_left { "Next page" } else { "Previous page" };
                let tip = actions::BOOKLET_KEYS.tip(tip, if right { "page_right" } else { "page_left" });
                if theme::icon_btn_if(ui, p.can_turn(right), if right { "right" } else { "left" }, &tip).clicked() {
                    p.turn_side(right);
                }
            };
            arrow(ui, &mut p, false);
            let (leaves, rtl) = (p.turns.len(), p.book.right_to_left);
            // The slider lies the way the booklet is read.
            let shown = |turned: usize| if rtl { leaves - turned } else { turned };
            let mut at = shown(p.turned);
            let slider = kit::Slider::new(&mut at, 0..=leaves).show_value(false);
            if ui.add_sized([SLIDER_W, size::CONTROL], slider).on_hover_text("Turn to a page").changed() {
                p.turn_to(shown(at.min(leaves)));
            }
            arrow(ui, &mut p, true);
            theme::fact(ui, "booklet_page", place(p.faces.len(), p.turned));
        };
        let right = |ui: &mut egui::Ui| {
            let mut p = this.borrow_mut();
            if theme::icon_btn(ui, "fit", &actions::tip(&actions::FIT)).clicked() {
                p.fitted = true;
            }
            kit::switch(ui, &mut p.gloss, "Glossy", "Glossy or matt paper");
            let ways = [(false, "Left to right", "Read from left to right"), (true, "Right to left", "Read from right to left, as manga")];
            theme::segmented(ui, right_to_left, &ways);
            if blanks > 0 {
                let text = crate::util::text::pl(format!("{blanks} blank page(s)"));
                theme::hint(ui, &text).on_hover_text("A sheet of paper folds into four pages, so blank ones fill the last");
            }
        };
        let slots = theme::Slots { left: Some(Box::new(left)), centre: Some(Box::new(centre)), right: Some(Box::new(right)) };
        theme::module_bar_slots(ui, "paint_booklet_bar", slots);
        close.get()
    }

    fn keys(&mut self, ctx: &egui::Context) -> bool {
        if theme::esc(ctx) {
            return true;
        }
        if theme::keys_taken(ctx) {
            return false;
        }
        let keys = &actions::BOOKLET_KEYS;
        for (id, right) in [("page_left", false), ("page_right", true)] {
            if keys.take(ctx, id) {
                self.turn_side(right);
            }
        }
        if keys.take(ctx, "page_first") {
            self.turn_to(0);
        }
        if keys.take(ctx, "page_last") {
            self.turn_to(self.turns.len());
        }
        false
    }
}

impl Paint {
    /// Opens the preview of the current canvas's booklet, or closes it.
    pub(super) fn toggle_preview(&mut self) {
        if self.preview.open || !self.booklet_of_current().is_empty() {
            self.preview.open = !self.preview.open;
            crate::ui::files::repaint();
        } else {
            self.status = NO_BOOKLET.into();
        }
    }

    /// Paint's tab while the preview is open; false when it is not.
    pub(super) fn preview_tab(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) -> bool {
        // Keys and Undo are about a canvas nobody sees now; only the action that opened the preview closes it.
        if self.preview.open {
            self.wanted_history = None;
            let mut asked = std::mem::take(&mut self.queued);
            let all = asked.len();
            asked.retain(|id| *id != actions::FIT.id);
            if asked.len() < all
                && let Some(p) = &mut self.preview.shown
            {
                p.fitted = true;
            }
            if asked.contains(&actions::PREVIEW_BOOKLET.id) {
                self.preview.open = false;
            } else if !asked.is_empty() {
                crate::modules::notify(crate::modules::Level::Info, "Close the booklet preview to work on the canvas");
            }
        }
        if !self.preview.open || self.booklet_of_current().is_empty() {
            self.preview.open = false;
            if let Some(mut p) = self.preview.shown.take() {
                p.renderer.free(cx.rs);
            }
            return false;
        }
        let ctx = ui.ctx().clone();
        let mut doc = self.sync(cx);
        let chain = self.booklet_of_current();
        let made_from: Vec<(u32, u32)> = chain.iter().filter_map(|id| Some((*id, cx.shared.texture(*id)?.rev))).collect();
        let mut shown = match self.preview.shown.take() {
            Some(p) if p.made_from == made_from => p,
            old => {
                if let Some(mut p) = old {
                    p.renderer.free(cx.rs);
                }
                let at = chain.iter().position(|id| Some(*id) == self.canvases.cur).unwrap_or(0);
                Preview::new(&self.gpu, self.book(cx, doc.as_ref(), self.booklet_of_current(), String::new()), made_from, at)
            }
        };
        let mut right_to_left = self.joined.links.right_to_left;
        shown.book.right_to_left = right_to_left;
        let mut close = shown.bar(ui, &mut right_to_left);
        if right_to_left != self.joined.links.right_to_left {
            self.joined.edit().right_to_left = right_to_left;
        }
        close |= self.dialog.is_none() && shown.keys(&ctx);
        self.status_bar(ui, None, None);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| shown.view(ui, cx.gpu, cx.rs));
        self.dialogs(&ctx, cx, &mut doc);
        if let Some(d) = doc.as_mut() {
            self.flush_aids(d);
        }
        self.park(&mut doc);
        self.preview.shown = Some(shown);
        self.preview.open = !close;
        true
    }

    /// The button that opens the preview, on the tool bar while the canvases lie side by side.
    pub(super) fn preview_button(&mut self, ui: &mut egui::Ui) {
        let ready = !self.booklet_of_current().is_empty();
        let tip = if ready { actions::tip(&actions::PREVIEW_BOOKLET) } else { NO_BOOKLET.to_string() };
        if theme::icon_btn_if(ui, ready, "booklet", &tip).clicked() {
            self.queued.push(actions::PREVIEW_BOOKLET.id);
        }
    }
}

const NO_BOOKLET: &str = "Join this canvas to another one to preview them as a booklet";

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/booklet_ui/tests.rs"]
mod tests;
