// Bones of a rig: adding one, giving it another parent, and what a layer keeps of its weights when some go.
use super::{
    doc::Doc,
    rig::{tracks::keys_to_parent, *},
};

impl Doc {
    /// Adds a bone from `head` to `tail`, points on the canvas while the rig stands as in `pose`.
    pub fn add_bone(&mut self, head: V2, tail: V2, parent: Option<u32>, pose: &Pose) -> u32 {
        let world = parent.and_then(|p| pose.bones.get(&p)).map_or(IDENT, |b| b.world);
        let to = inv(&world);
        let at = apply(&to, head[0], head[1]);
        let dir = [tail[0] - head[0], tail[1] - head[1]];
        let turned = [to[0] * dir[0] + to[2] * dir[1], to[1] * dir[0] + to[3] * dir[1]];
        let (id, name) = (self.new_id(), self.free_bone_name(parent));
        self.bones.push(Bone {
            id,
            name,
            parent,
            x: at[0],
            y: at[1],
            rot: turned[1].atan2(turned[0]).to_degrees(),
            sx: 1.0,
            sy: 1.0,
            len: dir[0].hypot(dir[1]) / world[0].hypot(world[1]).max(1e-6),
            phys: Default::default(),
        });
        id
    }
    /// A name for a new bone: after "arm" comes "arm_2", then "arm_3"; one without a parent is "bone1", "bone2"…
    fn free_bone_name(&self, parent: Option<u32>) -> String {
        let named = |id: u32| self.bones.iter().find(|b| b.id == id).map(|b| b.name.as_str());
        let (stem, first) = match parent.and_then(named) {
            Some(name) => match name.rsplit_once('_').and_then(|(stem, n)| Some((stem, n.parse::<u32>().ok()?))) {
                Some((stem, n)) if !stem.is_empty() => (format!("{stem}_"), n.saturating_add(1)),
                _ => (format!("{name}_"), 2),
            },
            None => ("bone".to_string(), self.bones.len() as u32 + 1),
        };
        (first..).map(|n| format!("{stem}{n}")).find(|name| self.bones.iter().all(|b| b.name != *name)).unwrap_or(stem)
    }
    /// Gives a bone another parent, or none, without moving it on the canvas. False when nothing changes; an error when
    /// the new parent hangs on the bone itself.
    pub fn reparent_bone(&mut self, id: u32, parent: Option<u32>) -> Result<bool, &'static str> {
        let Some(b) = self.bones.iter().find(|b| b.id == id).cloned() else { return Ok(false) };
        if parent == Some(id) || b.parent == parent || parent.is_some_and(|p| self.bones.iter().all(|x| x.id != p)) {
            return Ok(false);
        }
        if parent.is_some_and(|p| self.bone_descendants(id).iter().any(|(d, _)| *d == p)) {
            return Err("Cannot parent a bone to its own child");
        }
        let rest = self.eval_bones(None, 0.0, None);
        let world = |p: Option<u32>| p.and_then(|p| rest.get(&p)).map_or(IDENT, |p| p.world);
        let to = inv(&world(parent));
        let d = decompose(&mul(&to, &world(Some(id))));
        let m = mul(&to, &world(b.parent));
        for tr in self.anims.iter_mut().filter_map(|a| a.bones.get_mut(&id)) {
            keys_to_parent(tr, &m, [b.x, b.y], d.rot - b.rot);
        }
        if let Some(x) = self.bones.iter_mut().find(|x| x.id == id) {
            (x.parent, x.x, x.y, x.rot, x.sx, x.sy) = (parent, d.x, d.y, d.rot, d.sx, d.sy);
        }
        Ok(true)
    }
}

/// Takes `gone` bones out of a binding and shares their part among the bones left at each point, so painted weights
/// stay. `None` when no bone is left.
pub fn without_bones(b: &Bind, points: usize, gone: &[u32]) -> Option<Bind> {
    let left: Vec<u32> = b.bones.iter().copied().filter(|x| !gone.contains(x)).collect();
    if left.is_empty() || points == 0 {
        return None;
    }
    let per = b.wt.len() / points;
    let mut out = Bind { bones: left, idx: b.idx.clone(), wt: b.wt.clone() };
    for p in 0..points {
        let range = p * per..(p + 1) * per;
        for k in range.clone() {
            let new = b.bones.get(b.idx[k] as usize).and_then(|bone| out.bones.iter().position(|x| x == bone));
            match new {
                Some(i) => out.idx[k] = i as u8,
                None => (out.idx[k], out.wt[k]) = (0, 0.0),
            }
        }
        let sum: f32 = out.wt[range.clone()].iter().sum();
        if sum > 1e-6 {
            out.wt[range].iter_mut().for_each(|w| *w /= sum);
        } else if per > 0 {
            // The point followed only bones that are gone.
            (out.idx[range.start], out.wt[range.start]) = (0, 1.0);
        }
    }
    Some(out)
}
