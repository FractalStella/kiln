use super::*;
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Pivot {
    #[default]
    Median,
    Cursor,
    Individual,
    Active,
    Bounds,
}
impl Pivot {
    pub const ALL: [Pivot; 5] = [Pivot::Median, Pivot::Cursor, Pivot::Individual, Pivot::Active, Pivot::Bounds];
    pub fn label(self) -> &'static str {
        match self {
            Pivot::Median => "Median Point",
            Pivot::Cursor => "3D Cursor",
            Pivot::Individual => "Individual Origins",
            Pivot::Active => "Active Element",
            Pivot::Bounds => "Bounding Box Centre",
        }
    }
}

fn faces_around(m: &emesh::EMesh, v: u32) -> Vec<usize> {
    m.faces.iter().enumerate().filter(|(_, f)| f.v.contains(&v)).map(|(i, _)| i).collect()
}
fn sides_of(f: &emesh::Face, v: u32) -> Option<(u32, u32)> {
    let n = f.v.len();
    let k = f.v.iter().position(|x| *x == v)?;
    Some((f.v[(k + n - 1) % n], f.v[(k + 1) % n]))
}

pub(super) fn rip(
    m: &mut emesh::EMesh,
    verts: &HashSet<u32>,
    cut: &HashSet<emesh::Edge>,
    nearness: impl Fn(Vec3) -> f32,
) -> Vec<(u32, u32)> {
    let original = m.clone();
    let mut made = vec![];
    let mut order: Vec<u32> = verts.iter().copied().collect();
    order.sort_unstable();
    let mut moved: HashMap<usize, Vec<(u32, u32)>> = HashMap::new();
    for v in order {
        let around = faces_around(&original, v);
        if around.len() < 2 {
            continue;
        }
        let mut groups: Vec<Vec<usize>> = vec![];
        let mut left: Vec<usize> = around.clone();
        let own_cut = cut.iter().any(|e| e.0 == v || e.1 == v);
        while let Some(start) = left.pop() {
            let mut group = vec![start];
            let mut k = 0;
            while own_cut && k < group.len() {
                let Some((a, b)) = sides_of(&original.faces[group[k]], v) else {
                    k += 1;
                    continue;
                };
                let joined: Vec<usize> = left
                    .iter()
                    .copied()
                    .filter(|f| {
                        sides_of(&original.faces[*f], v)
                            .is_some_and(|(c, d)| [c, d].iter().any(|x| (*x == a || *x == b) && !cut.contains(&emesh::edge_key(v, *x))))
                    })
                    .collect();
                left.retain(|f| !joined.contains(f));
                group.extend(joined);
                k += 1;
            }
            groups.push(group);
        }
        let score = |g: &Vec<usize>| g.iter().map(|f| nearness(original.face_center(&original.faces[*f]))).fold(f32::MAX, f32::min);
        if groups.len() < 2 {
            let beside: Vec<usize> = around
                .iter()
                .copied()
                .filter(|f| {
                    !own_cut
                        || sides_of(&original.faces[*f], v)
                            .is_some_and(|(a, b)| cut.contains(&emesh::edge_key(v, a)) || cut.contains(&emesh::edge_key(v, b)))
                })
                .collect();
            let Some(near) = beside.into_iter().min_by(|a, b| score(&vec![*a]).total_cmp(&score(&vec![*b]))) else { continue };
            groups = vec![vec![near], around.iter().copied().filter(|f| *f != near).collect()];
            m.verts.push(m.verts[v as usize]);
            let to = m.verts.len() as u32 - 1;
            moved.entry(near).or_default().push((v, to));
            made.push((v, to));
            continue;
        }
        let Some(take) = groups.iter().min_by(|a, b| score(a).total_cmp(&score(b))) else { continue };
        m.verts.push(m.verts[v as usize]);
        let to = m.verts.len() as u32 - 1;
        for f in take {
            moved.entry(*f).or_default().push((v, to));
        }
        made.push((v, to));
    }
    for (f, swaps) in moved {
        for x in m.faces[f].v.iter_mut() {
            if let Some((_, to)) = swaps.iter().find(|(from, _)| from == x) {
                *x = *to;
            }
        }
    }
    made
}

pub(super) fn rip_fill(m: &mut emesh::EMesh, before: &emesh::EMesh, made: &[(u32, u32)], cut: &HashSet<emesh::Edge>) -> usize {
    let swap: HashMap<u32, u32> = made.iter().copied().collect();
    let runs = |m: &emesh::EMesh, a: u32, b: u32| {
        m.faces.iter().any(|f| {
            let n = f.v.len();
            (0..n).any(|k| f.v[k] == a && f.v[(k + 1) % n] == b)
        })
    };
    let wanted: Vec<emesh::Edge> = if cut.is_empty() {
        let mut around: Vec<emesh::Edge> = before
            .faces
            .iter()
            .flat_map(|f| {
                let n = f.v.len();
                (0..n).map(move |k| emesh::edge_key(f.v[k], f.v[(k + 1) % n]))
            })
            .filter(|e| swap.contains_key(&e.0) || swap.contains_key(&e.1))
            .collect();
        around.sort_unstable();
        around.dedup();
        around
    } else {
        let mut list: Vec<emesh::Edge> = cut.iter().copied().collect();
        list.sort_unstable();
        list
    };
    let mut added = vec![];
    for (a, b) in wanted {
        let (a2, b2) = (swap.get(&a).copied().unwrap_or(a), swap.get(&b).copied().unwrap_or(b));
        if (a, b) == (a2, b2) {
            continue;
        }
        let old = runs(m, a, b) || runs(m, b, a);
        let new = runs(m, a2, b2) || runs(m, b2, a2);
        if !old || !new {
            continue;
        }
        let (a, b, a2, b2) = if runs(m, a, b) { (a, b, a2, b2) } else { (b, a, b2, a2) };
        let mut ring = vec![b, a];
        if a2 != a {
            ring.push(a2);
        }
        if b2 != b {
            ring.push(b2);
        }
        if ring.len() < 3 {
            continue;
        }
        let material = before.faces.iter().find(|f| f.v.contains(&a)).and_then(|f| f.m);
        let mut face = emesh::Face::new(ring, material);
        face.tx.auto = true;
        added.push(face);
    }
    let n = added.len();
    m.faces.extend(added);
    n
}

