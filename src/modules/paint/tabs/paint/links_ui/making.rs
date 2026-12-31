//! Canvases made from others and from nodes on the board: pages and covers, a canvas at the end of a wire, a copy of
//! what a node gives; their size, name and place.
use super::super::board::{HEAD as TAB, gap};
use super::super::dots::{Carries, Dot};
use super::super::dots_ui::DOT_OUT;
use super::super::links::{End, Way};
use super::super::*;
use super::Held;
use crate::gfx::booklet::pages::Role;

impl Paint {
    /// Makes a canvas of the picture a node gives.
    pub(super) fn copy_picture(&mut self, cx: &mut TabCtx, node: u32) {
        let Some(kind) = self.joined.links.node(node).map(|n| n.kind) else { return };
        let Some(out) = kind.gives().iter().position(|g| g.what == Carries::Picture) else { return };
        let Some(p) = self.picture_out(cx, End::Node(node), Dot::nth(out)) else {
            self.status = kind.spec().wants.into();
            return;
        };
        let tags = cx.shared.texture(p.id).map(|t| t.tags);
        let name = crate::util::text::numbered_name(&format!("{} copy", p.name), " ", |n| cx.shared.textures.iter().any(|t| t.name == n));
        let id = self.add_tex(cx, &name, p.w as i32, p.h as i32, p.rgba.to_vec());
        if let Some(tags) = tags {
            cx.shared.set_texture_tags(id, tags);
        }
    }

    /// Where a canvas `size` large goes when it is joined to `beside`: at `place`, where its wire was let go, else next
    /// to it, with the pages after it moved on.
    fn place_joined(&mut self, from: u32, beside: u32, way: Way, size: egui::Vec2, place: Option<Pos2>) -> [i32; 2] {
        let right = way.goes_out() != self.joined.links.right_to_left;
        if let Some(p) = place {
            // Its pin is where the wire was let go.
            let pin = vec2(DOT_OUT, TAB * 0.5) / self.view.zoom;
            let x = if right { p.x + pin.x } else { p.x - size.x - pin.x };
            return [x as i32, (p.y + pin.y) as i32];
        }
        // The end of a booklet may be a closed canvas, which has no place on the board.
        let Some(r) = self.board_rect(beside).or_else(|| self.board_rect(from)) else { return [0, 0] };
        let space = gap(size.x);
        let x = if right { r.right() + space } else { r.left() - space - size.x };
        let new = ERect::from_min_size(pos2(x, r.top()), size);
        if self.board.board_rects.iter().any(|(_, r)| r.intersects(new)) {
            let by = (size.x + space) * if right { 1.0 } else { -1.0 };
            let chain = self.joined.links.chain(beside);
            for id in chain.into_iter().filter(|id| *id != beside) {
                let on = self.board_rect(id).is_some_and(|o| (o.center().x > r.center().x) == right);
                if let Some(p) = self.board.board_pos.get_mut(&id).filter(|_| on) {
                    p[0] += by as i32;
                }
            }
        }
        [x as i32, r.top() as i32]
    }

