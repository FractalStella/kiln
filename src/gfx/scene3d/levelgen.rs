use super::*;
use crate::ui::window;
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GenKind {
    Dungeon,
    Cave,
    Maze,
    Arena,
}
#[derive(Clone, Debug)]
pub struct GenOpts {
    pub open: bool,
    pub kind: GenKind,
    pub seed: u64,
    pub w: usize,
    pub h: usize,
    pub cell: f32,
    pub height: f32,
    pub wall: f32,
    pub rooms: usize,
    pub room_min: usize,
    pub room_max: usize,
    pub loops: f32,
    pub corridor: usize,
    pub fill: f32,
    pub ceiling: bool,
    pub lights: bool,
    pub spawn: bool,
    plan: Option<(u64, Plan)>,
    edit: Option<Plan>,
}
impl Default for GenOpts {
    fn default() -> Self {
        GenOpts {
            open: false,
            kind: GenKind::Dungeon,
            seed: 1,
            w: 40,
            h: 40,
            cell: 2.0,
            height: 3.0,
            wall: 0.25,
            rooms: 9,
            room_min: 3,
            room_max: 8,
            loops: 0.2,
            corridor: 1,
            fill: 0.46,
            ceiling: true,
            lights: true,
            spawn: true,
            plan: None,
            edit: None,
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub w: usize,
    pub h: usize,
    pub f: Vec<Vec<bool>>,
    pub rooms: Vec<(usize, usize, usize, usize)>,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, a: usize, b: usize) -> usize {
        if b <= a { a } else { a + (self.next() % (b - a + 1) as u64) as usize }
    }
    fn f(&mut self) -> f32 {
        (self.next() % 1_000_000) as f32 / 1_000_000.0
    }
}

impl GenOpts {
    fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        (
            self.kind as u8,
            self.seed,
            self.w,
            self.h,
            self.rooms,
            self.room_min,
            self.room_max,
            (self.loops * 100.0) as u32,
            self.corridor,
            (self.fill * 100.0) as u32,
        )
            .hash(&mut s);
        s.finish()
    }
    pub fn plan(&mut self) -> &Plan {
        if let Some(e) = &self.edit {
            return e;
        }
        let k = self.key();
        if self.plan.as_ref().is_none_or(|p| p.0 != k) {
            self.plan = Some((k, make_plan(self)));
        }
        &self.plan.as_ref().unwrap().1
    }
}