pub(super) fn bevel_verts(m: &mut emesh::EMesh, verts: &HashSet<u32>, width: f32) -> usize {
    let original = m.clone();
    let mut order: Vec<u32> = verts.iter().copied().collect();
    order.sort_unstable();
    let mut done = 0;
    for v in order {
        let around = faces_around(&original, v);
        if around.len() < 2 {
            continue;
        }
        let at = emesh::v3(original.verts[v as usize]);
        let mut on_edge: HashMap<u32, u32> = HashMap::new();
        let mut cap_next: HashMap<u32, u32> = HashMap::new();
        for &fi in &around {
            let Some(k) = m.faces[fi].v.iter().position(|x| *x == v) else { continue };
            let Some((before, after)) = sides_of(&original.faces[fi], v) else { continue };
            let mut point = |m: &mut emesh::EMesh, other: u32| {
                *on_edge.entry(other).or_insert_with(|| {
                    let to = emesh::v3(original.verts[other as usize]) - at;
                    let length = to.length().max(1e-6);
                    m.verts.push((at + to / length * width.min(length * 0.45)).to_array());
                    m.verts.len() as u32 - 1
                })
            };
            let (p, n) = (point(m, before), point(m, after));
            let face = &mut m.faces[fi];
            let uv = face.uv.get(k).copied().unwrap_or([0.0; 2]);
            face.v[k] = p;
            face.v.insert(k + 1, n);
            if face.uv.len() + 1 == face.v.len() {
                face.uv.insert(k + 1, uv);
            }
            if let Some(c) = &mut face.c {
                let colour = c[k];
                c.insert(k + 1, colour);
            }
            cap_next.insert(n, p);
        }
        if let Some(&start) = cap_next.keys().min() {
            let mut ring = vec![start];
            while let Some(&next) = cap_next.get(ring.last().unwrap_or(&start)) {
                if next == start || ring.len() > cap_next.len() {
                    break;
                }
                ring.push(next);
            }
            if ring.len() >= 3 && ring.len() == cap_next.len() {
                let mut cap = emesh::Face::new(ring, original.faces[around[0]].m);
                cap.tx.auto = true;
                m.faces.push(cap);
            }
        }
        done += 1;
    }
    if done > 0 {
        emesh::compact(m);
    }
    done
}

pub(super) fn slide_targets(m: &emesh::EMesh, verts: &HashSet<u32>, edges: &HashSet<emesh::Edge>) -> Vec<(u32, Vec3, Vec3)> {
    let table = emesh::EdgeTable::build(m);
    let mut first: HashMap<u32, u32> = HashMap::new();
    let mut second: HashMap<u32, u32> = HashMap::new();
    let chain: Vec<usize> = table.edges.iter().enumerate().filter(|(_, e)| edges.contains(*e)).map(|(i, _)| i).collect();
    let other = |face: u32, v: u32, along: u32| -> Option<u32> {
        let (a, b) = sides_of(m.faces.get(face as usize)?, v)?;
        let pick = if a == along { b } else { a };
        (!verts.contains(&pick)).then_some(pick)
    };
    let mut waiting = chain.clone();
    let mut stuck = 0;
    while !waiting.is_empty() {
        let at = waiting
            .iter()
            .position(|i| {
                let e = table.edges[*i];
                first.contains_key(&e.0) || first.contains_key(&e.1) || second.contains_key(&e.0) || second.contains_key(&e.1)
            })
            .unwrap_or(0);
        let i = waiting.remove(at);
        let e = table.edges[i];
        let mut pair = table.faces[i];
        let sides = |face: u32| -> (Option<u32>, Option<u32>) {
            if face == u32::MAX { (None, None) } else { (other(face, e.0, e.1), other(face, e.1, e.0)) }
        };
        let (one, two) = (sides(pair[0]), sides(pair[1]));
        let matches = |s: (Option<u32>, Option<u32>), map: &HashMap<u32, u32>| {
            (s.0.is_some() && map.get(&e.0) == s.0.as_ref()) || (s.1.is_some() && map.get(&e.1) == s.1.as_ref())
        };
        if matches(one, &second) || matches(two, &first) {
            pair = [pair[1], pair[0]];
        }
        for (face, map) in [(pair[0], &mut first), (pair[1], &mut second)] {
            let s = sides(face);
            if let Some(x) = s.0 {
                map.entry(e.0).or_insert(x);
            }
            if let Some(x) = s.1 {
                map.entry(e.1).or_insert(x);
            }
        }
        stuck += 1;
        if stuck > chain.len() + 1 {
            break;
        }
    }
    if chain.is_empty() {
        for &v in verts {
            let mut near: Vec<u32> = table
                .edges
                .iter()
                .filter_map(|e| {
                    if e.0 == v {
                        Some(e.1)
                    } else if e.1 == v {
                        Some(e.0)
                    } else {
                        None
                    }
                })
                .filter(|n| !verts.contains(n))
                .collect();
            near.sort_unstable();
            if let Some(a) = near.first() {
                first.insert(v, *a);
                second.insert(v, *near.get(1).unwrap_or(&v));
            }
        }
    }
    let mut list: Vec<u32> = verts.iter().copied().collect();
    list.sort_unstable();
    list.into_iter()
        .filter_map(|v| {
            let at = emesh::v3(m.verts[v as usize]);
            let a = first.get(&v).map_or(at, |x| emesh::v3(m.verts[*x as usize]));
            let b = second.get(&v).map_or(at, |x| emesh::v3(m.verts[*x as usize]));
            (a != at || b != at).then_some((v, a - at, b - at))
        })
        .collect()
}

pub(super) fn hidden_only(m: &emesh::EMesh) -> HashSet<u32> {
    let mut hidden: HashSet<u32> = m.faces.iter().filter(|f| f.hidden).flat_map(|f| f.v.iter().copied()).collect();
    if !hidden.is_empty() {
        for f in m.faces.iter().filter(|f| !f.hidden) {
            for v in &f.v {
                hidden.remove(v);
            }
        }
    }
    hidden
}