    /// Puts a canvas that is not on the board yet there, joined, and goes to it.
    fn join_canvas(&mut self, id: u32, size: egui::Vec2, at: [i32; 2]) {
        self.board.board_pos.insert(id, at);
        self.board.board_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), size)));
        self.select_tex(id);
    }

    /// The name of a canvas made at `end` from canvas `from`: the next number of its name, or for a cover the name with
    /// that. What a node made of nothing has no canvas: its canvas is called what the node is.
    pub(super) fn name_after(&self, cx: &TabCtx, end: End, from: u32, role: Role) -> String {
        use crate::util::text::{next_name, numbered_name, unnumbered};
        let ending = |role: Role| match role {
            Role::Page | Role::Double => None,
            Role::Cover => Some(" cover"),
            Role::BackCover => Some(" back cover"),
        };
        let taken = |n: &str| cx.shared.textures.iter().any(|t| t.name == n);
        let Some(own) = cx.shared.texture(from).map(|t| t.name.as_str()) else {
            return numbered_name(&self.end_name(end, cx), " ", taken);
        };
        // The page after "Sketch cover" is one of "Sketch".
        let name = ending(self.joined.links.role(from)).and_then(|e| unnumbered(own).strip_suffix(e)).unwrap_or(own);
        match ending(role) {
            Some(e) => numbered_name(&format!("{}{e}", unnumbered(name)), " ", taken),
            None => next_name(name, taken),
        }
    }

    pub(super) fn add_page(&mut self, cx: &mut TabCtx, from: u32, way: Way, role: Role, place: Option<Pos2>) {
        let Some(t) = cx.shared.texture(from) else { return };
        let single = if self.joined.links.role(from) == Role::Double { t.w.div_ceil(2) } else { t.w };
        let (w, h, tags) = (if role == Role::Double { single * 2 } else { single }, t.h, t.tags);
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        if w > most {
            self.status = format!("A double page would be {w} px wide, and this graphics card takes {most} at most");
            return;
        }
        let name = self.name_after(cx, End::Canvas(from), from, role);
        let chain = self.joined.links.chain(from);
        let (beside, way) = match role {
            Role::Cover => (chain[0], Way::In),
            Role::BackCover => (chain[chain.len() - 1], Way::Out),
            _ => (from, way),
        };
        let size = vec2(w as f32, h as f32);
        let at = self.place_joined(from, beside, way, size, place);
        let id = cx.shared.add_texture(&name, w, h, vec![u8::MAX; w as usize * h as usize * 4]);
        self.canvases.own.insert(id);
        cx.shared.set_texture_tags(id, tags);
        let links = self.joined.edit();
        links.insert(beside, id, way);
        links.set_role(id, role);
        self.join_canvas(id, size, at);
    }

    /// The size of a canvas made from the dot `held`, and the canvas its tags come from: the canvas of the dot, the
    /// picture a node gives or takes, else the current canvas.
    fn size_for(&self, cx: &TabCtx, held: Held) -> Option<(u32, u32, u32)> {
        let picture = match held.end {
            End::Canvas(id) => return cx.shared.texture(id).map(|t| (t.w, t.h, id)),
            End::Node(_) if held.way.goes_out() => self.picture_out(cx, held.end, held.dot),
            End::Node(_) => {
                let into = self.joined.links.arrows.iter().filter(|a| a.to == held.end);
                into.filter_map(|a| self.picture_out(cx, a.from, a.out)).next()
            }
        };
        let current = || self.canvases.cur.and_then(|id| cx.shared.texture(id)).map(|t| (t.w, t.h, t.id));
        picture.map(|p| (p.w, p.h, p.id)).or_else(current)
    }

    /// Makes a canvas for the dot `held` and wires the two together, unless it is to be `blank`. One that takes a
    /// picture starts white, one that gives a picture starts clear, so it covers nothing where it goes.
    pub(super) fn add_canvas(&mut self, cx: &mut TabCtx, held: Held, place: Option<Pos2>, blank: bool) {
        let Some((w, h, like)) = self.size_for(cx, held) else { return };
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        if w.max(h) > most {
            self.status = format!("A canvas would be {w} x {h} px, and this graphics card takes {most} at most");
            return;
        }
        let tags = cx.shared.texture(like).map(|t| t.tags);
        let name = self.name_after(cx, held.end, like, Role::Page);
        let fill = if held.way.goes_out() { u8::MAX } else { 0 };
        let id = cx.shared.add_texture(&name, w, h, vec![fill; w as usize * h as usize * 4]);
        self.canvases.own.insert(id);
        if let Some(tags) = tags {
            cx.shared.set_texture_tags(id, tags);
        }
        if blank {
            // As one from the New canvas window: it goes with its tab when nothing was drawn on it.
            self.canvases.fresh.insert(id);
            if place.is_none() {
                // No page of the canvas it was asked from, so it moves none: the board gives it a free place.
                self.select_tex(id);
                return;
            }
        }
        let size = vec2(w as f32, h as f32);
        let at = match held.end {
            End::Canvas(beside) => self.place_joined(beside, beside, held.way, size, place),
            End::Node(n) => {
                let Some(r) = self.joined.links.node(n).map(|n| self.node_board_rect(n)) else { return };
                let out = held.way.goes_out();
                let beside = if out { r.right() + gap(size.x) } else { r.left() - gap(size.x) };
                let p = place.unwrap_or(pos2(beside, r.top()));
                [(if out { p.x } else { p.x - size.x }) as i32, p.y as i32]
            }
        };
        if !blank {
            match self.wire_to(held, End::Canvas(id), None) {
                Ok(new) => self.joined.rewire(None, Some(new)),
                Err(why) => self.status = why,
            }
        }
        self.join_canvas(id, size, at);
    }

    pub(super) fn open_joined(&mut self, cx: &TabCtx, id: u32, held: Held, place: Option<Pos2>) {
        let Some(size) = cx.shared.texture(id).map(|t| vec2(t.w as f32, t.h as f32)) else { return };
        let at = match held.end {
            End::Canvas(beside) => self.place_joined(beside, beside, held.way, size, place),
            End::Node(n) => {
                let Some(r) = self.joined.links.node(n).map(|n| self.node_board_rect(n)) else { return };
                let p = place.unwrap_or(pos2(r.left() - gap(size.x), r.top()));
                [(p.x - size.x) as i32, p.y as i32]
            }
        };
        match self.wire_to(held, End::Canvas(id), None) {
            Ok(new) => self.joined.rewire(None, Some(new)),
            Err(why) => self.status = why,
        }
        self.join_canvas(id, size, at);
    }
}