pub fn make_plan(o: &GenOpts) -> Plan {
    let (w, h) = (o.w.clamp(8, 200), o.h.clamp(8, 200));
    let mut r = Rng(o.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut p = Plan { w, h, f: vec![vec![false; w]; h], rooms: vec![] };
    let carve = |p: &mut Plan, x0: usize, z0: usize, x1: usize, z1: usize| {
        for z in z0.min(z1)..=z0.max(z1) {
            for x in x0.min(x1)..=x0.max(x1) {
                if x > 0 && z > 0 && x + 1 < p.w && z + 1 < p.h {
                    p.f[z][x] = true;
                }
            }
        }
    };
    match o.kind {
        GenKind::Dungeon => {
            let (mn, mx) = (o.room_min.max(2), o.room_max.max(o.room_min.max(2)));
            for _ in 0..o.rooms * 30 {
                if p.rooms.len() >= o.rooms {
                    break;
                }
                let (rw, rh) = (r.range(mn, mx), r.range(mn, mx));
                if rw + 3 >= w || rh + 3 >= h {
                    continue;
                }
                let (x, z) = (r.range(1, w - rw - 2), r.range(1, h - rh - 2));
                if p.rooms.iter().any(|q| x <= q.0 + q.2 + 1 && q.0 <= x + rw + 1 && z <= q.1 + q.3 + 1 && q.1 <= z + rh + 1) {
                    continue;
                }
                p.rooms.push((x, z, rw, rh));
                carve(&mut p, x, z, x + rw - 1, z + rh - 1);
            }
            let c: Vec<(usize, usize)> = p.rooms.iter().map(|q| (q.0 + q.2 / 2, q.1 + q.3 / 2)).collect();
            let n = c.len();
            let d = |a: usize, b: usize| (c[a].0 as i64 - c[b].0 as i64).abs() + (c[a].1 as i64 - c[b].1 as i64).abs();
            let mut edges = vec![];
            let mut inn = vec![false; n];
            if n > 0 {
                inn[0] = true;
            }
            for _ in 1..n {
                let mut best = None;
                for a in 0..n {
                    if !inn[a] {
                        continue;
                    }
                    for b in 0..n {
                        if inn[b] {
                            continue;
                        }
                        let e = d(a, b);
                        if best.is_none_or(|(_, _, be)| e < be) {
                            best = Some((a, b, e));
                        }
                    }
                }
                if let Some((a, b, _)) = best {
                    inn[b] = true;
                    edges.push((a, b));
                }
            }
            for a in 0..n {
                for b in a + 1..n {
                    if !edges.contains(&(a, b)) && !edges.contains(&(b, a)) && r.f() < o.loops * 0.25 {
                        edges.push((a, b));
                    }
                }
            }
            let cw = o.corridor.max(1) - 1;
            for (a, b) in edges {
                let ((x0, z0), (x1, z1)) = (c[a], c[b]);
                if r.f() < 0.5 {
                    carve(&mut p, x0, z0, x1, z0 + cw);
                    carve(&mut p, x1, z0, x1 + cw, z1);
                } else {
                    carve(&mut p, x0, z0, x0 + cw, z1);
                    carve(&mut p, x0, z1, x1, z1 + cw);
                }
            }
        }
        GenKind::Cave => {
            for z in 1..h - 1 {
                for x in 1..w - 1 {
                    p.f[z][x] = r.f() > o.fill;
                }
            }
            for _ in 0..5 {
                let g = p.f.clone();
                for z in 1..h - 1 {
                    for x in 1..w - 1 {
                        let mut walls = 0;
                        for dz in -1i32..=1 {
                            for dx in -1i32..=1 {
                                if !g[(z as i32 + dz) as usize][(x as i32 + dx) as usize] {
                                    walls += 1;
                                }
                            }
                        }
                        p.f[z][x] = walls < 5;
                    }
                }
            }
            let mut lab = vec![vec![0usize; w]; h];
            let mut best = (0, 0);
            let mut id = 0;
            for z in 0..h {
                for x in 0..w {
                    if p.f[z][x] && lab[z][x] == 0 {
                        id += 1;
                        let mut st = vec![(x, z)];
                        let mut n = 0;
                        lab[z][x] = id;
                        while let Some((cx, cz)) = st.pop() {
                            n += 1;
                            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                                let (nx, nz) = ((cx as i32 + dx) as usize, (cz as i32 + dz) as usize);
                                if nx < w && nz < h && p.f[nz][nx] && lab[nz][nx] == 0 {
                                    lab[nz][nx] = id;
                                    st.push((nx, nz));
                                }
                            }
                        }
                        if n > best.1 {
                            best = (id, n);
                        }
                    }
                }
            }
            for z in 0..h {
                for x in 0..w {
                    p.f[z][x] = lab[z][x] == best.0 && best.0 > 0;
                }
            }
            for _ in 0..200 {
                if p.rooms.len() >= o.rooms {
                    break;
                }
                let (x, z) = (r.range(2, w - 3), r.range(2, h - 3));
                if (z - 1..=z + 1).all(|zz| (x - 1..=x + 1).all(|xx| p.f[zz][xx]))
                    && !p.rooms.iter().any(|q| q.0.abs_diff(x) + q.1.abs_diff(z) < 8)
                {
                    p.rooms.push((x - 1, z - 1, 3, 3));
                }
            }
        }
        GenKind::Maze => {
            let (mw, mh) = ((w - 1) / 2, (h - 1) / 2);
            let mut seen = vec![vec![false; mw]; mh];
            let mut st = vec![(0usize, 0usize)];
            seen[0][0] = true;
            p.f[1][1] = true;
            while let Some(&(cx, cz)) = st.last() {
                let mut nb = vec![];
                for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (cx as i32 + dx, cz as i32 + dz);
                    if nx >= 0 && nz >= 0 && (nx as usize) < mw && (nz as usize) < mh && !seen[nz as usize][nx as usize] {
                        nb.push((nx as usize, nz as usize));
                    }
                }
                if nb.is_empty() {
                    st.pop();
                    continue;
                }
                let (nx, nz) = nb[r.range(0, nb.len() - 1)];
                seen[nz][nx] = true;
                p.f[nz * 2 + 1][nx * 2 + 1] = true;
                p.f[cz + nz + 1][cx + nx + 1] = true;
                st.push((nx, nz));
            }
            for _ in 0..((w * h) as f32 * o.loops * 0.05) as usize {
                let (x, z) = (r.range(1, w - 2), r.range(1, h - 2));
                if !p.f[z][x] && ((p.f[z][x - 1] && p.f[z][x + 1]) || (p.f[z - 1][x] && p.f[z + 1][x])) {
                    p.f[z][x] = true;
                }
            }
            p.rooms.push((1, 1, 1, 1));
            p.rooms.push((((mw - 1) * 2 + 1), ((mh - 1) * 2 + 1), 1, 1));
        }
        GenKind::Arena => {
            carve(&mut p, 1, 1, w - 2, h - 2);
            p.rooms.push((1, 1, w - 2, h - 2));
            for _ in 0..o.rooms * 2 {
                let (bw, bh) = (r.range(1, 3), r.range(1, 3));
                let (x, z) = (r.range(3, w - bw - 4), r.range(3, h - bh - 4));
                for zz in z..z + bh {
                    for xx in x..x + bw {
                        p.f[zz][xx] = false;
                    }
                }
                let (mx, mz) = (w - 1 - x - bw + 1, h - 1 - z - bh + 1);
                for zz in mz..(mz + bh).min(h - 1) {
                    for xx in mx..(mx + bw).min(w - 1) {
                        p.f[zz][xx] = false;
                    }
                }
            }
        }
    }
    p
}

