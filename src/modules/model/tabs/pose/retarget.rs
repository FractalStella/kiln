use super::*;
use anyhow::Context as _;

const RATE: f32 = 12.0;

struct Skeleton {
    parent: Vec<Option<usize>>,
    order: Vec<usize>,
    rest: Vec<(Vec3, Quat, Vec3)>,
    joint: [Option<usize>; 17],
}

fn slot(role: u8, side: i8) -> Option<usize> {
    let pair = |left: usize| if side >= 0 { left } else { left + 3 };
    match role {
        0 => Some(0),
        2 => Some(3),
        3 => Some(4),
        4 => Some(pair(5)),
        5 => Some(pair(6)),
        6 => Some(pair(7)),
        7 => Some(pair(11)),
        8 => Some(pair(12)),
        9 => Some(pair(13)),
        _ => None,
    }
}

fn skeleton(doc: &gltf::Document) -> anyhow::Result<Skeleton> {
    let count = doc.nodes().count();
    let mut parent = vec![None; count];
    for node in doc.nodes() {
        for child in node.children() {
            parent[child.index()] = Some(node.index());
        }
    }
    let mut order: Vec<usize> = (0..count).filter(|i| parent[*i].is_none()).collect();
    let nodes: Vec<gltf::Node> = doc.nodes().collect();
    let mut next = 0;
    while next < order.len() {
        let at = order[next];
        order.extend(nodes[at].children().map(|c| c.index()));
        next += 1;
        if order.len() > count {
            return Err(anyhow::anyhow!("The file's node tree is not a tree"));
        }
    }
    let rest = nodes
        .iter()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            (Vec3::from(t), Quat::from_array(r).normalize(), Vec3::from(s))
        })
        .collect();
    let mut joint = [None; 17];
    let mut spine = vec![];
    for at in &order {
        let Some((role, side)) = nodes[*at].name().and_then(crate::gfx::gfx3d::humanoid::bone_role) else { continue };
        if role == 1 {
            spine.push(*at);
        } else if let Some(k) = slot(role, side)
            && joint[k].is_none()
        {
            joint[k] = Some(*at);
        }
    }
    joint[1] = spine.first().copied();
    joint[2] = if spine.len() > 1 { spine.last().copied() } else { None };
    if joint[0].is_none() || [5, 8, 11, 14].iter().filter(|k| joint[**k].is_some()).count() < 4 {
        return Err(anyhow::anyhow!("No hips, arms and legs were recognised in that file's bone names"));
    }
    Ok(Skeleton { parent, order, rest, joint })
}

fn world(s: &Skeleton, local: &[Quat]) -> (Vec<Vec3>, Vec<Quat>) {
    let mut place = vec![Vec3::ZERO; local.len()];
    let mut turn = vec![Quat::IDENTITY; local.len()];
    let mut size = vec![Vec3::ONE; local.len()];
    for at in &s.order {
        let (t, _, k) = s.rest[*at];
        match s.parent[*at] {
            Some(p) => {
                place[*at] = place[p] + turn[p] * (t * size[p]);
                turn[*at] = (turn[p] * local[*at]).normalize();
                size[*at] = size[p] * k;
            }
            None => {
                place[*at] = t;
                turn[*at] = local[*at];
                size[*at] = k;
            }
        }
    }
    (place, turn)
}

fn sample(times: &[f32], values: &[Quat], at: f32) -> Quat {
    match times.iter().position(|t| *t > at) {
        Some(0) => values[0],
        Some(k) => {
            let share = (at - times[k - 1]) / (times[k] - times[k - 1]).max(1e-6);
            values[k - 1].slerp(values[k], share)
        }
        None => values[values.len() - 1],
    }
}

fn aim_of(joint: usize) -> Option<usize> {
    match joint {
        5 | 6 | 8 | 9 | 11 | 12 | 14 | 15 => Some(joint + 1),
        _ => None,
    }
}