pub(super) fn drop_hidden(m: &emesh::EMesh, sel: &mut Sel) {
    if !m.faces.iter().any(|f| f.hidden) {
        return;
    }
    let verts = hidden_only(m);
    let before = (sel.verts.len(), sel.edges.len(), sel.faces.len());
    sel.faces.retain(|f| m.faces.get(*f).is_some_and(|f| !f.hidden));
    sel.verts.retain(|v| !verts.contains(v));
    if !sel.edges.is_empty() {
        let seen: HashSet<emesh::Edge> = m
            .faces
            .iter()
            .filter(|f| !f.hidden)
            .flat_map(|f| (0..f.v.len()).map(|k| emesh::edge_key(f.v[k], f.v[(k + 1) % f.v.len()])))
            .collect();
        sel.edges.retain(|e| seen.contains(e));
    }
    if before != (sel.verts.len(), sel.edges.len(), sel.faces.len()) {
        sel.touch();
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Adjust {
    Primitive { key: &'static str, segments: u32, rings: u32, size: f32 },
    Subdivide { cuts: u32, smooth: f32, fractal: f32, seed: u32 },
    Extrude { distance: f32 },
    Inset { amount: f32, depth: f32, outset: bool, individual: bool },
    Bevel { width: f32, segments: u32, shape: f32, clamp: bool, mitre: f32 },
    LoopCut { edge: emesh::Edge, cuts: u32, slide: f32, even: bool, flip: bool },
    MergeDistance { distance: f32 },
    Plus { tool: meshplus::Plus, values: Vec<f32>, pick: meshplus::Pick, frame: meshplus::Frame },
}
impl Adjust {
    pub fn title(&self) -> &'static str {
        match self {
            Adjust::Primitive { .. } => "Add Mesh",
            Adjust::Subdivide { .. } => "Subdivide",
            Adjust::Extrude { .. } => "Extrude",
            Adjust::Inset { .. } => "Inset Faces",
            Adjust::LoopCut { .. } => "Loop Cut",
            Adjust::Bevel { .. } => "Bevel",
            Adjust::MergeDistance { .. } => "Merge by Distance",
            Adjust::Plus { tool, .. } => tool.name(),
        }
    }
}

fn plus_rows(ui: &mut egui::Ui, tool: meshplus::Plus, values: &mut Vec<f32>) {
    use meshplus::Kind as K;
    let params = tool.params();
    values.resize(params.len(), 0.0);
    for (i, (param, value)) in params.iter().zip(values.iter_mut()).enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized([100.0, 20.0], egui::Label::new(param.label).truncate());
            match param.kind {
                K::Num { min, max, speed } => {
                    ui.add_sized([110.0, 20.0], crate::theme::kit::DragValue::new(value).range(min..=max).speed(speed).max_decimals(3));
                }
                K::Whole { min, max } => {
                    let mut n = value.round() as i32;
                    if ui.add_sized([110.0, 20.0], crate::theme::kit::DragValue::new(&mut n).range(min..=max).speed(0.1)).changed() {
                        *value = n as f32;
                    }
                }
                K::Flag => {
                    let mut on = *value > 0.5;
                    if crate::theme::kit::checkbox(ui, &mut on, "").changed() {
                        *value = if on { 1.0 } else { 0.0 };
                    }
                }
                K::Choice(of) => {
                    let at = (value.round() as usize).min(of.len() - 1);
                    crate::theme::kit::ComboBox::from_id_salt(("plus", i)).width(110.0).selected_text(of[at]).show_ui(ui, |ui| {
                        for (k, name) in of.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, k == at, *name).clicked() {
                                *value = k as f32;
                            }
                        }
                    });
                }
                K::Axis => {
                    for (k, name) in ["X", "Y", "Z"].iter().enumerate() {
                        if crate::theme::kit::selectable_label(ui, value.round() as usize == k, *name).clicked() {
                            *value = k as f32;
                        }
                    }
                }
            }
        });
    }
}

pub(super) struct Last {
    pub error: Option<String>,
    pub what: Adjust,
    pub object: ObjId,
    pub base: Object,
    pub faces: HashSet<usize>,
    pub edges: HashSet<emesh::Edge>,
    pub verts: HashSet<u32>,
    pub mode: Mode,
    pub step: usize,
    pub open: bool,
}

pub(super) fn primitive_mesh(key: &str, segments: u32, rings: u32, size: f32) -> Option<emesh::EMesh> {
    let (n, r) = (segments.clamp(3, 256), rings.clamp(2, 128));
    let s = size.clamp(0.01, 1000.0);
    Some(match key {
        "cylinder" => emesh::make_cylinder(s * 0.5, s, n, true, true, None),
        "cone" => emesh::make_cone(s * 0.5, s, n),
        "sphere" => emesh::make_sphere(s * 0.5, n, r),
        "torus" => emesh::make_torus(s * 0.5, s * 0.15, n, r.max(3)),
        "box" => emesh::make_box(s, s, s),
        "plane" => emesh::make_plane(s, s, 1, 1),
        _ => return None,
    })
}

