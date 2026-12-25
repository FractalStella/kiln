use super::{csg, emesh::*, foliage, meshtools, model::*, sel::*};
use crate::modules::Shared;
use anyhow::Context as _;
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub type R = anyhow::Result<&'static str>;
fn active_mesh<'a>(scene: &'a BuildScene, sel: &Sel) -> Option<&'a Object> {
    sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh())
}
fn with_mesh(scene: &mut BuildScene, sel: &mut Sel, label: &'static str, f: impl FnOnce(&mut Object, &mut Sel)) -> R {
    let id = sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).context("Select a mesh object first")?;
    let o = scene.obj_mut(id).unwrap();
    f(o, sel);
    o.fix_morphs();
    sel.touch();
    scene.touch();
    Ok(label)
}

pub fn set_mode(scene: &BuildScene, sel: &mut Sel, m: Mode) -> anyhow::Result<()> {
    if m == sel.mode {
        return Ok(());
    }
    let o = active_mesh(scene, sel);
    if m != Mode::Object && o.is_none() {
        return Err(anyhow::anyhow!("Select a mesh object first"));
    }
    if let (Some(o), true) = (o, sel.mode != Mode::Object && m != Mode::Object) {
        let v = sel.sel_verts(&o.mesh);
        let from = sel.mode;
        let f = sel.faces.clone();
        sel.clear_sub();
        match m {
            Mode::Vertex => sel.verts = v,
            Mode::Edge => sel.edges = if from == Mode::Face { edges_of_faces(&o.mesh, &f) } else { edges_of_verts(&o.mesh, &v) },
            _ => sel.faces = faces_of_verts(&o.mesh, &v, true),
        }
    } else {
        sel.clear_sub();
    }
    sel.mode = m;
    sel.touch();
    Ok(())
}
/// `shown`: the objects the view draws.
pub fn select_all(scene: &BuildScene, shown: &[bool], sel: &mut Sel) {
    match (sel.mode, active_mesh(scene, sel)) {
        (Mode::Object, _) => {
            let ids = scene.objects.iter().zip(shown).filter(|(o, shown)| **shown && !o.locked).map(|(o, _)| o.id).collect();
            sel.set_objs(ids, scene);
        }
        (m, Some(o)) => {
            sel.clear_sub();
            match m {
                Mode::Vertex => sel.verts = (0..o.mesh.verts.len() as u32).collect(),
                Mode::Edge => sel.edges = o.mesh.all_edges().into_iter().collect(),
                _ => sel.faces = (0..o.mesh.faces.len()).collect(),
            }
            sel.touch();
        }
        _ => {}
    }
}
pub fn select_none(scene: &BuildScene, sel: &mut Sel) {
    if sel.mode == Mode::Object {
        sel.set_objs(vec![], scene);
    } else {
        sel.clear_sub();
        sel.touch();
    }
}
pub fn invert(scene: &BuildScene, shown: &[bool], sel: &mut Sel) {
    if sel.mode == Mode::Object {
        let free = |o: &Object| !o.locked && !sel.objs.contains(&o.id);
        let ids = scene.objects.iter().zip(shown).filter(|(o, shown)| **shown && free(o)).map(|(o, _)| o.id).collect();
        sel.set_objs(ids, scene);
        return;
    }
    let Some(o) = active_mesh(scene, sel) else { return };
    match sel.mode {
        Mode::Vertex => sel.verts = (0..o.mesh.verts.len() as u32).filter(|v| !sel.verts.contains(v)).collect(),
        Mode::Face => sel.faces = (0..o.mesh.faces.len()).filter(|f| !sel.faces.contains(f)).collect(),
        Mode::Edge => sel.edges = o.mesh.all_edges().into_iter().filter(|e| !sel.edges.contains(e)).collect(),
        Mode::Object => {}
    }
    sel.touch();
}
pub fn select_linked(scene: &BuildScene, sel: &mut Sel) {
    let Some(o) = active_mesh(scene, sel) else { return };
    let m = &o.mesh;
    let all = linked_verts(m, &sel.sel_verts(m));
    match sel.mode {
        Mode::Face => sel.faces = faces_of_verts(m, &all, true),
        Mode::Vertex => sel.verts = all,
        Mode::Edge => sel.edges = edges_of_verts(m, &all),
        _ => {}
    }
    sel.touch();
}
pub fn grow(scene: &BuildScene, sel: &mut Sel) {
    let Some(o) = active_mesh(scene, sel) else { return };
    let m = &o.mesh;
    let from = sel.sel_verts(m);
    let f = faces_of_verts(m, &from, false);
    let mut nv = verts_of_faces(m, &f);
    let mut wired: HashSet<Edge> = HashSet::new();
    for e in m.wire_edges() {
        if from.contains(&e.0) || from.contains(&e.1) {
            nv.extend([e.0, e.1]);
            wired.insert(e);
        }
    }
    nv.extend(from.iter().copied());
    sel.clear_sub();
    match sel.mode {
        Mode::Vertex => sel.verts = nv,
        Mode::Face => sel.faces = f,
        Mode::Edge => {
            sel.edges = edges_of_faces(m, &f);
            sel.edges.extend(wired);
        }
        _ => {}
    }
    sel.touch();
}
pub fn select_children(scene: &BuildScene, sel: &mut Sel) {
    let mut out: Vec<ObjId> = sel.objs.clone();
    for o in &scene.objects {
        if !out.contains(&o.id) && sel.objs.iter().any(|a| scene.is_descendant(o, *a)) {
            out.push(o.id);
        }
    }
    sel.set_objs(out, scene);
}