pub fn plan_boxes(p: &Plan, c: f32, height: f32, t: f32, ceiling: bool) -> [Vec<Mat4>; 3] {
    let (ox, oz) = (-(p.w as f32) * c * 0.5, -(p.h as f32) * c * 0.5);
    let at = |x: f32, z: f32| (ox + x * c, oz + z * c);
    let bx = |x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32| {
        Mat4::from_cols(
            Vec3::new(x1 - x0, 0.0, 0.0).extend(0.0),
            Vec3::new(0.0, y1 - y0, 0.0).extend(0.0),
            Vec3::new(0.0, 0.0, z1 - z0).extend(0.0),
            Vec3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5).extend(1.0),
        )
    };
    let fl = |x: usize, z: usize| z < p.h && x < p.w && p.f[z][x];
    let (mut floor, mut walls, mut ceil) = (vec![], vec![], vec![]);
    for z in 0..p.h {
        let mut x = 0;
        while x < p.w {
            if !fl(x, z) {
                x += 1;
                continue;
            }
            let s = x;
            while fl(x, z) {
                x += 1;
            }
            let (a, z0) = at(s as f32, z as f32);
            let (b, z1) = at(x as f32, z as f32 + 1.0);
            floor.push(bx(a, b, -t, 0.0, z0, z1));
            if ceiling {
                ceil.push(bx(a, b, height, height + t, z0, z1));
            }
        }
    }
    for z in 0..=p.h {
        for side in [false, true] {
            let mut x = 0;
            while x < p.w {
                let edge = |x: usize| {
                    let a = z > 0 && fl(x, z - 1);
                    let b = fl(x, z);
                    if side { a && !b } else { b && !a }
                };
                if !edge(x) {
                    x += 1;
                    continue;
                }
                let s = x;
                while x < p.w && edge(x) {
                    x += 1;
                }
                let (a, zz) = at(s as f32, z as f32);
                let (b, _) = at(x as f32, z as f32);
                let zc = zz + if side { t * 0.5 } else { -t * 0.5 };
                walls.push(bx(a - t, b + t, 0.0, height, zc - t * 0.5, zc + t * 0.5));
            }
        }
    }
    for x in 0..=p.w {
        for side in [false, true] {
            let mut z = 0;
            while z < p.h {
                let edge = |z: usize| {
                    let a = x > 0 && fl(x - 1, z);
                    let b = fl(x, z);
                    if side { a && !b } else { b && !a }
                };
                if !edge(z) {
                    z += 1;
                    continue;
                }
                let s = z;
                while z < p.h && edge(z) {
                    z += 1;
                }
                let (xx, a) = at(x as f32, s as f32);
                let (_, b) = at(x as f32, z as f32);
                let xc = xx + if side { t * 0.5 } else { -t * 0.5 };
                walls.push(bx(xc - t * 0.5, xc + t * 0.5, 0.0, height, a - t, b + t));
            }
        }
    }
    [floor, walls, ceil]
}

