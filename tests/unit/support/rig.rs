//! Small rigs without pictures, for tests that need no graphics card.
use crate::gfx::rig2d::{doc::*, rig::*, tree::Spot};

/// Groups by name, each in the group with the given number; later ones are above earlier ones.
pub(crate) fn groups(tree: &[(&str, Option<Id>)]) -> Doc {
    let mut doc = Doc {
        pictures: Default::default(),
        width: 100,
        height: 100,
        nodes: vec![],
        roots: vec![],
        notes: vec![],
        bones: vec![],
        anims: vec![],
        next_id: 100,
        ext: Default::default(),
        fx: Default::default(),
    };
    for (name, parent) in tree {
        doc.add(Node::group(name.to_string()), *parent, Spot::Top);
    }
    doc
}
pub(crate) fn bone(id: u32, name: &str, parent: Option<u32>, x: f32) -> Bone {
    Bone { id, name: name.into(), parent, x, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, len: 10.0, phys: Default::default() }
}
/// Where each node is on the canvas.
pub(crate) fn places(doc: &Doc) -> Vec<Aff> {
    doc.eval_pose(None, 0.0).nodes.iter().map(|n| n.world).collect()
}
