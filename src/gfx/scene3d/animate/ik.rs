use crate::gfx::scene3d::model::{BuildScene, ObjId, ObjKind};
use glam::{Mat4, Quat, Vec3};

pub fn chain(scene: &BuildScene, end: ObjId, length: usize) -> Vec<ObjId> {
    let mut out = vec![];
    let mut at = Some(end);
    while let Some(id) = at {
        let Some(o) = scene.obj(id).filter(|o| o.kind == ObjKind::Bone) else { break };
        out.push(id);
        if out.len() >= length.max(1) {
            break;
        }
        at = o.parent;
    }
    out
}

pub fn tail(scene: &BuildScene, bone: ObjId) -> Vec3 {
    let length = scene.obj(bone).map_or(1.0, |o| o.length);
    scene.world_of(bone).transform_point3(Vec3::Y * length)
}

pub(crate) fn turn(scene: &mut BuildScene, bone: ObjId, about: Vec3, by: Quat) {
    let world = Mat4::from_translation(about) * Mat4::from_quat(by) * Mat4::from_translation(-about) * scene.world_of(bone);
    let parent = scene.obj(bone).and_then(|o| o.parent).map_or(Mat4::IDENTITY, |p| scene.world_of(p));
    if let Some(o) = scene.obj_mut(bone) {
        o.set_local(parent.inverse() * world);
    }
    scene.touch_xf();
}

fn head(scene: &BuildScene, bone: ObjId) -> Vec3 {
    scene.world_of(bone).transform_point3(Vec3::ZERO)
}

fn hinge(scene: &BuildScene, end: ObjId, upper: Vec3, lower: Vec3) -> Vec3 {
    let bent = upper.cross(lower);
    if bent.length() > upper.length() * lower.length() * 0.02 {
        return bent.normalize();
    }
    let along = upper.try_normalize().unwrap_or(Vec3::Y);
    let side = scene.world_of(end).transform_vector3(Vec3::X);
    (side - along * side.dot(along)).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector())
}

fn two_bones(scene: &mut BuildScene, end: ObjId, root: ObjId, target: Vec3) {
    let (a, b, c) = (head(scene, root), head(scene, end), tail(scene, end));
    let (upper, lower) = (b - a, c - b);
    let (l1, l2) = (upper.length(), lower.length());
    if l1 < 1e-6 || l2 < 1e-6 {
        return;
    }
    let axis = hinge(scene, end, upper, lower);
    let reach = target.distance(a).clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-5);
    let now = upper.normalize().cross(lower.normalize()).dot(axis).atan2(upper.normalize().dot(lower.normalize()));
    let want = std::f32::consts::PI - ((l1 * l1 + l2 * l2 - reach * reach) / (2.0 * l1 * l2)).clamp(-1.0, 1.0).acos();
    turn(scene, end, b, Quat::from_axis_angle(axis, want - now));
    let tip = tail(scene, end);
    if let Some((from, to)) = (tip - a).try_normalize().zip((target - a).try_normalize()) {
        turn(scene, root, a, Quat::from_rotation_arc(from, to));
    }
}

pub fn reach(scene: &mut BuildScene, end: ObjId, target: Vec3, length: usize) -> Vec<ObjId> {
    let bones = chain(scene, end, length);
    if bones.is_empty() {
        return bones;
    }
    if bones.len() == 2 {
        two_bones(scene, end, bones[1], target);
        return bones;
    }
    if bones.len() > 2 {
        for &bone in &bones[..bones.len() - 1] {
            let at = head(scene, bone);
            let before = scene.obj(bone).and_then(|o| o.parent).map(|p| at - head(scene, p)).unwrap_or(Vec3::Y);
            let own = tail(scene, bone) - at;
            if before.cross(own).length() < before.length() * own.length() * 0.02 {
                let axis = hinge(scene, bone, before, own);
                turn(scene, bone, at, Quat::from_axis_angle(axis, 0.12));
            }
        }
    }
    for _ in 0..96 {
        if tail(scene, end).distance(target) < 1e-4 {
            break;
        }
        for &bone in &bones {
            let at = head(scene, bone);
            let Some((from, to)) = (tail(scene, end) - at).try_normalize().zip((target - at).try_normalize()) else { continue };
            turn(scene, bone, at, Quat::from_rotation_arc(from, to));
        }
    }
    bones
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/scene3d/animate/ik/tests.rs"]
mod tests;
