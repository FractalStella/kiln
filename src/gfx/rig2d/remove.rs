// Deleting layers, groups and bones, with everything that belongs to them or points at them.
use super::{
    bones::without_bones,
    doc::*,
    masks::Follow,
    rig::{scene::FTarget, *},
};

/// What went: how many things were deleted by name, and all bones that went with them.
pub struct Removed {
    pub items: usize,
    pub bones: Vec<u32>,
}

impl Doc {
    /// Deletes layers and groups with all that is in them, and bones with those that hang on them. The nodes keep their
    /// numbers, for the undo steps; a saved file leaves them out.
    pub fn remove(&mut self, nodes: &[Id], bones: &[u32]) -> Removed {
        let tops = self.tops(nodes);
        let mut gone: Vec<Id> = tops.clone();
        let mut at = 0;
        while let Some(&i) = gone.get(at) {
            gone.extend_from_slice(self.children(i));
            at += 1;
        }
        for i in &tops {
            self.unlink(*i);
        }
        let mut gone_bones = bones.to_vec();
        for (b, _) in bones.iter().flat_map(|b| self.bone_descendants(*b)) {
            if !gone_bones.contains(&b) {
                gone_bones.push(b);
            }
        }
        self.remove_bones(&gone_bones, &gone);
        self.forget_nodes(&gone);
        Removed { items: tops.len() + bones.len(), bones: gone_bones }
    }
    /// `with` are the nodes that go too, so nothing has to be kept for them.
    fn remove_bones(&mut self, gone: &[u32], with: &[Id]) {
        if gone.is_empty() {
            return;
        }
        let pinned: Vec<Id> =
            self.ext.scene.attach.iter().filter(|(k, a)| gone.contains(&a.bone) && !with.contains(k)).map(|(k, _)| *k).collect();
        if !pinned.is_empty() {
            self.set_attach(&pinned, None);
        }
        self.bones.retain(|x| !gone.contains(&x.id));
        self.anims.iter_mut().for_each(|a| a.bones.retain(|b, _| !gone.contains(b)));
        for n in &mut self.nodes {
            let Kind::Layer(l) = &mut n.kind else { continue };
            if let Some(bind) = l.bind.as_ref().filter(|b| b.bones.iter().any(|x| gone.contains(x))) {
                // The other bones keep the weights painted for them.
                l.bind = without_bones(bind, bind.wt.len() / 4, gone);
            }
        }
        self.ext.locked_bones.retain(|b| !gone.contains(b));
        self.ext.scene.mirror.retain(|l| !gone.contains(&l.a) && !gone.contains(&l.b));
        for m in &mut self.ext.masks {
            if matches!(m.follow, Follow::Bone(b) if gone.contains(&b)) {
                (m.follow, m.follow_ref) = (Follow::None, IDENT);
            }
        }
        for c in self.ext.scene.cameras.values_mut() {
            if matches!(c.follow.target, Some(FTarget::Bone(b)) if gone.contains(&b)) {
                c.follow.target = None;
            }
        }
    }
    fn forget_nodes(&mut self, gone: &[Id]) {
        self.anims.iter_mut().for_each(|a| a.nodes.retain(|i, _| !gone.contains(i)));
        for n in &mut self.nodes {
            if let Kind::Layer(l) = &mut n.kind {
                l.clip = l.clip.filter(|c| !gone.contains(c));
            }
        }
        let ext = &mut self.ext;
        for i in gone {
            ext.texts.remove(i);
            ext.liquids.remove(i);
            ext.fills.remove(i);
            ext.locked.remove(i);
            ext.groups.remove(i);
            ext.deform.remove(i);
            ext.rigx.switches.remove(i);
            ext.scene.attach.remove(i);
            ext.scene.cameras.remove(i);
            self.fx.effect_layers.remove(i);
            self.fx.layer_stacks.remove(i);
        }
        ext.filter_layer = ext.filter_layer.filter(|i| !gone.contains(i));
        let bend_masks: Vec<u32> = ext.bends.iter().filter(|b| gone.contains(&b.target)).filter_map(|b| b.mask_id).collect();
        ext.bends.retain(|b| !gone.contains(&b.target));
        for p in ext.bends.iter_mut().filter_map(|b| b.portal.as_mut()) {
            p.body = p.body.filter(|i| !gone.contains(i));
            p.anchor = p.anchor.filter(|i| !gone.contains(i));
        }
        ext.masks.retain(|m| !gone.contains(&m.target) && !bend_masks.contains(&m.id));
        for m in &mut ext.masks {
            if matches!(m.follow, Follow::Node(i) if gone.contains(&i)) {
                (m.follow, m.follow_ref) = (Follow::None, IDENT);
            }
        }
        for c in ext.scene.cameras.values_mut() {
            if matches!(c.follow.target, Some(FTarget::Node(i)) if gone.contains(&i)) {
                c.follow.target = None;
            }
        }
        if ext.scene.active_cam.is_some_and(|c| gone.contains(&c)) {
            let left = self.ext.scene.cameras.keys().copied().find(|c| self.is_live(*c));
            self.ext.scene.active_cam = left;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/rig2d/remove/tests.rs"]
mod tests;