pub(super) fn rebuild(last: &Last, mesh: &mut emesh::EMesh) -> anyhow::Result<Option<meshplus::Pick>> {
    if let Adjust::Plus { tool, values, pick, frame } = &last.what {
        let mut made = mesh.clone();
        let result = meshplus::run(*tool, &mut made, pick, values, frame)?;
        *mesh = made;
        return Ok(Some(result));
    }
    match &last.what {
        Adjust::Primitive { key, segments, rings, size } => {
            if let Some(made) = primitive_mesh(key, *segments, *rings, *size) {
                let material = last.base.mesh.faces.first().and_then(|f| f.m);
                *mesh = made;
                for f in mesh.faces.iter_mut() {
                    f.m = material;
                }
            }
        }
        Adjust::Subdivide { cuts, smooth, fractal, seed } => {
            let chosen: HashSet<usize> = if last.faces.is_empty() { (0..mesh.faces.len()).collect() } else { last.faces.clone() };
            let per = (*cuts as usize + 1).pow(2);
            if chosen.len() * per > 600_000 {
                return Err(anyhow::anyhow!("That many cuts would make more than 600,000 faces"));
            }
            if last.faces.is_empty() && !mesh.wires.is_empty() {
                let every = mesh.wire_edges().collect();
                emesh::subdivide_wires(mesh, &every);
            }
            if *cuts == 1 && *smooth == 0.0 && *fractal == 0.0 && last.faces.is_empty() {
                emesh::subdivide_faces(mesh, &chosen);
            } else {
                meshcut::subdivide_cuts(mesh, &chosen, *cuts, *smooth, *fractal, *seed);
            }
        }
        Adjust::Extrude { distance } => emesh::extrude_faces(mesh, &last.faces, *distance),
        Adjust::Inset { amount, depth, outset, individual } => {
            let thickness = amount.clamp(0.0, 0.99) * meshcut::inradius(mesh, &last.faces);
            meshcut::inset(mesh, &last.faces, thickness, *depth, *outset, *individual);
        }
        Adjust::Bevel { width, segments, shape, clamp, mitre } => {
            bevel::bevel_mitred(mesh, &last.edges, width.max(0.0001), *segments, *shape, *clamp, &|_| 1.0, *mitre)?;
        }
        Adjust::LoopCut { edge, cuts, slide, even, flip } => {
            emesh::loop_cut_even(mesh, *edge, *cuts, *slide, *even, *flip);
        }
        Adjust::MergeDistance { distance } => {
            let only = (!last.verts.is_empty()).then_some(&last.verts);
            emesh::merge_verts(mesh, distance.max(1e-6), only);
        }
        Adjust::Plus { .. } => {}
    }
    Ok(None)
}

impl BuildTab {
    pub(super) fn remember_adjust(
        &mut self,
        what: Adjust,
        object: ObjId,
        base: Object,
        faces: HashSet<usize>,
        edges: HashSet<emesh::Edge>,
        verts: HashSet<u32>,
        mode: Mode,
    ) {
        if self.kind != Kind::Model {
            return;
        }
        self.mk.adjust = Some(Last { error: None, what, object, base, faces, edges, verts, mode, step: self.undo_idx, open: false });
    }

    pub(super) fn as_model_primitive(&mut self, scene: &mut BuildScene, key: &str) {
        let made = ["box", "plane", "cylinder", "cone", "sphere", "torus"].into_iter().find(|k| *k == key);
        if let (Kind::Model, Some(key), Some(id)) = (self.kind, made, self.sel.active()) {
            let cursor = self.mk.cursor;
            if let (Some(mut mesh), Some(o)) = (primitive_mesh(key, 32, 16, 2.0), scene.obj_mut(id)) {
                let material = o.mesh.faces.first().and_then(|f| f.m);
                for f in mesh.faces.iter_mut() {
                    f.m = material;
                }
                *o.mesh_mut() = mesh;
                o.pos = cursor.to_array();
                o.shape = None;
            }
            scene.touch();
            self.commit(scene, "add shape");
            if let Some(base) = scene.obj(id).cloned() {
                self.remember_adjust(
                    Adjust::Primitive { key, segments: 32, rings: 16, size: 2.0 },
                    id,
                    base,
                    HashSet::new(),
                    HashSet::new(),
                    HashSet::new(),
                    Mode::Object,
                );
            }
        } else {
            self.commit(scene, "add shape");
        }
    }

    pub(super) fn apply_adjust(&mut self, scene: &mut BuildScene) {
        let Some(mut last) = self.mk.adjust.take() else { return };
        let selects = matches!(&last.what, Adjust::Plus { tool, .. } if tool.only_selects());
        if self.undo_idx == last.step && last.step < self.undo.len() {
            let mut mesh = (*last.base.mesh).clone();
            match rebuild(&last, &mut mesh) {
                Err(why) => last.error = Some(format!("{why:#}")),
                Ok(picked) => {
                    last.error = None;
                    if !selects {
                        if let Some(o) = scene.obj_mut(last.object) {
                            *o.mesh_mut() = mesh;
                            o.morphs = last.base.morphs.clone();
                            o.fix_morphs();
                        }
                    }
                    self.sel.clear_sub();
                    self.sel.mode = last.mode;
                    match picked {
                        Some(picked) => self.take_pick(picked),
                        None => {
                            if last.mode == Mode::Face {
                                self.sel.faces = last.faces.clone();
                            }
                        }
                    }
                    self.sel.touch();
                    self.sel.validate(scene);
                    if !selects {
                        scene.touch();
                        self.undo[last.step].scene = scene.clone();
                        self.key = (scene.sgen, scene.xgen);
                    }
                }
            }
        }
        self.mk.adjust = Some(last);
    }

    pub(super) fn take_pick(&mut self, picked: meshplus::Pick) {
        if self.sel.mode == Mode::Object {
            return;
        }
        if picked.mode != Mode::Object {
            self.sel.mode = picked.mode;
        }
        self.sel.clear_sub();
        self.sel.verts = picked.verts;
        self.sel.edges = picked.edges;
        self.sel.faces = picked.faces;
        self.sel.touch();
    }

    pub(super) fn frame_of(&self, scene: &BuildScene, id: ObjId) -> meshplus::Frame {
        let active = self.mk.clicked.map(|e| match e {
            model_keys::Elem::Vert(v) => meshplus::Anchor::Vert(v),
            model_keys::Elem::Edge(e) => meshplus::Anchor::Edge(e),
            model_keys::Elem::Face(f) => meshplus::Anchor::Face(f),
        });
        meshplus::Frame { cursor: scene.world_of(id).inverse().transform_point3(self.mk.cursor), active }
    }