pub fn delete_selection(scene: &mut BuildScene, sel: &mut Sel) -> R {
    if sel.mode == Mode::Object {
        if sel.objs.is_empty() {
            return Err(anyhow::anyhow!("Nothing selected"));
        }
        let ids: HashSet<ObjId> = sel.objs.iter().copied().collect();
        super::rig::delete_bones(scene, &ids);
        scene.delete_objects(&ids);
        sel.objs.clear();
        sel.touch();
        return Ok("delete");
    }
    with_mesh(scene, sel, "delete elements", |o, s| {
        let m = o.mesh_mut();
        match s.mode {
            Mode::Face => delete_faces(m, &s.faces),
            Mode::Vertex => delete_verts(m, &s.verts),
            _ => delete_edges(m, &s.edges),
        }
        s.clear_sub();
    })
}
/// Puts copies of these objects a grid step beside them, with their skeletons, and picks them. A copy hangs on the copy of its
/// parent, or on the parent itself when that was not copied (on nothing when it is not in this scene).
pub fn add_copies(scene: &mut BuildScene, sel: &mut Sel, originals: &[Object]) {
    let mut map = HashMap::new();
    let mut ids = vec![];
    let step = Vec3::new(scene.grid, 0.0, scene.grid);
    // Asked before the copies are in: one of them can get the number that its parent had in another scene.
    let here: HashSet<ObjId> = scene.objects.iter().map(|o| o.id).collect();
    for s in originals {
        let mut c = s.clone();
        c.id = scene.alloc_obj_id();
        c.name = scene.unique_name(&s.name, None);
        c.rev = next_gen();
        map.insert(s.id, c.id);
        ids.push(c.id);
        scene.objects.push(c);
        scene.reindex();
    }
    for &id in &ids {
        let parent = scene.obj(id).and_then(|o| o.parent);
        let copied = parent.and_then(|p| map.get(&p).copied());
        let kept = parent.filter(|p| here.contains(p));
        let Some(o) = scene.obj_mut(id) else { continue };
        o.parent = copied.or(kept);
        // What hangs on a copy moves with it.
        if copied.is_none() {
            o.pos[0] += step.x;
            o.pos[2] += step.z;
        }
    }
    let extra = dup_skeletons(scene, &ids, &mut map, step);
    ids.extend(extra);
    scene.touch();
    sel.set_objs(ids, scene);
}
pub fn duplicate(scene: &mut BuildScene, sel: &mut Sel) -> R {
    if sel.mode == Mode::Object {
        let originals: Vec<Object> = sel.objs.iter().filter_map(|id| scene.obj(*id).cloned()).collect();
        add_copies(scene, sel, &originals);
        return Ok("duplicate");
    }
    if sel.sub_count() == 0 {
        return Err(anyhow::anyhow!("Duplicate: select something in the mesh first"));
    }
    with_mesh(scene, sel, "duplicate elements", |o, s| {
        let m = o.mesh_mut();
        duplicate_elements(m, s)
    })
}
fn duplicate_elements(m: &mut EMesh, s: &mut Sel) {
    let chosen = s.sel_verts(m);
    let faces: HashSet<usize> = match s.mode {
        Mode::Face => s.faces.clone(),
        Mode::Vertex => faces_of_verts(m, &s.verts, true),
        _ => {
            let es = &s.edges;
            m.faces
                .iter()
                .enumerate()
                .filter(|(_, f)| (0..f.v.len()).all(|k| es.contains(&edge_key(f.v[k], f.v[(k + 1) % f.v.len()]))))
                .map(|(i, _)| i)
                .collect()
        }
    };
    let covered = edges_of_faces(m, &faces);
    let edges: Vec<Edge> = match s.mode {
        Mode::Face => vec![],
        Mode::Edge => s.edges.iter().copied().filter(|e| !covered.contains(e)).collect(),
        _ => edges_of_verts(m, &s.verts).into_iter().filter(|e| !covered.contains(e)).collect(),
    };
    let mut used: HashSet<u32> = verts_of_faces(m, &faces);
    for e in &edges {
        used.extend([e.0, e.1]);
    }
    let mut order: Vec<u32> = chosen.iter().copied().chain(used).collect();
    order.sort_unstable();
    order.dedup();
    let mut map: HashMap<u32, u32> = HashMap::new();
    for i in order {
        m.verts.push(m.verts[i as usize]);
        map.insert(i, m.verts.len() as u32 - 1);
    }
    let base = m.faces.len();
    let mut fs: Vec<usize> = faces.into_iter().collect();
    fs.sort_unstable();
    for fi in fs {
        let f = m.faces[fi].clone();
        let v = f.v.iter().map(|i| map[i]).collect();
        m.faces.push(Face { v, ..f });
    }
    for e in &edges {
        m.add_wire(map[&e.0], map[&e.1]);
    }
    let loose: Vec<u32> = map.values().copied().collect();
    m.wires.extend(loose.iter().map(|&v| [v, v]));
    tidy_wires(m);
    s.clear_sub();
    match s.mode {
        Mode::Face => s.faces = (base..m.faces.len()).collect(),
        Mode::Vertex => s.verts = map.values().copied().collect(),
        _ => {
            let new: HashSet<u32> = map.values().copied().collect();
            s.edges = edges_of_verts(m, &new);
        }
    }
}
pub fn dup_skeletons(scene: &mut BuildScene, ids: &[ObjId], map: &mut HashMap<ObjId, ObjId>, offset: Vec3) -> Vec<ObjId> {
    let mut need: Vec<ObjId> = vec![];
    for &id in ids {
        if let Some(sk) = scene.obj(id).and_then(|o| o.skin.as_ref()) {
            for &j in &sk.joints {
                if map.contains_key(&j) || scene.obj(j).is_none() {
                    continue;
                }
                let mut c = Some(j);
                let mut g = 0;
                while let Some(q) = c {
                    if map.contains_key(&q) || need.contains(&q) || g > 64 {
                        break;
                    }
                    let Some(o) = scene.obj(q) else { break };
                    if q != j && o.kind != ObjKind::Bone {
                        break;
                    }
                    need.push(q);
                    c = o.parent;
                    g += 1;
                }
            }
        }
    }
    need.sort_by_key(|q| scene.depth_of(*q));
    let mut roots = vec![];
    for q in need {
        let Some(src) = scene.obj(q).cloned() else { continue };
        let nid = scene.alloc_obj_id();
        let mut c = src.clone();
        c.id = nid;
        c.name = scene.unique_name(&src.name, None);
        c.rev = next_gen();
        match src.parent.and_then(|p| map.get(&p).copied()) {
            Some(np) => c.parent = Some(np),
            None => {
                let pinv = src.parent.map(|p| scene.world_of(p).inverse()).unwrap_or(Mat4::IDENTITY);
                let d = pinv.transform_vector3(offset);
                for k in 0..3 {
                    c.pos[k] += d[k];
                }
                roots.push(nid);
            }
        }
        map.insert(q, nid);
        scene.objects.push(c);
        scene.reindex();
    }
    for &id in ids {
        if let Some(sk) = scene.obj_mut(id).and_then(|o| o.skin.as_mut()) {
            for j in sk.joints.iter_mut() {
                if let Some(n) = map.get(j) {
                    *j = *n;
                }
            }
        }
    }
    roots
}
pub fn join(scene: &mut BuildScene, sel: &mut Sel) -> R {
    let ids: Vec<ObjId> = sel.objs.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).collect();
    if ids.len() < 2 {
        return Err(anyhow::anyhow!("Select 2+ meshes (active one is kept)"));
    }
    let dst = *ids.last().unwrap();
    let inv = scene.world_of(dst).inverse();
    let mut merged = (*scene.obj(dst).unwrap().mesh).clone();
    let mut rm = HashSet::new();
    for &id in &ids[..ids.len() - 1] {
        let sm = inv * scene.world_of(id);
        let det = sm.determinant() < 0.0;
        let src = scene.obj(id).unwrap().mesh.clone();
        let kids: Vec<ObjId> = scene.objects.iter().filter(|o| o.parent == Some(id)).map(|o| o.id).collect();
        for k in kids {
            scene.set_parent(k, Some(dst));
        }
        append_mesh(&mut merged, &src, &|p| sm.transform_point3(Vec3::from(p)).to_array(), det);
        rm.insert(id);
    }
    {
        let o = scene.obj_mut(dst).unwrap();
        o.mesh = Arc::new(merged);
        o.rev = next_gen();
        o.morphs.clear();
    }
    scene.delete_objects(&rm);
    sel.set_objs(vec![dst], scene);
    Ok("join")
}
pub fn separate(scene: &mut BuildScene, sel: &mut Sel) -> R {
    if sel.mode != Mode::Face || sel.faces.is_empty() {
        return Err(anyhow::anyhow!("Separate needs selected faces"));
    }
    let id = sel.active().unwrap();
    let (name, pos, rot, scl, col, parent) = {
        let o = scene.obj(id).context("no object")?;
        (o.name.clone(), o.pos, o.rot, o.scl, o.collision, o.parent)
    };
    let nm = {
        let o = scene.obj_mut(id).unwrap();
        let f = sel.faces.clone();
        let m = extract_faces(o.mesh_mut(), &f);
        o.morphs.clear();
        m
    };
    let n = scene.add_mesh_object(&format!("{name}_part"), nm);
    {
        let o = scene.obj_mut(n).unwrap();
        o.pos = pos;
        o.rot = rot;
        o.scl = scl;
        o.collision = col;
        o.parent = parent;
    }
    sel.clear_sub();
    sel.mode = Mode::Object;
    sel.objs = vec![n];
    sel.touch();
    scene.touch();
    Ok("separate")
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Anchor {
    Centre,
    Bottom,
    Top,
    Corner,
    Selection,
    World,
    /// A place in the scene, such as the 3D cursor.
    Point(Vec3),
}
/// Changes an object while the objects under it stay where they are in the scene.
pub fn keeping_children(scene: &mut BuildScene, id: ObjId, change: impl FnOnce(&mut BuildScene)) {
    let kids: Vec<(ObjId, Mat4)> = scene.objects.iter().filter(|k| k.parent == Some(id)).map(|k| (k.id, scene.world_of(k.id))).collect();
    change(scene);
    let parent = scene.world_of(id).inverse();
    for (kid, world) in kids {
        if let Some(k) = scene.obj_mut(kid) {
            k.set_local(parent * world);
        }
    }
    scene.touch();
}
/// Puts the points of a mesh somewhere else inside their object, with what is measured in the same space: the places its shape
/// keys give them and its other levels of detail.
pub fn move_points(o: &mut Object, by: Mat4) {
    let place = |p: &mut P3| *p = by.transform_point3(Vec3::from(*p)).to_array();
    let mirrors = by.determinant() < 0.0;
    let m = o.mesh_mut();
    m.verts.iter_mut().for_each(place);
    if mirrors {
        let all = all_faces(m);
        flip_faces(m, &all);
    }
    o.morphs.iter_mut().flat_map(|k| &mut k.verts).for_each(place);
    if let Some(levels) = o.multires.as_deref_mut().filter(|_| !mirrors) {
        levels.move_points(by);
    }
}
/// `move_points` for an object whose own place changes the other way round, so that the shape stays where it is: its bones
/// keep their hold on the points.
pub fn move_points_and_binds(o: &mut Object, by: Mat4) {
    move_points(o, by);
    if by.determinant().abs() < 1e-12 {
        return;
    }
    let back = by.inverse();
    for bind in o.skin.iter_mut().flat_map(|s| &mut s.ibm) {
        *bind = (Mat4::from_cols_array(bind) * back).to_cols_array();
    }
}
/// An error when a mesh to mirror has Multiresolution levels: mirroring turns the faces round, and the finer levels no longer
/// fit them.
pub fn no_levels(scene: &BuildScene, ids: &[ObjId]) -> anyhow::Result<()> {
    match ids.iter().filter_map(|id| scene.obj(*id)).find(|o| o.multires.is_some()) {
        Some(o) => Err(anyhow::anyhow!(
            "This mirrors {}, and its Multiresolution levels cannot follow. Press Apply there first: it keeps only the level on view",
            o.name
        )),
        None => Ok(()),
    }
}
pub fn set_anchor(scene: &mut BuildScene, sel: &Sel, at: Anchor) -> R {
    let mut done = 0;
    for &id in &sel.objs {
        let w = scene.world_of(id);
        let Some(o) = scene.obj(id) else { continue };
        if !o.is_mesh() || o.mesh.verts.is_empty() {
            continue;
        }
        let b = o.mesh.bounds();
        let mid = (b.min + b.max) * 0.5;
        let c = match at {
            Anchor::Centre => mid,
            Anchor::Bottom => glam::Vec3::new(mid.x, b.min.y, mid.z),
            Anchor::Top => glam::Vec3::new(mid.x, b.max.y, mid.z),
            Anchor::Corner => b.min,
            Anchor::World => w.inverse().transform_point3(glam::Vec3::ZERO),
            Anchor::Point(p) => w.inverse().transform_point3(p),
            Anchor::Selection => {
                if sel.active() != Some(id) {
                    continue;
                }
                let v = sel.sel_verts(&o.mesh);
                if v.is_empty() {
                    return Err(anyhow::anyhow!("Pick points, edges or faces first"));
                }
                v.iter().map(|i| glam::Vec3::from(o.mesh.verts[*i as usize])).sum::<glam::Vec3>() / v.len() as f32
            }
        };
        if !c.is_finite() {
            continue;
        }
        let parent_inv = o.parent.map(|p| scene.world_of(p).inverse()).unwrap_or(Mat4::IDENTITY);
        let wc = parent_inv * w * c.extend(1.0);
        let kids: Vec<ObjId> = scene.objects.iter().filter(|k| k.parent == Some(id)).map(|k| k.id).collect();
        for kid in kids {
            if let Some(k) = scene.obj_mut(kid) {
                k.pos = [k.pos[0] - c.x, k.pos[1] - c.y, k.pos[2] - c.z];
            }
        }
        if let Some(o) = scene.obj_mut(id) {
            move_points_and_binds(o, Mat4::from_translation(-c));
            o.pos = [wc.x, wc.y, wc.z];
            done += 1;
        }
    }
    if done == 0 {
        return Err(anyhow::anyhow!("Select a mesh first"));
    }
    scene.touch();
    Ok("set origin")
}
pub fn snap_to_grid(scene: &mut BuildScene, sel: &mut Sel) -> R {
    let g = scene.grid;
    let r = |v: f32| (v / g).round() * g;
    if sel.mode == Mode::Object {
        for &id in &sel.objs {
            if let Some(o) = scene.obj_mut(id) {
                o.pos = o.pos.map(r);
            }
        }
        scene.touch();
        return Ok("snap");
    }
    let w = sel.active().map(|i| scene.world_of(i)).unwrap_or(Mat4::IDENTITY);
    with_mesh(scene, sel, "snap verts", |o, s| {
        let vs = s.sel_verts(&o.mesh);
        let m = o.mesh_mut();
        for i in vs {
            let p = w.transform_point3(Vec3::from(m.verts[i as usize]));
            let q = Vec3::new(r(p.x), r(p.y), r(p.z));
            m.verts[i as usize] = w.inverse().transform_point3(q).to_array();
        }
    })
}
pub fn parent_to_active(scene: &mut BuildScene, sel: &mut Sel) -> R {
    let act = sel.active().context("Select children, then the parent last")?;
    let kids: Vec<ObjId> = sel.objs.iter().copied().filter(|i| *i != act).collect();
    if kids.is_empty() {
        return Err(anyhow::anyhow!("Select child objects, then the parent last (it becomes active)"));
    }
    for k in kids {
        scene.set_parent(k, Some(act));
    }
    sel.touch();
    Ok("parent")
}
pub fn clear_parent(scene: &mut BuildScene, sel: &mut Sel) -> R {
    for id in sel.objs.clone() {
        if scene.obj(id).is_some_and(|o| o.parent.is_some()) {
            scene.set_parent(id, None);
        }
    }
    sel.touch();
    Ok("unparent")
}

pub fn extrude(scene: &mut BuildScene, sel: &mut Sel, dist: f32) -> R {
    if sel.mode != Mode::Face || sel.faces.is_empty() {
        return Err(anyhow::anyhow!("Extrude needs selected faces (press 3)"));
    }
    with_mesh(scene, sel, "extrude", |o, s| {
        let f = s.faces.clone();
        extrude_faces(o.mesh_mut(), &f, dist);
    })
}
pub fn extrude_individual(scene: &mut BuildScene, sel: &mut Sel, dist: f32) -> R {
    if sel.mode != Mode::Face || sel.faces.is_empty() {
        return Err(anyhow::anyhow!("Extrude individually needs selected faces (press 3)"));
    }
    with_mesh(scene, sel, "extrude individually", |o, s| {
        let mut fs: Vec<usize> = s.faces.iter().copied().collect();
        fs.sort_unstable();
        for f in fs {
            super::emesh::extrude_faces(o.mesh_mut(), &[f].into_iter().collect(), dist);
        }
    })
}
pub fn inset(scene: &mut BuildScene, sel: &mut Sel, t: f32) -> R {
    if sel.mode != Mode::Face {
        return Err(anyhow::anyhow!("Inset needs faces"));
    }
    with_mesh(scene, sel, "inset", |o, s| {
        let f = s.faces.clone();
        inset_faces(o.mesh_mut(), &f, t);
    })
}
pub fn subdivide(scene: &mut BuildScene, sel: &mut Sel, smooth: bool) -> R {
    let label = if smooth { "smooth subdivide" } else { "subdivide" };
    let part = !smooth && sel.mode == Mode::Face && !sel.faces.is_empty();
    let faces = sel.faces.clone();
    let ids: Vec<ObjId> = if sel.mode == Mode::Object { sel.objs.clone() } else { sel.active().into_iter().collect() };
    let ids: Vec<ObjId> = ids.into_iter().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).collect();
    if ids.is_empty() {
        return Err(anyhow::anyhow!("Select a mesh object first"));
    }
    if ids.iter().any(|i| scene.obj(*i).is_some_and(|o| o.mesh.tri_count() > 500_000)) {
        return Err(anyhow::anyhow!("This mesh is too dense to subdivide again"));
    }
    for id in ids {
        let o = scene.obj_mut(id).unwrap();
        if smooth {
            let r = meshtools::catmull_clark(&o.mesh);
            *o.mesh_mut() = r;
            o.smooth = true;
        } else {
            let m = o.mesh_mut();
            let all = if part { faces.clone() } else { (0..m.faces.len()).collect() };
            if !part && !m.wires.is_empty() {
                let every: HashSet<Edge> = m.wire_edges().collect();
                subdivide_wires(m, &every);
            }
            subdivide_faces(m, &all);
        }
        o.fix_morphs();
    }
    sel.clear_sub();
    sel.touch();
    scene.touch();
    Ok(label)
}
pub fn world_box(o: &Object, w: Mat4) -> (Vec3, Vec3) {
    let (a, b) = BuildScene::local_bounds(o);
    box_through(&w, a, b)
}
pub fn set_cutter(scene: &mut BuildScene, sel: &Sel, on: bool) -> R {
    let mut any = false;
    for id in &sel.objs {
        if let Some(o) = scene.obj_mut(*id) {
            if o.is_mesh() {
                o.cutter = on;
                any = true;
                if on {
                    o.fog = None;
                    o.collision = Collision::None;
                }
            }
        }
    }
    if !any {
        return Err(anyhow::anyhow!("Select a mesh first"));
    }
    scene.touch();
    Ok(if on { "make hole shape" } else { "hole shape back to mesh" })
}
/// Cuts the picked hole shapes, or every one that is `shown`, out of the shown meshes they touch.
pub fn apply_cutters(scene: &mut BuildScene, shown: &[bool], sel: &mut Sel) -> R {
    let world = scene.world_matrices();
    let picked: Vec<ObjId> = sel.objs.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.cutter)).collect();
    let cutters: Vec<ObjId> = if picked.is_empty() {
        scene.objects.iter().enumerate().filter(|(i, o)| o.cutter && shown[*i]).map(|(_, o)| o.id).collect()
    } else {
        picked
    };
    if cutters.is_empty() {
        return Err(anyhow::anyhow!("Add a hole shape first"));
    }
    let (mut used, mut cut, mut err) = (HashSet::new(), vec![], None);
    for cid in &cutters {
        let ci = scene.idx(*cid).context("Hole shape is gone")?;
        let (cw, cm) = (world[ci], scene.objects[ci].mesh.clone());
        let (cmn, cmx) = world_box(&scene.objects[ci], cw);
        let only = scene.objects[ci].cutter_target.filter(|t| scene.obj(*t).is_some());
        let targets: Vec<usize> = scene
            .objects
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                shown[*i]
                    && o.is_mesh()
                    && !o.cutter
                    && o.fog.is_none()
                    && !o.locked
                    && !o.mesh.verts.is_empty()
                    && only.is_none_or(|t| t == o.id)
            })
            .filter(|(i, o)| {
                let (a, b) = world_box(o, world[*i]);
                a.cmple(cmx).all() && b.cmpge(cmn).all()
            })
            .map(|(i, _)| i)
            .collect();
        for i in targets {
            let o = &scene.objects[i];
            if o.skin.is_some() {
                err = Some(format!("{} is skinned, so it was not cut", o.name));
                continue;
            }
            let mut count: HashMap<Option<u32>, u32> = HashMap::new();
            for f in &o.mesh.faces {
                *count.entry(f.m).or_insert(0) += 1;
            }
            let mat = count.into_iter().max_by_key(|c| c.1).and_then(|c| c.0);
            let mut shape = (*cm).clone();
            for f in &mut shape.faces {
                f.m = mat;
                f.c = None;
                f.tag = 0;
                f.tx = Tx::default();
            }
            match csg::boolean(&o.mesh, &shape, world[i].inverse() * cw, csg::BoolOp::Subtract) {
                Ok(m) => {
                    let id = o.id;
                    let t = &mut scene.objects[i];
                    *t.mesh_mut() = m;
                    t.fix_morphs();
                    used.insert(*cid);
                    if !cut.contains(&id) {
                        cut.push(id);
                    }
                }
                Err(e) => {
                    if !e.to_string().contains("do not overlap") {
                        err = Some(format!("{e:#}"));
                    }
                }
            }
        }
    }
    if cut.is_empty() {
        return Err(anyhow::Error::msg(err.unwrap_or("The hole shape does not touch a visible, unlocked mesh".into())));
    }
    scene.delete_objects(&used);
    sel.set_objs(cut, scene);
    sel.touch();
    scene.touch();
    Ok("cut hole")
}
pub fn boolean(scene: &mut BuildScene, sel: &mut Sel, op: csg::BoolOp) -> R {
    let label = match op {
        csg::BoolOp::Subtract => "cut with object",
        csg::BoolOp::Union => "merge objects",
        csg::BoolOp::Intersect => "keep overlap",
    };
    let cutter = active_mesh(scene, sel).map(|o| o.id).context("Click the target, then Shift-click the cutter")?;
    let targets: Vec<ObjId> = sel.objs.iter().copied().filter(|i| *i != cutter && scene.obj(*i).is_some_and(|o| o.is_mesh())).collect();
    if targets.is_empty() {
        return Err(anyhow::anyhow!("Click the target, then Shift-click the cutter"));
    }
    let (cm, cw) = (scene.obj(cutter).unwrap().mesh.clone(), scene.world_of(cutter));
    let mut res = vec![];
    for id in &targets {
        let o = scene.obj(*id).unwrap();
        if o.skin.is_some() {
            return Err(anyhow::anyhow!("{} is skinned: booleans do not work on skinned meshes", o.name));
        }
        res.push(csg::boolean(&o.mesh, &cm, scene.world_of(*id).inverse() * cw, op)?);
    }
    for (id, m) in targets.iter().zip(res) {
        let o = scene.obj_mut(*id).unwrap();
        *o.mesh_mut() = m;
        o.fix_morphs();
    }
    scene.obj_mut(cutter).unwrap().visible = false;
    sel.set_objs(targets, scene);
    sel.touch();
    scene.touch();
    Ok(label)
}
pub fn merge_into(scene: &mut BuildScene, sel: &mut Sel, from: &HashSet<u32>, to: u32) -> R {
    with_mesh(scene, sel, "merge vertices", |o, s| {
        let m = o.mesh_mut();
        for f in &mut m.faces {
            for i in f.v.iter_mut() {
                if from.contains(i) {
                    *i = to;
                }
            }
        }
        for w in &mut m.wires {
            for i in w.iter_mut() {
                if from.contains(i) {
                    *i = to;
                }
            }
        }
        remove_degenerate(m);
        tidy_wires(m);
        compact(m);
        s.clear_sub();
    })
}
pub fn merge_center(scene: &mut BuildScene, sel: &mut Sel, islands: bool) -> R {
    let vs = {
        let o = active_mesh(scene, sel).context("Select a mesh")?;
        sel.sel_verts(&o.mesh)
    };
    if vs.len() < 2 {
        return Err(anyhow::anyhow!("Select two or more vertices"));
    }
    with_mesh(scene, sel, if islands { "collapse" } else { "merge at centre" }, |o, s| {
        let m = o.mesh_mut();
        let groups: Vec<Vec<u32>> = if !islands {
            vec![vs.iter().copied().collect()]
        } else {
            let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
            for (a, b) in m.all_edges() {
                if vs.contains(&a) && vs.contains(&b) {
                    adj.entry(a).or_default().push(b);
                    adj.entry(b).or_default().push(a);
                }
            }
            let mut seen: HashSet<u32> = HashSet::new();
            let mut out = vec![];
            for &v in &vs {
                if !seen.insert(v) {
                    continue;
                }
                let mut g = vec![v];
                let mut k = 0;
                while k < g.len() {
                    for &n in adj.get(&g[k]).map(|x| x.as_slice()).unwrap_or(&[]) {
                        if seen.insert(n) {
                            g.push(n);
                        }
                    }
                    k += 1;
                }
                out.push(g);
            }
            out
        };
        for g in groups {
            let c = m.centroid(g.iter());
            for v in g {
                m.verts[v as usize] = c.to_array();
            }
        }
        merge_verts(m, 1e-6, Some(&vs));
        s.clear_sub();
    })
}
pub fn symmetrize_axis(scene: &mut BuildScene, sel: &mut Sel, axis: usize, dir: f32) -> R {
    with_mesh(scene, sel, "symmetrize", |o, s| {
        symmetrize(o.mesh_mut(), dir, axis);
        s.clear_sub();
    })
}
pub fn add_reference(
    scene: &mut BuildScene,
    sel: &mut Sel,
    shared: &mut Shared,
    name: &str,
    w: u32,
    h: u32,
    mut rgba: Vec<u8>,
    axis: u8,
    opacity: f32,
) -> ObjId {
    for p in rgba.chunks_exact_mut(4) {
        p[3] = (p[3] as f32 * opacity) as u8;
    }
    let tex = shared.add_texture(&format!("ref_{name}"), w, h, rgba);
    let mat = scene.new_material(&format!("ref_{name}"), Some(tex));
    if let Some(m) = scene.mat_mut(mat) {
        m.unlit = true;
        m.alpha = AlphaMode::Blend;
        m.double_sided = true;
    }
    let (hh, hw) = (1.0f32, h.max(1) as f32 / 2.0 / w.max(1) as f32);
    let (sx, sy) = (if hw > 0.0 { 1.0 / (2.0 * hw) } else { 1.0 }, hh);
    let v: Vec<P3> = match axis {
        0 => vec![[-sx, 2.0 * sy, -2.0], [sx, 2.0 * sy, -2.0], [sx, 0.0, -2.0], [-sx, 0.0, -2.0]],
        1 => vec![[-2.0, 2.0 * sy, sx], [-2.0, 2.0 * sy, -sx], [-2.0, 0.0, -sx], [-2.0, 0.0, sx]],
        _ => vec![[-sx, -0.01, -sy], [sx, -0.01, -sy], [sx, -0.01, sy], [-sx, -0.01, sy]],
    };
    let mut f = Face::new(vec![0, 1, 2, 3], Some(mat));
    f.uv = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    f.tx.auto = false;
    let id = scene.add_mesh_object(
        &format!("Reference {}", ["front", "side", "top"][axis as usize]),
        EMesh { verts: v, faces: vec![f], ..Default::default() },
    );
    if let Some(o) = scene.obj_mut(id) {
        o.reference = true;
        o.locked = true;
    }
    scene.touch();
    let _ = sel;
    id
}
pub fn set_reference_opacity(scene: &BuildScene, shared: &mut Shared, opacity: f32) {
    let ids: Vec<u32> = scene
        .objects
        .iter()
        .filter(|o| o.reference)
        .flat_map(|o| o.mesh.faces.iter().filter_map(|f| f.m))
        .filter_map(|m| scene.mat(m).and_then(|m| m.tex))
        .collect();
    for t in shared.textures.iter_mut().filter(|t| ids.contains(&t.id)) {
        let mut px = (*t.rgba).clone();
        // The see-through parts of the picture stay see-through: its most solid pixel shows the opacity it has now.
        let now = px.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0).max(1) as f32;
        for p in px.chunks_exact_mut(4) {
            p[3] = (p[3] as f32 / now * opacity * 255.0).round() as u8;
        }
        t.rgba = Arc::new(px);
        t.rev += 1;
    }
}
pub fn auto_skin(scene: &mut BuildScene, sel: &Sel) -> R {
    let bones: Vec<ObjId> = scene.objects.iter().filter(|o| o.kind == ObjKind::Bone).map(|o| o.id).collect();
    if bones.is_empty() {
        return Err(anyhow::anyhow!("Draw bones first with the Bone tool"));
    }
    let meshes: Vec<ObjId> = sel
        .objs
        .iter()
        .copied()
        .filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.verts.is_empty() && !o.reference))
        .collect();
    if meshes.is_empty() {
        return Err(anyhow::anyhow!("Select a mesh to skin"));
    }
    for id in meshes {
        let w = scene.world_of(id);
        let inv = w.inverse();
        let segs: Vec<(Vec3, Vec3)> = bones
            .iter()
            .map(|b| {
                let m = scene.world_of(*b);
                let l = scene.obj(*b).map_or(1.0, |o| o.length);
                (inv.transform_point3(m.transform_point3(Vec3::ZERO)), inv.transform_point3(m.transform_point3(Vec3::Y * l)))
            })
            .collect();
        let ibm: Vec<[f32; 16]> = bones.iter().map(|b| (scene.world_of(*b).inverse() * w).to_cols_array()).collect();
        let o = scene.obj(id).unwrap();
        let (j, wg) = meshtools::auto_weights(&o.mesh, &segs);
        let o = scene.obj_mut(id).unwrap();
        o.skin = Some(Skin { joints: bones.clone(), ibm, j, w: wg });
        o.rev = next_gen();
    }
    scene.touch();
    Ok("skin to bones")
}
pub fn fill_selection(scene: &mut BuildScene, sel: &mut Sel, mat: Option<MatId>) -> R {
    let o = active_mesh(scene, sel).context("Select a mesh object first")?;
    let vs = sel.sel_verts(&o.mesh);
    let id = o.id;
    let mut m = (*o.mesh).clone();
    if vs.len() == 2 {
        let two: Vec<u32> = vs.into_iter().collect();
        let edge = edge_key(two[0], two[1]);
        if m.all_edges().contains(&edge) {
            return Err(anyhow::anyhow!("These two are already joined by an edge"));
        }
        m.add_wire(edge.0, edge.1);
        tidy_wires(&mut m);
        let o = scene.obj_mut(id).unwrap();
        *o.mesh_mut() = m;
        o.fix_morphs();
        sel.mode = Mode::Edge;
        sel.clear_sub();
        sel.edges.insert(edge);
        sel.touch();
        scene.touch();
        return Ok("make edge");
    }
    let fi = meshtools::fill(&mut m, &vs, mat)?;
    tidy_wires(&mut m);
    let o = scene.obj_mut(id).unwrap();
    *o.mesh_mut() = m;
    sel.mode = Mode::Face;
    sel.clear_sub();
    sel.faces.insert(fi);
    sel.touch();
    scene.touch();
    Ok("fill")
}
pub fn bridge_selection(scene: &mut BuildScene, sel: &mut Sel) -> R {
    if sel.mode != Mode::Edge {
        return Err(anyhow::anyhow!("Bridge: select two edge loops in edge mode"));
    }
    let o = active_mesh(scene, sel).context("Select a mesh object first")?;
    let id = o.id;
    let mut m = (*o.mesh).clone();
    meshtools::bridge(&mut m, &sel.edges)?;
    let o = scene.obj_mut(id).unwrap();
    *o.mesh_mut() = m;
    sel.clear_sub();
    sel.touch();
    scene.touch();
    Ok("bridge")
}
pub fn dissolve_selection(scene: &mut BuildScene, sel: &mut Sel) -> R {
    let o = active_mesh(scene, sel).context("Select a mesh object first")?;
    let id = o.id;
    let mut m = (*o.mesh).clone();
    let n = match sel.mode {
        Mode::Edge => meshtools::dissolve(&mut m, &sel.edges.iter().copied().collect::<Vec<_>>(), &[]),
        Mode::Vertex => meshtools::dissolve(&mut m, &[], &sel.verts.iter().copied().collect::<Vec<_>>()),
        Mode::Face => {
            let e = meshtools::inner_edges(&m, &sel.faces);
            meshtools::dissolve(&mut m, &e, &[])
        }
        Mode::Object => 0,
    };
    if n == 0 && sel.mode != Mode::Vertex {
        return Err(anyhow::anyhow!("Nothing to dissolve: select edges between faces, or neighbouring faces"));
    }
    let o = scene.obj_mut(id).unwrap();
    *o.mesh_mut() = m;
    o.fix_morphs();
    sel.clear_sub();
    sel.touch();
    scene.touch();
    Ok("dissolve")
}
pub fn recalc_selection(scene: &mut BuildScene, sel: &mut Sel) -> R {
    with_mesh(scene, sel, "recalculate normals", |o, _| meshtools::recalc_normals(o.mesh_mut()))
}
pub fn knife(scene: &mut BuildScene, sel: &mut Sel, pts: &[Vec3], eye: Vec3) -> R {
    let o = active_mesh(scene, sel).context("Select a mesh object first")?;
    let id = o.id;
    let m = meshtools::cut_path(&o.mesh, pts, eye)?;
    let o = scene.obj_mut(id).unwrap();
    *o.mesh_mut() = m;
    o.fix_morphs();
    sel.clear_sub();
    sel.touch();
    scene.touch();
    Ok("knife")
}
pub fn flip(scene: &mut BuildScene, sel: &mut Sel) -> R {
    with_mesh(scene, sel, "flip normals", |o, s| {
        let m = o.mesh_mut();
        let fs: Vec<usize> = if s.mode == Mode::Face { s.faces.iter().copied().collect() } else { (0..m.faces.len()).collect() };
        flip_faces(m, &fs);
    })
}
pub fn weld(scene: &mut BuildScene, sel: &mut Sel, eps: f32) -> R {
    with_mesh(scene, sel, "merge vertices", |o, s| {
        let only = if s.mode != Mode::Object {
            let v = s.sel_verts(&o.mesh);
            if v.is_empty() { None } else { Some(v) }
        } else {
            None
        };
        merge_verts(o.mesh_mut(), eps, only.as_ref());
        s.clear_sub();
    })
}
pub fn mirror(scene: &mut BuildScene, sel: &Sel, axis: usize) -> R {
    no_levels(scene, &sel.objs)?;
    let mut over = Vec3::ONE;
    over[axis] = -1.0;
    for &id in &sel.objs {
        if let Some(o) = scene.obj_mut(id).filter(|o| o.is_mesh()) {
            move_points(o, Mat4::from_scale(over));
        }
    }
    scene.touch();
    Ok("mirror")
}