impl BuildTab {
    pub(super) fn generator_window(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        if !self.lgen.open {
            return;
        }
        let mut open = true;
        let mut build = false;
        window::Window::new("Generate a level")
            .min_height(crate::theme::size::CARD_H)
            .open(&mut open)
            .default_width(crate::theme::size::WINDOW_FORM_W)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                let g = &mut self.lgen;
                ui.horizontal(|ui| {
                    for (k, l, tip) in [
                        (GenKind::Dungeon, "Dungeon", "Rooms joined by corridors"),
                        (GenKind::Cave, "Cave", "Organic caverns grown from noise"),
                        (GenKind::Maze, "Maze", "Corridors that branch and dead-end"),
                        (GenKind::Arena, "Arena", "One big hall with mirrored cover blocks"),
                    ] {
                        if crate::theme::kit::selectable_label(ui, g.kind == k, l).on_hover_text(tip).clicked() {
                            g.kind = k;
                        }
                    }
                });
                ui.separator();
                ui.columns(2, |cols| {
                    let ui = &mut cols[0];
                    let dv = |ui: &mut egui::Ui, l: &str, v: &mut usize, lo: usize, hi: usize| {
                        ui.horizontal(|ui| {
                            ui.label(l);
                            ui.add(crate::theme::kit::DragValue::new(v).range(lo..=hi));
                        });
                    };
                    dv(ui, "Width (cells)", &mut g.w, 8, 200);
                    dv(ui, "Depth (cells)", &mut g.h, 8, 200);
                    match g.kind {
                        GenKind::Dungeon => {
                            dv(ui, "Rooms", &mut g.rooms, 1, 60);
                            dv(ui, "Smallest room", &mut g.room_min, 2, 30);
                            dv(ui, "Largest room", &mut g.room_max, 2, 40);
                            dv(ui, "Corridor width", &mut g.corridor, 1, 4);
                            ui.add(crate::theme::kit::Slider::new(&mut g.loops, 0.0..=1.0).text("Loops"));
                        }
                        GenKind::Cave => {
                            ui.add(crate::theme::kit::Slider::new(&mut g.fill, 0.3..=0.6).text("Rock"));
                            dv(ui, "Lit spots", &mut g.rooms, 0, 60);
                        }
                        GenKind::Maze => {
                            ui.add(crate::theme::kit::Slider::new(&mut g.loops, 0.0..=1.0).text("Shortcuts"));
                        }
                        GenKind::Arena => {
                            dv(ui, "Cover blocks", &mut g.rooms, 0, 60);
                        }
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Cell");
                        ui.add(crate::theme::kit::DragValue::new(&mut g.cell).range(0.5..=10.0).speed(0.05).suffix(" m"));
                        ui.label("Height");
                        ui.add(crate::theme::kit::DragValue::new(&mut g.height).range(1.0..=30.0).speed(0.05).suffix(" m"));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Walls");
                        ui.add(crate::theme::kit::DragValue::new(&mut g.wall).range(0.05..=2.0).speed(0.01).suffix(" m"));
                        crate::forge_ui::toggle(ui, &mut g.ceiling, "Ceiling", "");
                    });
                    ui.horizontal(|ui| {
                        crate::forge_ui::toggle(ui, &mut g.lights, "A light per room", "");
                        crate::forge_ui::toggle(ui, &mut g.spawn, "Player spawn", "");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Seed");
                        ui.add(crate::theme::kit::DragValue::new(&mut g.seed));
                        if crate::theme::btn(ui, "🎲 Shuffle").on_hover_text("A new random layout").clicked() {
                            g.edit = None;
                            g.seed = g.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 16;
                        }
                    });
                    ui.add_space(8.0);
                    if crate::theme::primary_button(ui, "cube", "Build it", "Add floor, walls and ceiling as three editable meshes")
                        .clicked()
                    {
                        build = true;
                    }
                    let ui = &mut cols[1];
                    let plan = g.plan().clone();
                    let side = ui.available_width().min(360.0);
                    let k = side / plan.w.max(plan.h) as f32;
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(plan.w as f32 * k, plan.h as f32 * k), egui::Sense::click_and_drag());
                    if let Some(q) = resp.interact_pointer_pos()
                        && (resp.dragged() || resp.clicked() || resp.secondary_clicked() || resp.dragged_by(egui::PointerButton::Secondary))
                        && r.contains(q)
                    {
                        let (x, z) = (((q.x - r.min.x) / k) as usize, ((q.y - r.min.y) / k) as usize);
                        let on = !ui.input(|i| i.pointer.secondary_down()) && !resp.secondary_clicked();
                        let mut e = g.edit.clone().unwrap_or_else(|| plan.clone());
                        if x > 0 && z > 0 && x + 1 < e.w && z + 1 < e.h {
                            e.f[z][x] = on;
                        }
                        g.edit = Some(e);
                    }
                    let plan = g.edit.clone().unwrap_or(plan);
                    let p = ui.painter();
                    p.rect_filled(r, 4.0, crate::theme::BACKGROUND);
                    for z in 0..plan.h {
                        for x in 0..plan.w {
                            if plan.f[z][x] {
                                p.rect_filled(
                                    egui::Rect::from_min_size(r.min + egui::vec2(x as f32 * k, z as f32 * k), egui::vec2(k + 0.4, k + 0.4)),
                                    0.0,
                                    crate::theme::TEXT_SECONDARY,
                                );
                            }
                        }
                    }
                    for q in &plan.rooms {
                        let c = r.min + egui::vec2((q.0 as f32 + q.2 as f32 * 0.5) * k, (q.1 as f32 + q.3 as f32 * 0.5) * k);
                        p.circle_filled(c, (k * 0.45).max(2.0), crate::theme::ACCENT);
                    }
                    let n = plan.f.iter().flatten().filter(|b| **b).count();
                    // A callout is as wide as its column: in one row with the buttons it pushed them out of the window.
                    crate::theme::note(ui, crate::theme::Tone::Teal, "Paint on the map: left adds floor, right removes");
                    ui.horizontal(|ui| {
                        if g.edit.is_some() && crate::theme::small(ui, "Undo my edits").clicked() {
                            g.edit = None;
                        }
                        if crate::theme::small(ui, "Blank map").on_hover_text("Start from nothing and paint your own layout").clicked() {
                            let mut e = plan.clone();
                            for row in e.f.iter_mut() {
                                for c in row.iter_mut() {
                                    *c = false;
                                }
                            }
                            e.rooms.clear();
                            g.edit = Some(e);
                        }
                    });
                    ui.label(
                        egui::RichText::new(crate::util::text::pl(format!(
                            "{:.0} × {:.0} m · {} floor cells · {} room(s)",
                            plan.w as f32 * g.cell,
                            plan.h as f32 * g.cell,
                            n,
                            plan.rooms.len()
                        )))
                        .small()
                        .color(crate::theme::TEXT_MUTED),
                    );
                });
            });
        self.lgen.open = open;
        if build {
            self.build_generated(scene);
        }
    }
    pub(super) fn build_generated(&mut self, scene: &mut BuildScene) {
        let g = self.lgen.clone();
        let plan = self.lgen.plan().clone();
        let unit = {
            let mut m = emesh::make_box(1.0, 1.0, 1.0);
            let b = m.bounds();
            let c = (b.min + b.max) * 0.5;
            let s = (b.max - b.min).max(Vec3::splat(1e-4));
            for p in m.verts.iter_mut() {
                *p = ((emesh::v3(*p) - c) / s).to_array();
            }
            m
        };
        let base = Vec3::new(self.cam.target.x, self.work_y, self.cam.target.z);
        let gs = scene.grid.max(0.01);
        let base = Vec3::new((base.x / gs).round() * gs, base.y, (base.z / gs).round() * gs);
        let name = match g.kind {
            GenKind::Dungeon => "Dungeon",
            GenKind::Cave => "Cave",
            GenKind::Maze => "Maze",
            GenKind::Arena => "Arena",
        };
        let [floor, walls, ceil] = plan_boxes(&plan, g.cell, g.height, g.wall, g.ceiling);
        let mut ids = vec![];
        for (part, boxes) in [("floor", floor), ("walls", walls), ("ceiling", ceil)] {
            if boxes.is_empty() {
                continue;
            }
            let mut mesh = emesh::EMesh::default();
            for m in &boxes {
                let m = Mat4::from_translation(base) * *m;
                emesh::append_mesh(&mut mesh, &unit, &|v: emesh::P3| m.transform_point3(Vec3::from(v)).to_array(), false);
            }
            ids.push(scene.add_mesh_object(&format!("{name} {part}"), mesh));
        }
        let (ox, oz) = (-(plan.w as f32) * g.cell * 0.5, -(plan.h as f32) * g.cell * 0.5);
        let centre = |q: &(usize, usize, usize, usize)| {
            base + Vec3::new(ox + (q.0 as f32 + q.2 as f32 * 0.5) * g.cell, 0.0, oz + (q.1 as f32 + q.3 as f32 * 0.5) * g.cell)
        };
        if g.lights {
            for q in &plan.rooms {
                let c = centre(q) + Vec3::Y * (g.height * 0.8);
                let pl = ops::Place { x: c.x, y: c.y, z: c.z, rot_y: 0.0, snap: false };
                ids.push(ops::add_entity(scene, &mut self.sel, "omni", &pl));
            }
        }
        if g.spawn
            && let Some(q) = plan.rooms.first()
        {
            let c = centre(q) + Vec3::Y * 0.05;
            let pl = ops::Place { x: c.x, y: c.y, z: c.z, rot_y: 0.0, snap: false };
            ids.push(ops::add_entity(scene, &mut self.sel, "spawn", &pl));
        }
        self.sel.set_objs(ids, scene);
        scene.touch();
        self.picker.invalidate();
        self.commit(scene, &format!("generate {}", name.to_lowercase()));
        let half = Vec3::new(plan.w as f32 * g.cell * 0.5, g.height, plan.h as f32 * g.cell * 0.5);
        self.cam.frame(base - Vec3::new(half.x, 0.0, half.z), base + half);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/levelgen/tests.rs"]
mod tests;