    pub(super) fn run_plus(&mut self, scene: &mut BuildScene, tool: meshplus::Plus) {
        let Some(base) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()).cloned() else {
            crate::modules::notify_brief("Select a mesh object first");
            return;
        };
        let mode = self.sel.mode;
        let id = base.id;
        let pick = meshplus::Pick { mode, verts: self.sel.verts.clone(), edges: self.sel.edges.clone(), faces: self.sel.faces.clone() };
        let frame = self.frame_of(scene, id);
        let values = tool.defaults();
        let mut mesh = (*base.mesh).clone();
        let result = meshplus::run(tool, &mut mesh, &pick, &values, &frame);
        let adjustable = !tool.params().is_empty();
        match result {
            Err(why) => {
                crate::modules::notify_brief(format!("{why:#}"));
                if adjustable && matches!(tool, meshplus::Plus::Bisect | meshplus::Plus::SelectSides | meshplus::Plus::SelectSharp) {
                    self.remember_adjust(
                        Adjust::Plus { tool, values, pick, frame },
                        id,
                        base,
                        HashSet::new(),
                        HashSet::new(),
                        HashSet::new(),
                        mode,
                    );
                    if let Some(last) = &mut self.mk.adjust {
                        last.open = true;
                    }
                }
            }
            Ok(picked) => {
                if tool.only_selects() {
                    if mode == Mode::Object {
                        crate::modules::notify_brief("Press Tab to edit the mesh first");
                        return;
                    }
                    self.take_pick(picked);
                } else {
                    if let Some(o) = scene.obj_mut(id) {
                        *o.mesh_mut() = mesh;
                        o.fix_morphs();
                    }
                    self.sel.clear_sub();
                    self.take_pick(picked);
                    scene.touch();
                    self.sel.touch();
                    self.sel.validate(scene);
                    self.commit(scene, tool.name());
                }
                self.mk.adjust = None;
                if adjustable {
                    self.remember_adjust(
                        Adjust::Plus { tool, values, pick, frame },
                        id,
                        base,
                        HashSet::new(),
                        HashSet::new(),
                        HashSet::new(),
                        mode,
                    );
                    if let Some(last) = &mut self.mk.adjust {
                        last.open = true;
                    }
                }
            }
        }
    }

    pub(super) fn adjust_panel(&mut self, scene: &mut BuildScene, ctx: &egui::Context) {
        if self.mk.adjust.as_ref().is_some_and(|l| l.step != self.undo_idx || scene.obj(l.object).is_none()) {
            return;
        }
        let Some(last) = &mut self.mk.adjust else { return };
        let at = self.vp_rect.left_bottom() + egui::vec2(12.0, -12.0);
        let before = last.what.clone();
        egui::Area::new(egui::Id::unique("model_adjust"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(at)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let arrow = if last.open { "▼" } else { "▶" };
                    if ui
                        .add(crate::theme::kit::Button::new(format!("{arrow} {}", last.what.title())).frame_when_inactive(false))
                        .on_hover_text("Adjust the last operation (F9)")
                        .clicked()
                    {
                        last.open = !last.open;
                    }
                    if !last.open {
                        return;
                    }
                    ui.set_width(220.0);
                    let row = |ui: &mut egui::Ui, label: &str, widget: crate::theme::kit::DragValue<'_>| {
                        ui.horizontal(|ui| {
                            ui.add_sized([90.0, 20.0], egui::Label::new(label));
                            ui.add_sized([110.0, 20.0], widget);
                        });
                    };
                    match &mut last.what {
                        Adjust::Primitive { key, segments, rings, size } => {
                            if matches!(*key, "cylinder" | "cone" | "sphere" | "torus") {
                                row(
                                    ui,
                                    if *key == "sphere" { "Segments" } else { "Vertices" },
                                    crate::theme::kit::DragValue::new(segments).range(3..=256).speed(0.2),
                                );
                            }
                            if matches!(*key, "sphere" | "torus") {
                                row(ui, "Rings", crate::theme::kit::DragValue::new(rings).range(2..=128).speed(0.2));
                            }
                            row(ui, "Size", crate::theme::kit::DragValue::new(size).range(0.01..=1000.0).speed(0.01).suffix(" m"));
                        }
                        Adjust::Subdivide { cuts, smooth, fractal, seed } => {
                            row(ui, "Number of Cuts", crate::theme::kit::DragValue::new(cuts).range(1..=32).speed(0.05));
                            row(ui, "Smoothness", crate::theme::kit::DragValue::new(smooth).range(0.0..=2.0).speed(0.01));
                            row(ui, "Fractal", crate::theme::kit::DragValue::new(fractal).range(0.0..=10.0).speed(0.01));
                            if *fractal > 0.0 {
                                row(ui, "Seed", crate::theme::kit::DragValue::new(seed).range(0..=9999).speed(0.1));
                            }
                        }
                        Adjust::Extrude { distance } => {
                            row(ui, "Move", crate::theme::kit::DragValue::new(distance).speed(0.01).suffix(" m"))
                        }
                        Adjust::Inset { amount, depth, outset, individual } => {
                            row(ui, "Thickness", crate::theme::kit::DragValue::new(amount).range(0.0..=0.99).speed(0.005));
                            row(ui, "Depth", crate::theme::kit::DragValue::new(depth).range(-100.0..=100.0).speed(0.005).suffix(" m"));
                            crate::theme::kit::checkbox(ui, outset, "Outset");
                            crate::theme::kit::checkbox(ui, individual, "Each face on its own");
                        }
                        Adjust::Bevel { width, segments, shape, clamp, mitre } => {
                            ui.horizontal(|ui| {
                                ui.label("Corners");
                                if crate::theme::kit::selectable_label(ui, *mitre <= 0.0, "Sharp").clicked() {
                                    *mitre = 0.0;
                                }
                                if crate::theme::kit::selectable_label(ui, *mitre > 0.0, "Arc")
                                    .on_hover_text("Where two bevels meet at a corner, join them with a curve")
                                    .clicked()
                                    && *mitre <= 0.0
                                {
                                    *mitre = 1.0;
                                }
                            });
                            if *mitre > 0.0 {
                                row(ui, "Arc spread", crate::theme::kit::DragValue::new(mitre).range(0.05..=8.0).speed(0.01).suffix("×"));
                            }
                            row(ui, "Width", crate::theme::kit::DragValue::new(width).range(0.0..=100.0).speed(0.005).suffix(" m"));
                            row(ui, "Segments", crate::theme::kit::DragValue::new(segments).range(1..=32).speed(0.05));
                            row(ui, "Profile", crate::theme::kit::DragValue::new(shape).range(0.0..=1.0).speed(0.005));
                            crate::theme::kit::checkbox(ui, clamp, "Clamp overlap");
                        }
                        Adjust::LoopCut { cuts, slide, even, flip, .. } => {
                            row(ui, "Number of Cuts", crate::theme::kit::DragValue::new(cuts).range(1..=32).speed(0.05));
                            row(ui, "Slide", crate::theme::kit::DragValue::new(slide).range(-0.95..=0.95).speed(0.005));
                            crate::theme::kit::checkbox(ui, even, "Even");
                            if *even {
                                crate::theme::kit::checkbox(ui, flip, "Measure from the other side");
                            }
                        }
                        Adjust::MergeDistance { distance } => row(
                            ui,
                            "Distance",
                            crate::theme::kit::DragValue::new(distance).range(0.000001..=10.0).speed(0.001).max_decimals(4).suffix(" m"),
                        ),
                        Adjust::Plus { tool, values, .. } => plus_rows(ui, *tool, values),
                    }
                    if let Some(why) = &last.error {
                        ui.add(egui::Label::new(egui::RichText::new(why).color(crate::theme::WARNING)).wrap());
                    }
                });
            });
        if self.mk.adjust.as_ref().is_some_and(|l| l.what != before) {
            self.apply_adjust(scene);
        }
    }

    pub(super) fn keep_hidden_in_edit_only(&mut self, scene: &mut BuildScene) {
        if self.mk.hidden_on.is_none() {
            return;
        }
        let editing = (self.sel.mode != Mode::Object || self.tool == Tool::Brush).then(|| self.sel.active()).flatten();
        if editing != self.mk.hidden_on {
            self.reveal_faces(scene, false);
            return;
        }
        if let Some(o) = editing.and_then(|i| scene.obj(i)) {
            drop_hidden(&o.mesh, &mut self.sel);
        }
    }

    pub(super) fn hide_elements(&mut self, scene: &mut BuildScene, others: bool) {
        let Some(id) = self.sel.active() else { return };
        let Some(o) = scene.obj(id) else { return };
        let picked = self.sel.sel_verts(&o.mesh);
        if picked.is_empty() {
            crate::modules::notify_brief("Select something first");
            return;
        }
        let touched: HashSet<usize> = if self.sel.mode == Mode::Face {
            self.sel.faces.clone()
        } else {
            o.mesh
                .faces
                .iter()
                .enumerate()
                .filter(|(_, f)| match self.sel.mode {
                    Mode::Edge => (0..f.v.len()).any(|k| self.sel.edges.contains(&emesh::edge_key(f.v[k], f.v[(k + 1) % f.v.len()]))),
                    _ => f.v.iter().any(|v| picked.contains(v)),
                })
                .map(|(i, _)| i)
                .collect()
        };
        if let Some(o) = scene.obj_mut(id) {
            for (i, f) in o.mesh_mut().faces.iter_mut().enumerate() {
                if touched.contains(&i) != others {
                    f.hidden = true;
                }
            }
        }
        if !others {
            self.sel.clear_sub();
        }
        self.mk.hidden_on = Some(id);
        self.sel.touch();
        scene.touch();
        self.key = (scene.sgen, scene.xgen);
    }

    pub(super) fn reveal_faces(&mut self, scene: &mut BuildScene, select: bool) {
        let Some(id) = self.mk.hidden_on.take() else { return };
        let Some(o) = scene.obj_mut(id) else { return };
        if !o.mesh.faces.iter().any(|f| f.hidden) {
            return;
        }
        let mut shown = HashSet::new();
        for (i, f) in o.mesh_mut().faces.iter_mut().enumerate() {
            if f.hidden {
                f.hidden = false;
                shown.insert(i);
            }
        }
        if select && self.sel.active() == Some(id) && self.sel.mode != Mode::Object {
            if let Some(o) = scene.obj(id) {
                match self.sel.mode {
                    Mode::Face => self.sel.faces.extend(shown),
                    Mode::Vertex => self.sel.verts.extend(emesh::verts_of_faces(&o.mesh, &shown)),
                    _ => self.sel.edges.extend(emesh::edges_of_faces(&o.mesh, &shown)),
                }
            }
        }
        self.sel.touch();
        scene.touch();
        self.key = (scene.sgen, scene.xgen);
    }

    pub(super) fn extrude_to(&mut self, scene: &mut BuildScene, ray: (Vec3, Vec3)) {
        let Some(id) = self.sel.active() else { return };
        let Some(o) = scene.obj(id).filter(|o| o.is_mesh()) else { return };
        let w = scene.world_of(id);
        let local = w.inverse();
        let ahead = self.cam.forward();
        let picked = self.sel.sel_verts(&o.mesh);
        let anchor = if picked.is_empty() { self.mk.cursor } else { w.transform_point3(o.mesh.centroid(picked.iter())) };
        let slope = ray.1.dot(ahead);
        if slope.abs() < 1e-5 {
            return;
        }
        let target = ray.0 + ray.1 * ((anchor - ray.0).dot(ahead) / slope);
        if picked.is_empty() {
            let Some(o) = scene.obj_mut(id) else { return };
            let v = o.mesh_mut().add_vert(local.transform_point3(target).to_array());
            o.fix_morphs();
            self.sel.mode = Mode::Vertex;
            self.sel.clear_sub();
            self.sel.verts.insert(v);
            self.sel.touch();
            scene.touch();
            self.commit(scene, "add vertex");
            return;
        }
        let delta = local.transform_vector3(target - anchor);
        let faces = match self.sel.mode {
            Mode::Face => self.sel.faces.clone(),
            Mode::Vertex => emesh::faces_of_verts(&o.mesh, &self.sel.verts, true),
            _ => HashSet::new(),
        };
        let edges = match self.sel.mode {
            Mode::Edge => self.sel.edges.clone(),
            Mode::Vertex => emesh::edges_of_verts(&o.mesh, &self.sel.verts),
            _ => HashSet::new(),
        };
        let mode = self.sel.mode;
        let Some(o) = scene.obj_mut(id) else { return };
        let m = o.mesh_mut();
        let moved: HashSet<u32>;
        let mut next = Sel { mode, ..Sel::default() };
        if !faces.is_empty() {
            emesh::extrude_faces(m, &faces, 0.0);
            moved = emesh::verts_of_faces(m, &faces);
            if mode == Mode::Face {
                next.faces = faces;
            } else {
                next.verts = moved.clone();
            }
        } else if !edges.is_empty() {
            let made = meshtools::extrude_edges(m, &edges, Vec3::ZERO);
            moved = emesh::verts_of_edges(&made);
            if mode == Mode::Edge {
                next.edges = made;
            } else {
                next.verts = moved.clone();
            }
        } else {
            let mut from: Vec<u32> = picked.into_iter().collect();
            from.sort_unstable();
            moved = from
                .into_iter()
                .map(|v| {
                    let p = m.verts[v as usize];
                    m.verts.push(p);
                    let n = m.verts.len() as u32 - 1;
                    m.add_wire(v, n);
                    n
                })
                .collect();
            next.verts = moved.clone();
        }
        for &v in &moved {
            m.verts[v as usize] = (emesh::v3(m.verts[v as usize]) + delta).to_array();
        }
        emesh::tidy_wires(m);
        o.fix_morphs();
        self.sel.clear_sub();
        self.sel.mode = next.mode;
        self.sel.verts = next.verts;
        self.sel.edges = next.edges;
        self.sel.faces = next.faces;
        self.sel.touch();
        scene.touch();
        self.commit(scene, "extrude to cursor");
    }

    pub(super) fn pivot_point(&self, scene: &BuildScene) -> Option<Vec3> {
        if self.kind != Kind::Model {
            return None;
        }
        match self.mk.pivot {
            Pivot::Cursor => Some(self.mk.cursor),
            Pivot::Bounds => {
                let mut points: Vec<Vec3> = vec![];
                if self.sel.mode == Mode::Object {
                    points.extend(
                        self.sel.objs.iter().filter(|i| scene.obj(**i).is_some()).map(|&i| scene.world_of(i).transform_point3(Vec3::ZERO)),
                    );
                } else {
                    let id = self.sel.active()?;
                    let o = scene.obj(id)?;
                    let w = scene.world_of(id);
                    points.extend(self.sel.sel_verts(&o.mesh).into_iter().map(|v| w.transform_point3(emesh::v3(o.mesh.verts[v as usize]))));
                }
                let first = *points.first()?;
                let (lo, hi) = points.iter().fold((first, first), |a, p| (a.0.min(*p), a.1.max(*p)));
                Some((lo + hi) * 0.5)
            }
            Pivot::Active => {
                let id = self.sel.active()?;
                if self.sel.mode == Mode::Object {
                    return Some(scene.world_of(id).transform_point3(Vec3::ZERO));
                }
                let o = scene.obj(id)?;
                let w = scene.world_of(id);
                let verts: Vec<u32> = match self.mk.clicked? {
                    model_keys::Elem::Vert(v) => vec![v],
                    model_keys::Elem::Edge(e) => vec![e.0, e.1],
                    model_keys::Elem::Face(f) => o.mesh.faces.get(f)?.v.clone(),
                };
                (verts.iter().all(|v| (*v as usize) < o.mesh.verts.len())).then(|| w.transform_point3(o.mesh.centroid(verts.iter())))
            }
            _ => None,
        }
    }

    pub(super) fn rip_and_move(&mut self, scene: &mut BuildScene, ctx: &egui::Context, fill: bool) {
        if !matches!(self.sel.mode, Mode::Vertex | Mode::Edge) {
            crate::modules::notify_brief("Rip works on vertices or edges");
            return;
        }
        let Some(id) = self.sel.active() else { return };
        let rect = self.vp_rect;
        let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(rect.center());
        let cur = Vec2::new(at.x - rect.min.x, at.y - rect.min.y);
        let size = Vec2::new(rect.width(), rect.height());
        let w = scene.world_of(id);
        let cam = self.cam.clone();
        let Some(o) = scene.obj_mut(id) else { return };
        let verts = self.sel.sel_verts(&o.mesh);
        let edges = if self.sel.mode == Mode::Edge { self.sel.edges.clone() } else { HashSet::new() };
        let before = (*o.mesh).clone();
        let made = rip(o.mesh_mut(), &verts, &edges, |p| cam.project(w.transform_point3(p), size).0.distance(cur));
        if made.is_empty() {
            crate::modules::notify_brief("Nothing to rip there. Select an edge or vertex inside the mesh");
            return;
        }
        if fill {
            rip_fill(o.mesh_mut(), &before, &made, &edges);
        }
        o.fix_morphs();
        scene.touch();
        let swap: HashMap<u32, u32> = made.iter().copied().collect();
        let ripped: HashSet<u32> = made.iter().map(|m| m.1).collect();
        let new_edges: HashSet<emesh::Edge> =
            edges.iter().filter_map(|e| Some(emesh::edge_key(*swap.get(&e.0)?, *swap.get(&e.1)?))).collect();
        self.sel.clear_sub();
        if self.sel.mode == Mode::Edge {
            self.sel.edges = new_edges;
        } else {
            self.sel.verts = ripped;
        }
        self.sel.touch();
        self.commit(scene, if fill { "rip fill" } else { "rip" });
        self.set_tool(Tool::Select);
        self.modal_kind = GizmoMode::Translate;
        self.grab_req = true;
    }
}