pub fn bevel(scene: &mut BuildScene, sel: &mut Sel, w: f32) -> R {
    let id = sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).context("Select a mesh object first")?;
    let o = scene.obj_mut(id).unwrap();
    let et = EdgeTable::build(&o.mesh);
    let edges: HashSet<Edge> = match sel.mode {
        Mode::Edge => sel.edges.clone(),
        Mode::Face => et
            .edges
            .iter()
            .zip(&et.faces)
            .filter(|(_, f)| (sel.faces.contains(&(f[0] as usize))) != (f[1] != u32::MAX && sel.faces.contains(&(f[1] as usize))))
            .map(|(e, _)| *e)
            .collect(),
        Mode::Vertex => et.edges.iter().filter(|e| sel.verts.contains(&e.0) || sel.verts.contains(&e.1)).copied().collect(),
        Mode::Object => et.edges.iter().copied().collect(),
    };
    let mut mesh = (*o.mesh).clone();
    super::bevel::bevel_edges(&mut mesh, &edges, w.max(0.001))?;
    o.mesh = Arc::new(mesh);
    o.rev = next_gen();
    o.morphs.clear();
    sel.clear_sub();
    sel.touch();
    scene.touch();
    Ok("bevel")
}

pub fn assign_material(scene: &mut BuildScene, sel: &Sel, mat: MatId) -> R {
    if sel.mode == Mode::Object {
        for &id in &sel.objs {
            if let Some(o) = scene.obj_mut(id) {
                if o.is_mesh() {
                    for f in o.mesh_mut().faces.iter_mut() {
                        f.m = Some(mat);
                    }
                }
            }
        }
        scene.touch();
        return Ok("assign material");
    }
    let id = sel.active().context("no object")?;
    let o = scene.obj_mut(id).context("no object")?;
    let fs = sel.sel_faces(&o.mesh);
    let m = o.mesh_mut();
    for fi in fs {
        if let Some(f) = m.faces.get_mut(fi) {
            f.m = Some(mat);
        }
    }
    scene.touch();
    Ok("assign material")
}
pub fn target_faces(scene: &BuildScene, sel: &Sel) -> Option<(ObjId, Vec<usize>)> {
    let o = active_mesh(scene, sel)?;
    Some((
        o.id,
        match sel.mode {
            Mode::Object => (0..o.mesh.faces.len()).collect(),
            _ => sel.sel_faces(&o.mesh).into_iter().collect(),
        },
    ))
}
pub fn edit_tx(scene: &mut BuildScene, sel: &Sel, label: &'static str, f: impl Fn(&mut Face)) -> R {
    let (id, fs) = target_faces(scene, sel).context("Select a mesh")?;
    let o = scene.obj_mut(id).unwrap();
    let m = o.mesh_mut();
    for fi in fs {
        if let Some(face) = m.faces.get_mut(fi) {
            f(face);
        }
    }
    scene.touch();
    Ok(label)
}
pub fn fit_uv(scene: &mut BuildScene, sel: &Sel, size_of: &dyn Fn(Option<u32>) -> (u32, u32)) -> R {
    let (id, fs) = target_faces(scene, sel).context("Select a mesh")?;
    let texel = scene.texel;
    let wmx = scene.world_of(id);
    let o = scene.obj_mut(id).unwrap();
    let scl = o.scl;
    let m = o.mesh_mut();
    for fi in fs {
        let mut f = m.faces[fi].clone();
        f.tx = Tx { world: f.tx.world, ..Tx::default() };
        let (w, h) = size_of(f.m);
        let uv = super::emesh::project_face_w(m, &f, scl, Some(&wmx), w, h, texel);
        let (us, vs): (Vec<f32>, Vec<f32>) = (uv.iter().map(|u| u[0]).collect(), uv.iter().map(|u| u[1]).collect());
        let fold = |v: &[f32], g: fn(f32, f32) -> f32, i: f32| v.iter().copied().fold(i, g);
        let du = (fold(&us, f32::max, f32::MIN) - fold(&us, f32::min, f32::MAX)).max(1e-6);
        let dv = (fold(&vs, f32::max, f32::MIN) - fold(&vs, f32::min, f32::MAX)).max(1e-6);
        f.tx.sx = du;
        f.tx.sy = dv;
        f.tx.ox = -fold(&us, f32::min, f32::MAX) * w as f32 / du;
        f.tx.oy = -fold(&vs, f32::min, f32::MAX) * h as f32 / dv;
        f.tx.auto = true;
        m.faces[fi] = f;
    }
    scene.touch();
    Ok("fit texture to face")
}
pub fn apply_vertex_color(scene: &mut BuildScene, sel: &mut Sel, rgb: [f32; 3]) -> R {
    if sel.mode == Mode::Object {
        for &id in &sel.objs.clone() {
            if let Some(o) = scene.obj_mut(id) {
                if o.is_mesh() {
                    for f in o.mesh_mut().faces.iter_mut() {
                        f.c = Some(vec![rgb; f.v.len()]);
                    }
                }
            }
        }
        scene.touch();
        return Ok("vertex colour");
    }
    with_mesh(scene, sel, "vertex colour", |o, s| {
        if s.mode == Mode::Face {
            let f = s.faces.clone();
            set_face_colors(o.mesh_mut(), &f, rgb);
        } else {
            let v = s.sel_verts(&o.mesh);
            set_vert_colors(o.mesh_mut(), &v, rgb);
        }
    })
}
pub fn paint_at(scene: &mut BuildScene, id: ObjId, world_pt: Vec3, radius: f32, target: [f32; 3], st: f32) {
    let w = scene.world_of(id);
    let lp = w.inverse().transform_point3(world_pt);
    let Some(o) = scene.obj_mut(id) else { return };
    let rad = radius / w.determinant().abs().cbrt().max(1e-3);
    let m = o.mesh_mut();
    let (verts, faces) = (&m.verts, &mut m.faces);
    faces.par_iter_mut().for_each(|f| {
        for k in 0..f.v.len() {
            let d = (Vec3::from(verts[f.v[k] as usize]) - lp).length();
            if d > rad {
                continue;
            }
            let wt = (1.0 - d / rad) * st.abs().min(1.0);
            let n = f.v.len();
            let c = f.c.get_or_insert_with(|| vec![[1.0; 3]; n]);
            for ch in 0..3 {
                c[k][ch] += (target[ch] - c[k][ch]) * wt;
            }
        }
    });
    scene.touch();
}
pub fn bake_light(scene: &mut BuildScene, sel: &Sel, gradient: bool) -> R {
    let e = scene.env.clone();
    let ids: Vec<ObjId> = if sel.objs.is_empty() { scene.objects.iter().map(|o| o.id).collect() } else { sel.objs.clone() };
    let l = -e.sun_dir();
    let amb: Vec<f32> = e.ambient.iter().map(|c| c * e.ambient_energy).collect();
    let sun: Vec<f32> = e.sun.color.iter().map(|c| c * e.sun.energy).collect();
    for id in ids {
        let w = scene.world_of(id);
        let Some(o) = scene.obj_mut(id).filter(|o| o.is_mesh()) else { continue };
        let ys: Vec<f32> = o.mesh.verts.iter().map(|v| w.transform_point3(Vec3::from(*v)).y).collect();
        let y0 = ys.iter().cloned().fold(f32::MAX, f32::min);
        let y1 = ys.iter().cloned().fold(f32::MIN, f32::max);
        let turn = glam::Mat3::from_mat4(w).inverse().transpose();
        let m = o.mesh_mut();
        let norms: Vec<Vec3> = m.faces.iter().map(|f| (turn * m.face_normal(f)).normalize_or_zero()).collect();
        for (f, n) in m.faces.iter_mut().zip(norms) {
            let d = n.dot(l).max(0.0);
            f.c = Some(
                f.v.iter()
                    .map(|&vi| {
                        if gradient {
                            let t = (ys[vi as usize] - y0) / (y1 - y0).max(0.001);
                            let k = 0.35 + 0.65 * t;
                            [k, k, k]
                        } else {
                            [(amb[0] + sun[0] * d).min(1.0), (amb[1] + sun[1] * d).min(1.0), (amb[2] + sun[2] * d).min(1.0)]
                        }
                    })
                    .collect(),
            );
        }
    }
    scene.touch();
    Ok(if gradient { "height gradient" } else { "bake light" })
}

