use super::*;

impl Rig2d {
    pub(super) fn pick_stack(&self, w: V2) -> Vec<Id> {
        let (Some(doc), Some(pose)) = (self.doc.as_ref(), self.pose.as_ref()) else { return vec![] };
        let mut out = vec![];
        for (id, verts) in self.layer_world.iter().rev() {
            if self.node_locked(*id) || pose.nodes.get(*id).is_none_or(|n| n.hidden || n.eff_alpha < 0.04) {
                continue;
            }
            let Some(l) = doc.layer(*id) else { continue };
            let (tris, uvs) = (l.tris(), l.uvs());
            let hit = tris.chunks_exact(3).any(|tri| {
                let (Some(&p0), Some(&p1), Some(&p2)) =
                    (verts.get(tri[0] as usize), verts.get(tri[1] as usize), verts.get(tri[2] as usize))
                else {
                    return false;
                };
                let d = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1]);
                if d.abs() < 1e-9 {
                    return false;
                }
                let l1 = ((p1[1] - p2[1]) * (w[0] - p2[0]) + (p2[0] - p1[0]) * (w[1] - p2[1])) / d;
                let l2 = ((p2[1] - p0[1]) * (w[0] - p2[0]) + (p0[0] - p2[0]) * (w[1] - p2[1])) / d;
                let l3 = 1.0 - l1 - l2;
                if l1 < 0.0 || l2 < 0.0 || l3 < 0.0 {
                    return false;
                }
                let uv = |k: u32| [uvs[k as usize * 2], uvs[k as usize * 2 + 1]];
                let (u0, u1, u2) = (uv(tri[0]), uv(tri[1]), uv(tri[2]));
                l.pick.hit(l1 * u0[0] + l2 * u1[0] + l3 * u2[0], l1 * u0[1] + l2 * u1[1] + l3 * u2[1])
            });
            if hit {
                out.push(*id);
            }
        }
        out
    }
    pub(super) fn smart_pick(&self, p: Pos2, w: V2) -> Option<Id> {
        let st = self.pick_stack(w);
        let first = st.first().copied();
        let again = self.multi.last_click.get().is_some_and(|q| q.distance(p) < 6.0);
        match (again, self.sel) {
            (true, Sel::Node(cur)) => match st.iter().position(|x| *x == cur) {
                Some(i) => st.get(i + 1).or(st.first()).copied(),
                None => first,
            },
            _ => first,
        }
    }
    fn outline(&self, id: Id) -> Vec<(V2, V2)> {
        let (Some(doc), Some((_, v))) = (self.doc.as_ref(), self.layer_world.iter().find(|(i, _)| *i == id)) else { return vec![] };
        let Some(l) = doc.layer(id) else { return vec![] };
        let mut cnt: HashMap<(u32, u32), u32> = HashMap::new();
        for t in l.tris().chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *cnt.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        cnt.into_iter().filter(|(_, c)| *c == 1).filter_map(|((a, b), _)| Some((*v.get(a as usize)?, *v.get(b as usize)?))).collect()
    }
    fn tag(painter: &egui::Painter, at: Pos2, text: &str, col: Color32) {
        let g = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(crate::theme::text::BODY), Color32::WHITE);
        let r = Rect::from_min_size(at, g.size()).expand2(vec2(6.0, 3.0));
        painter.rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(14, 12, 10, 225));
        painter.rect_stroke(r, 3.0, Stroke::new(1.0, col), egui::StrokeKind::Inside);
        painter.galley(at, g, Color32::WHITE);
    }
    pub(super) fn smart_overlay(&self, painter: &egui::Painter, origin: Pos2, hover: Option<Pos2>) {
        let Some(doc) = &self.doc else { return };
        let Some(p) = hover else { return };
        let name = |id: Id| doc.nodes.get(id).map_or(String::new(), |n| crate::gfx::rig2d::rig::display_name(&n.name).to_string());
        let ember = accent();
        if let Some(d) = &self.drag {
            let txt = match d {
                Drag::Move { t, w0, .. } => {
                    let w = self.s2w(origin, p);
                    let _ = t;
                    Some(format!("move  {:+.0}, {:+.0} px", w[0] - w0[0], w[1] - w0[1]))
                }
                Drag::Rot { t, .. } => Some(format!("rotate  {:.1}°", self.cur_val(*t, Chan::Rot))),
                Drag::Scale { t, .. } => Some(format!("scale  {:.2}x", self.cur_val(*t, Chan::Sx))),
                _ => None,
            };
            if let Some(t) = txt {
                Self::tag(painter, p + vec2(18.0, 14.0), &t, ember);
            }
            return;
        }
        if !matches!(self.tool, Tool::Select) || self.space {
            return;
        }
        if let (Sel::Node(id), true) = (self.sel, self.sel_count() < 2) {
            if let Some((o, r, s)) = self.node_handles(origin, id) {
                for (q, label) in [(r, "drag: rotate"), (s, "drag: scale"), (o, "drag: move")] {
                    if q.distance(p) < 11.0 {
                        painter.circle_stroke(q, 13.0, Stroke::new(2.0, Color32::WHITE));
                        Self::tag(painter, p + vec2(18.0, 14.0), label, ember);
                        return;
                    }
                }
            }
        }
        if self.show_bones {
            if let Some(b) = self.hit_bone(origin, p) {
                let n = doc
                    .bones
                    .iter()
                    .find(|x| x.id == b)
                    .map_or("bone".to_string(), |x| crate::gfx::rig2d::rig::display_name(&x.name).to_string());
                Self::tag(painter, p + vec2(18.0, 14.0), &format!("bone: {n}"), Color32::from_rgb(63, 184, 168));
                return;
            }
        }
        let w = self.s2w(origin, p);
        let st = self.pick_stack(w);
        let Some(next) = self.smart_pick(p, w) else { return };
        let selected = matches!(self.sel, Sel::Node(c) if c == next);
        if !selected {
            let col = Color32::from_rgba_unmultiplied(255, 255, 255, 170);
            for (a, b) in self.outline(next) {
                painter.line_segment([self.w2s(origin, a), self.w2s(origin, b)], Stroke::new(1.5, col));
            }
        }
        let below = st.len().saturating_sub(1);
        let txt = match (selected, below) {
            (true, 0) => return,
            (true, _) => format!("{} - click again for the layer below", name(next)),
            (false, 0) => name(next),
            (false, n) => format!("{}  (+{n} below: click again to dig)", name(next)),
        };
        Self::tag(painter, p + vec2(18.0, 14.0), &txt, if selected { ember } else { Color32::from_gray(150) });
    }
}