pub(super) fn island_offsets(m: &emesh::EMesh, sel: &Sel, vs: &[u32], world: &[Vec3], origin: Vec3) -> Vec<Vec3> {
    let slot: HashMap<u32, usize> = vs.iter().enumerate().map(|(k, v)| (*v, k)).collect();
    let mut parent: Vec<usize> = (0..vs.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for (fi, f) in m.faces.iter().enumerate() {
        let whole = sel.mode == Mode::Face && sel.faces.contains(&fi);
        if sel.mode == Mode::Face && !whole {
            continue;
        }
        for k in 0..f.v.len() {
            let (a, b) = (f.v[k], f.v[(k + 1) % f.v.len()]);
            let joins = match sel.mode {
                Mode::Edge => sel.edges.contains(&emesh::edge_key(a, b)),
                _ => true,
            };
            if let (true, Some(&i), Some(&j)) = (joins, slot.get(&a), slot.get(&b)) {
                let (i, j) = (root(&mut parent, i), root(&mut parent, j));
                parent[i] = j;
            }
        }
    }
    let mut sum: HashMap<usize, (Vec3, f32)> = HashMap::new();
    for k in 0..vs.len() {
        let r = root(&mut parent, k);
        let e = sum.entry(r).or_insert((Vec3::ZERO, 0.0));
        e.0 += world[k];
        e.1 += 1.0;
    }
    (0..vs.len())
        .map(|k| {
            let r = root(&mut parent, k);
            sum.get(&r).map_or(Vec3::ZERO, |(total, n)| *total / *n - origin)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum SnapTo {
    #[default]
    Increment,
    Vertex,
    Edge,
    EdgeMiddle,
    EdgePerp,
    Face,
    Volume,
}
impl SnapTo {
    pub const ALL: [SnapTo; 7] =
        [SnapTo::Increment, SnapTo::Vertex, SnapTo::Edge, SnapTo::EdgeMiddle, SnapTo::EdgePerp, SnapTo::Face, SnapTo::Volume];
    pub fn label(self) -> &'static str {
        match self {
            SnapTo::Increment => "Increment",
            SnapTo::Vertex => "Vertex",
            SnapTo::Edge => "Edge",
            SnapTo::EdgeMiddle => "Edge Middle",
            SnapTo::EdgePerp => "Edge Perpendicular",
            SnapTo::Face => "Face",
            SnapTo::Volume => "Volume",
        }
    }
}

pub(super) struct Moving<'a> {
    pub objects: &'a HashSet<ObjId>,
    pub part: Option<(ObjId, &'a HashSet<u32>)>,
}

fn along_segment(ray: (Vec3, Vec3), a: Vec3, b: Vec3) -> Vec3 {
    let (e, w) = (b - a, a - ray.0);
    let (aa, bb, cc, dd, ee) = (e.dot(e), e.dot(ray.1), ray.1.dot(ray.1), e.dot(w), ray.1.dot(w));
    let den = aa * cc - bb * bb;
    let t = if den.abs() < 1e-9 { 0.0 } else { (bb * ee - cc * dd) / den };
    a + e * t.clamp(0.0, 1.0)
}

fn hit_triangle(ray: (Vec3, Vec3), a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (e1, e2) = (b - a, c - a);
    let p = ray.1.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = ray.0 - a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = ray.1.dot(q) / det;
    let t = e2.dot(q) / det;
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 && t > 0.0).then_some(t)
}

pub(super) fn snap_target(
    scene: &BuildScene,
    cam: &camera::Cam,
    size: glam::Vec2,
    mouse: glam::Vec2,
    ray: (Vec3, Vec3),
    to: SnapTo,
    moving: &Moving,
    from: Vec3,
) -> Option<(Vec3, Option<Vec3>)> {
    let (worlds, shown) = (scene.world_matrices(), scene.effective_visible());
    let mut best: Option<(f32, Vec3, Option<Vec3>)> = None;
    let mut offer = |score: f32, at: Vec3, facing: Option<Vec3>| {
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, at, facing));
        }
    };
    for (i, o) in scene.objects.iter().enumerate() {
        if !o.is_mesh() || !shown.get(i).copied().unwrap_or(false) || moving.objects.contains(&o.id) {
            continue;
        }
        let held = moving.part.filter(|m| m.0 == o.id).map(|m| m.1);
        let at = |v: u32| worlds[i].transform_point3(Vec3::from(o.mesh.verts[v as usize]));
        let loose = |v: &u32| held.is_none_or(|h| !h.contains(v));
        let on_screen = |p: Vec3| {
            let (s, depth, front) = cam.project(p, size);
            front.then_some((s, depth))
        };
        match to {
            SnapTo::Increment => return None,
            SnapTo::Vertex => {
                for v in (0..o.mesh.verts.len() as u32).filter(|v| loose(v)) {
                    let p = at(v);
                    if let Some((s, depth)) = on_screen(p) {
                        let far = s.distance(mouse);
                        if far < 20.0 {
                            offer(far + depth * 4.0, p, None);
                        }
                    }
                }
            }
            SnapTo::Edge | SnapTo::EdgeMiddle | SnapTo::EdgePerp => {
                for e in o.mesh.all_edges() {
                    if !loose(&e.0) || !loose(&e.1) {
                        continue;
                    }
                    let (p, q) = (at(e.0), at(e.1));
                    let (Some((s, da)), Some((t, db))) = (on_screen(p), on_screen(q)) else { continue };
                    let far = crate::geom::segment_distance(mouse.to_array(), s.to_array(), t.to_array());
                    if far >= 14.0 {
                        continue;
                    }
                    let point = match to {
                        SnapTo::EdgeMiddle => (p + q) * 0.5,
                        SnapTo::EdgePerp => {
                            let d = q - p;
                            p + d * ((from - p).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0)
                        }
                        _ => along_segment(ray, p, q),
                    };
                    offer(far + (da + db) * 2.0, point, None);
                }
            }
            SnapTo::Face => {
                for f in o.mesh.faces.iter().filter(|f| !f.hidden && f.v.iter().all(|v| loose(v))) {
                    for k in 1..f.v.len().saturating_sub(1) {
                        let (a, b, c) = (at(f.v[0]), at(f.v[k]), at(f.v[k + 1]));
                        if let Some(t) = hit_triangle(ray, a, b, c) {
                            offer(t, ray.0 + ray.1 * t, (b - a).cross(c - a).try_normalize());
                        }
                    }
                }
            }
            SnapTo::Volume => {
                let mut hits: Vec<f32> = o
                    .mesh
                    .faces
                    .iter()
                    .filter(|f| !f.hidden && f.v.iter().all(|v| loose(v)))
                    .flat_map(|f| {
                        (1..f.v.len().saturating_sub(1))
                            .filter_map(|k| hit_triangle(ray, at(f.v[0]), at(f.v[k]), at(f.v[k + 1])))
                            .collect::<Vec<_>>()
                    })
                    .collect();
                hits.sort_by(f32::total_cmp);
                hits.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
                if hits.len() >= 2 {
                    offer(hits[0], ray.0 + ray.1 * ((hits[0] + hits[1]) * 0.5), None);
                }
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/model_ops/tests.rs"]
mod tests;