pub fn foliage_mat(scene: &mut BuildScene, shared: &mut Shared, tag: u8) -> MatId {
    let name = tag::name(tag);
    if let Some(m) = scene.materials.iter().find(|m| m.foliage_tag.as_deref() == Some(name)) {
        if m.tex.is_none_or(|t| shared.texture(t).is_some()) {
            return m.id;
        }
    }
    let (px, alpha) = foliage::generate(name, 64);
    let tid = shared.add_texture(foliage::label(name), 64, 64, px);
    let id = scene.new_material(name, Some(tid));
    let m = scene.mat_mut(id).unwrap();
    m.foliage_tag = Some(name.into());
    if alpha {
        m.alpha = AlphaMode::Cutout;
        m.double_sided = true;
    }
    id
}
pub fn snap(v: f32, g: f32, on: bool) -> f32 {
    if on { (v / g).round() * g } else { v }
}
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rot_y: f32,
    pub snap: bool,
}
pub fn add_primitive(
    scene: &mut BuildScene,
    sel: &mut Sel,
    shared: &mut Shared,
    key: &str,
    at: &Place,
    active_mat: Option<MatId>,
) -> Option<ObjId> {
    let p = PRIMS.iter().find(|p| p.key == key)?;
    if p.compound {
        return Some(add_humanoid(scene, sel, at, active_mat));
    }
    let mut mesh = make_prim(key)?;
    let mut need: Vec<u8> = mesh.faces.iter().map(|f| f.tag).filter(|t| *t != 0).collect();
    need.sort_unstable();
    need.dedup();
    let mats: HashMap<u8, MatId> = need.into_iter().map(|t| (t, foliage_mat(scene, shared, t))).collect();
    for f in mesh.faces.iter_mut() {
        f.m = if f.tag != 0 { mats.get(&f.tag).copied() } else { active_mat };
    }
    let bb = mesh.bounds();
    let id = scene.add_mesh_object(p.label.split(' ').next().unwrap_or("Mesh"), mesh);
    let g = scene.grid;
    let o = scene.obj_mut(id).unwrap();
    o.pos = [snap(at.x, g, at.snap), at.y - bb.min.y, snap(at.z, g, at.snap)];
    o.rot = [0.0, at.rot_y, 0.0];
    if key == "room" {
        o.collision = Collision::Trimesh;
    }
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    Some(id)
}
pub fn add_humanoid(scene: &mut BuildScene, sel: &mut Sel, at: &Place, active_mat: Option<MatId>) -> ObjId {
    let mut ids: HashMap<String, ObjId> = HashMap::new();
    let mut root = 0;
    let g = scene.grid;
    for p in humanoid_spec(1.0) {
        let mut m = p.mesh;
        for f in m.faces.iter_mut() {
            f.m = active_mat;
        }
        let id = scene.add_mesh_object(&p.name, m);
        let o = scene.obj_mut(id).unwrap();
        o.pos = p.pos;
        o.parent = p.parent.as_ref().and_then(|n| ids.get(n).copied());
        if p.parent.is_none() {
            root = id;
        }
        ids.insert(p.name, id);
    }
    let o = scene.obj_mut(root).unwrap();
    o.pos = [snap(at.x, g, at.snap), at.y + 0.99, snap(at.z, g, at.snap)];
    o.rot = [0.0, at.rot_y, 0.0];
    scene.touch();
    sel.mode = Mode::Object;
    sel.set_objs(vec![root], scene);
    root
}
pub fn add_entity(scene: &mut BuildScene, sel: &mut Sel, kind: &str, at: &Place) -> ObjId {
    let (name, k) = match kind {
        "spawn" => ("PlayerSpawn", ObjKind::Spawn),
        "empty" => ("Entity", ObjKind::Empty),
        "spot" => ("Spot", ObjKind::Light),
        "dir" => ("Sun", ObjKind::Light),
        _ => ("Light", ObjKind::Light),
    };
    let id = scene.add_object(name, k);
    let g = scene.grid;
    let o = scene.obj_mut(id).unwrap();
    match kind {
        "spawn" => {
            o.props.insert("class".into(), "PlayerSpawn".into());
        }
        "empty" => {
            o.props.insert("class".into(), "Marker".into());
        }
        _ => {
            o.light = Some(Light {
                kind: match kind {
                    "spot" => LightKind::Spot,
                    "dir" => LightKind::Dir,
                    "area" => LightKind::Area,
                    _ => LightKind::Omni,
                },
                ..Default::default()
            });
        }
    }
    o.pos = [snap(at.x, g, at.snap), at.y + if kind == "spawn" { 0.0 } else { 2.0 }, snap(at.z, g, at.snap)];
    o.rot = [0.0, at.rot_y, 0.0];
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    id
}
pub fn add_camera(scene: &mut BuildScene, sel: &mut Sel, p: Vec3, view_rot: Vec3) -> ObjId {
    let id = scene.add_object("Camera", ObjKind::Camera);
    let g = scene.grid;
    let o = scene.obj_mut(id).unwrap();
    o.cam = Some(CameraData::default());
    o.pos = [snap(p.x, g, true), p.y + 1.6, snap(p.z, g, true)];
    o.rot = view_rot.to_array();
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    id
}
pub fn add_bone(scene: &mut BuildScene, sel: &mut Sel, head: Vec3, tail: Vec3, parent: Option<ObjId>) -> ObjId {
    let len = head.distance(tail);
    let q = glam::Quat::from_rotation_arc(Vec3::Y, (tail - head).normalize_or_zero());
    let id = scene.add_object("Bone", ObjKind::Bone);
    let w = Mat4::from_rotation_translation(q, head);
    let pm = parent.map(|p| scene.world_of(p)).unwrap_or(Mat4::IDENTITY);
    let o = scene.obj_mut(id).unwrap();
    o.set_local(pm.inverse() * w);
    o.scl = [1.0; 3];
    o.parent = parent;
    o.length = len;
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    scene.touch();
    id
}
pub fn add_block(
    scene: &mut BuildScene,
    sel: &mut Sel,
    mn: Vec3,
    mx: Vec3,
    room: bool,
    active_mat: Option<MatId>,
    wall: f32,
    roof: bool,
) -> Option<ObjId> {
    let sz = mx - mn;
    if sz.min_element() < 1e-3 {
        return None;
    }
    let mut m = if room { make_shell(sz.x, sz.y, sz.z, wall, roof) } else { make_box(sz.x, sz.y, sz.z) };
    for f in m.faces.iter_mut() {
        f.m = active_mat;
    }
    let id = scene.add_mesh_object(if room { "Room" } else { "Block" }, m);
    let o = scene.obj_mut(id).unwrap();
    o.pos = ((mn + mx) * 0.5).to_array();
    o.collision = Collision::Trimesh;
    if room {
        let t = wall.min(sz.min_element() * 0.3).max(0.01);
        let top = if roof { mx.y - t } else { mx.y + 0.5 };
        let place = (Vec3::from(o.pos), Vec3::from(o.scl));
        o.props.insert("room_out".into(), fmt_boxes(&[(mn, mx)]));
        o.props.insert("room_in".into(), fmt_boxes(&[(mn + Vec3::splat(t), Vec3::new(mx.x - t, top, mx.z - t))]));
        stamp_room(o, place);
    }
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    Some(id)
}
fn fmt_boxes(b: &[(Vec3, Vec3)]) -> String {
    b.iter().map(|(a, c)| format!("{},{},{},{},{},{}", a.x, a.y, a.z, c.x, c.y, c.z)).collect::<Vec<_>>().join(";")
}
fn parse_boxes(s: &str) -> Vec<(Vec3, Vec3)> {
    s.split(';')
        .filter_map(|t| {
            let v: Vec<f32> = t.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 6).then(|| (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5])))
        })
        .collect()
}
fn stamp_room(o: &mut Object, place: (Vec3, Vec3)) {
    o.props.insert("room_at".into(), fmt_boxes(&[place]));
}
pub fn room_boxes(o: &Object, key: &str) -> Vec<(Vec3, Vec3)> {
    let boxes = parse_boxes(o.props.get(key).map(|s| s.as_str()).unwrap_or(""));
    let Some((from, size)) = o.props.get("room_at").map(|s| parse_boxes(s)).and_then(|v| v.first().copied()) else { return boxes };
    let (to, now) = (Vec3::from(o.pos), Vec3::from(o.scl));
    let by = now
        / Vec3::new(
            if size.x.abs() < 1e-5 { 1.0 } else { size.x },
            if size.y.abs() < 1e-5 { 1.0 } else { size.y },
            if size.z.abs() < 1e-5 { 1.0 } else { size.z },
        );
    boxes
        .into_iter()
        .map(|(a, b)| {
            let (a, b) = (to + (a - from) * by, to + (b - from) * by);
            (a.min(b), a.max(b))
        })
        .collect()
}
fn box_cutter(b: (Vec3, Vec3)) -> (EMesh, Mat4) {
    let s = b.1 - b.0;
    (make_box(s.x, s.y, s.z), Mat4::from_translation((b.0 + b.1) * 0.5))
}
pub fn carve_room(scene: &mut BuildScene, new: ObjId) -> anyhow::Result<Option<ObjId>> {
    let Some(n) = scene.obj(new) else { return Ok(None) };
    if room_boxes(n, "room_in").is_empty() {
        return Ok(None);
    }
    let eps = 0.01;
    let others: Vec<ObjId> = scene
        .objects
        .iter()
        .filter(|o| o.id != new && o.is_mesh() && o.rot == [0.0; 3] && o.props.contains_key("room_in"))
        .map(|o| o.id)
        .collect();
    let mut cur = new;
    let mut merged = 0;
    for rid in others {
        let ri = scene.idx(rid).unwrap();
        let rw = scene.world_of(rid);
        let (ra, rb) = scene.world_bounds(ri, &rw);
        let cwm = scene.world_of(cur);
        let cu = scene.world_bounds(scene.idx(cur).unwrap(), &cwm);
        if !(ra.cmplt(cu.1 - Vec3::splat(eps)).all() && rb.cmpgt(cu.0 + Vec3::splat(eps)).all()) {
            continue;
        }
        let rin = room_boxes(scene.obj(rid).unwrap(), "room_in");
        let cin = room_boxes(scene.obj(cur).unwrap(), "room_in");
        let rout = room_boxes(scene.obj(rid).unwrap(), "room_out");
        let cout = room_boxes(scene.obj(cur).unwrap(), "room_out");
        let mut r_mesh = (*scene.obj(rid).unwrap().mesh).clone();
        for b in &cin {
            let (cm, cx) = box_cutter(*b);
            r_mesh = csg::boolean(&r_mesh, &cm, rw.inverse() * cx, csg::BoolOp::Subtract)
                .or_else(|e| if e.to_string().contains("do not overlap") { Ok(r_mesh.clone()) } else { Err(e) })?;
        }
        let mut c_mesh = (*scene.obj(cur).unwrap().mesh).clone();
        for b in &rout {
            let (cm, cx) = box_cutter(*b);
            c_mesh = csg::boolean(&c_mesh, &cm, cwm.inverse() * cx, csg::BoolOp::Subtract)
                .or_else(|e| if e.to_string().contains("do not overlap") { Ok(c_mesh.clone()) } else { Err(e) })?;
        }
        let x = rw.inverse() * cwm;
        let mut u = r_mesh;
        append_mesh(&mut u, &c_mesh, &|p| x.transform_point3(Vec3::from(p)).to_array(), false);
        let mut allo = rout;
        allo.extend(cout);
        let mut all = rin;
        all.extend(cin);
        let ro = scene.obj_mut(rid).unwrap();
        *ro.mesh_mut() = u;
        ro.fix_morphs();
        ro.props.insert("room_in".into(), fmt_boxes(&all));
        ro.props.insert("room_out".into(), fmt_boxes(&allo));
        let place = (Vec3::from(ro.pos), Vec3::from(ro.scl));
        stamp_room(ro, place);
        let mut del = HashSet::new();
        del.insert(cur);
        scene.delete_objects(&del);
        cur = rid;
        merged += 1;
    }
    scene.touch();
    Ok((merged > 0).then_some(cur))
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/ops/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/ops/individual_tests.rs"]
mod individual_tests;

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/ops/anchor_tests.rs"]
mod anchor_tests;