pub fn clips_from_glb(bytes: &[u8], h: &Human) -> anyhow::Result<Vec<(String, clips::Keys)>> {
    let g = gltf::Gltf::from_slice(bytes).map_err(|e| anyhow::anyhow!("That is not a readable glTF file: {e}"))?;
    let blob = g.blob.clone().context("Only .glb and .vrm files with their data inside are read")?;
    let doc = &g.document;
    let s = skeleton(doc)?;
    let rest_local: Vec<Quat> = s.rest.iter().map(|r| r.1).collect();
    let (rest_place, rest_turn) = world(&s, &rest_local);
    let (left, right) = (s.joint[5].map(|n| rest_place[n].x), s.joint[8].map(|n| rest_place[n].x));
    let facing = if left.zip(right).is_some_and(|(l, r)| l < r) { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
    let bind = h.inv_bind.map(|m| m.inverse());
    let bind_turn = bind.map(|m| m.to_scale_rotation_translation().1);
    let bind_place = bind.map(|m| m.w_axis.truncate());
    let fix: [Quat; 17] = std::array::from_fn(|j| {
        let Some(child) = aim_of(j) else { return Quat::IDENTITY };
        match (s.joint[j], s.joint[child]) {
            (Some(a), Some(b)) => {
                let theirs = (facing * (rest_place[b] - rest_place[a])).normalize_or_zero();
                let ours = (bind_place[child] - bind_place[j]).normalize_or_zero();
                if theirs == Vec3::ZERO || ours == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(ours, theirs) }
            }
            _ => Quat::IDENTITY,
        }
    });
    let mut fix = fix;
    for (end, upper) in [(7, 6), (10, 9), (13, 12), (16, 15)] {
        fix[end] = fix[upper];
    }
    let mut out = vec![];
    for (n, animation) in doc.animations().enumerate() {
        let mut tracks: Vec<(usize, Vec<f32>, Vec<Quat>)> = vec![];
        for channel in animation.channels() {
            let reader = channel.reader(|b| (b.index() == 0).then_some(blob.as_slice()));
            let (Some(times), Some(gltf::animation::util::ReadOutputs::Rotations(values))) = (reader.read_inputs(), reader.read_outputs())
            else {
                continue;
            };
            let times: Vec<f32> = times.collect();
            let mut values: Vec<Quat> = values.into_f32().map(|q| Quat::from_array(q).normalize()).collect();
            if channel.sampler().interpolation() == gltf::animation::Interpolation::CubicSpline {
                values = values.chunks(3).filter_map(|c| c.get(1).copied()).collect();
            }
            if !times.is_empty() && values.len() >= times.len() {
                tracks.push((channel.target().node().index(), times, values));
            }
        }
        let length = tracks.iter().filter_map(|t| t.1.last().copied()).fold(0.0f32, f32::max);
        if tracks.is_empty() {
            continue;
        }
        let frames = ((length * RATE).ceil() as usize).clamp(1, 600);
        let mut keys = vec![];
        for frame in 0..=frames {
            let at = length * frame as f32 / frames as f32;
            let mut local = rest_local.clone();
            for (node, times, values) in &tracks {
                local[*node] = sample(times, values, at);
            }
            let (_, turn) = world(&s, &local);
            let mut ours = [Quat::IDENTITY; 17];
            let mut pose = vec![[0.0f32; 3]; 17];
            for j in 0..17 {
                let parent = if J[j].0 < 0 { Quat::IDENTITY } else { ours[J[j].0 as usize] };
                let wanted = match s.joint[j] {
                    Some(node) => {
                        let change = facing * (turn[node] * rest_turn[node].inverse()) * facing.inverse();
                        change * fix[j] * bind_turn[j]
                    }
                    None => {
                        let local_bind = if J[j].0 < 0 { bind_turn[j] } else { bind_turn[J[j].0 as usize].inverse() * bind_turn[j] };
                        parent * local_bind
                    }
                };
                ours[j] = wanted.normalize();
                let (y, x, z) = (parent.inverse() * ours[j]).normalize().to_euler(EulerRot::YXZ);
                pose[j] = [x.to_degrees(), y.to_degrees(), z.to_degrees()];
            }
            keys.push((at, pose));
        }
        let name = animation.name().map(str::to_string).unwrap_or_else(|| format!("Clip {}", n + 1));
        out.push((name, keys));
    }
    if out.is_empty() {
        return Err(anyhow::anyhow!("That file has no bone animation"));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/tabs/pose/retarget/tests.rs"]
mod tests;
