use glam::{EulerRot, Mat4, Quat, Vec3};
use std::fmt::Write;

const KTIME: f64 = 46_186_158_000.0;

struct Ids(i64);
impl Ids {
    fn next(&mut self) -> i64 {
        self.0 += 1;
        self.0
    }
}

fn list<T: std::fmt::Display>(values: impl IntoIterator<Item = T>) -> (usize, String) {
    let mut n = 0;
    let mut out = String::new();
    for v in values {
        if n > 0 {
            out.push(',');
        }
        let _ = write!(out, "{v}");
        n += 1;
    }
    (n, out)
}

fn array<T: std::fmt::Display>(name: &str, values: impl IntoIterator<Item = T>) -> String {
    let (n, body) = list(values);
    format!("\t\t{name}: *{n} {{\n\t\t\ta: {body}\n\t\t}}\n")
}

fn matrix(m: &Mat4) -> Vec<f64> {
    m.to_cols_array().iter().map(|x| *x as f64).collect()
}

fn euler(q: Quat) -> Vec3 {
    let (z, y, x) = q.to_euler(EulerRot::ZYX);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

/// Turns a skinned, animated GLB (as Kiln writes them) into an ASCII FBX 7.4 file: mesh with normals, vertex colours and
/// materials, the skeleton, the skin clusters, a bind pose and every animation as a take.
pub fn from_glb(glb: &[u8]) -> anyhow::Result<String> {
    let gl = gltf::Gltf::from_slice(glb).map_err(|e| anyhow::anyhow!("Not a glTF file: {e}"))?;
    let blob = gl.blob.clone().unwrap_or_default();
    let doc = gl.document;
    let mut ids = Ids(1_000_000);
    let mut objects = String::new();
    let mut links: Vec<String> = vec![];
    let nodes: Vec<gltf::Node> = doc.nodes().collect();
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for n in &nodes {
        for c in n.children() {
            parent[c.index()] = Some(n.index());
        }
    }
    let local = |n: &gltf::Node| Mat4::from_cols_array_2d(&n.transform().matrix());
    let mut world: Vec<Mat4> = vec![Mat4::IDENTITY; nodes.len()];
    fn walk(i: usize, nodes: &[gltf::Node], parent: &[Option<usize>], world: &mut Vec<Mat4>, done: &mut Vec<bool>) -> Mat4 {
        if done[i] {
            return world[i];
        }
        let own = Mat4::from_cols_array_2d(&nodes[i].transform().matrix());
        let w = match parent[i] {
            Some(p) => walk(p, nodes, parent, world, done) * own,
            None => own,
        };
        world[i] = w;
        done[i] = true;
        w
    }
    let mut done = vec![false; nodes.len()];
    for i in 0..nodes.len() {
        walk(i, &nodes, &parent, &mut world, &mut done);
    }
    let skin = doc.skins().next();
    let joints: Vec<usize> = skin.as_ref().map(|s| s.joints().map(|j| j.index()).collect()).unwrap_or_default();
    let mut model_id: Vec<i64> = vec![0; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        let is_bone = joints.contains(&i);
        let is_mesh = n.mesh().is_some();
        if !is_bone && !is_mesh {
            continue;
        }
        let id = ids.next();
        model_id[i] = id;
        let (s, r, t) = local(n).to_scale_rotation_translation();
        let e = euler(r);
        let kind = if is_mesh { "Mesh" } else { "LimbNode" };
        let name = n.name().unwrap_or("Node");
        let _ = write!(
            objects,
            "\tModel: {id}, \"Model::{name}\", \"{kind}\" {{\n\t\tVersion: 232\n\t\tProperties70:  {{\n\t\t\tP: \"Lcl Translation\", \"Lcl Translation\", \"\", \"A\",{},{},{}\n\t\t\tP: \"Lcl Rotation\", \"Lcl Rotation\", \"\", \"A\",{},{},{}\n\t\t\tP: \"Lcl Scaling\", \"Lcl Scaling\", \"\", \"A\",{},{},{}\n\t\t}}\n\t\tShading: T\n\t\tCulling: \"CullingOff\"\n\t}}\n",
            t.x, t.y, t.z, e.x, e.y, e.z, s.x, s.y, s.z
        );
        if is_bone {
            let attr = ids.next();
            let _ =
                write!(objects, "\tNodeAttribute: {attr}, \"NodeAttribute::{name}\", \"LimbNode\" {{\n\t\tTypeFlags: \"Skeleton\"\n\t}}\n");
            links.push(format!("\tC: \"OO\",{attr},{id}\n"));
        }
    }
    for (i, _) in nodes.iter().enumerate() {
        if model_id[i] == 0 {
            continue;
        }
        let up = parent[i].map(|p| model_id[p]).filter(|p| *p != 0).unwrap_or(0);
        links.push(format!("\tC: \"OO\",{},{up}\n", model_id[i]));
    }
    let mut mat_ids = vec![];
    for m in doc.materials() {
        let id = ids.next();
        let c = m.pbr_metallic_roughness().base_color_factor();
        let _ = write!(
            objects,
            "\tMaterial: {id}, \"Material::{}\", \"\" {{\n\t\tVersion: 102\n\t\tShadingModel: \"phong\"\n\t\tMultiLayer: 0\n\t\tProperties70:  {{\n\t\t\tP: \"DiffuseColor\", \"Color\", \"\", \"A\",{},{},{}\n\t\t\tP: \"Diffuse\", \"Vector3D\", \"Vector\", \"\",{},{},{}\n\t\t}}\n\t}}\n",
            m.name().unwrap_or("Material"),
            c[0],
            c[1],
            c[2],
            c[0],
            c[1],
            c[2]
        );
        mat_ids.push(id);
    }
    for (ni, n) in nodes.iter().enumerate() {
        let Some(mesh) = n.mesh() else { continue };
        let (mut pos, mut nor, mut col, mut tris, mut mats): (Vec<Vec3>, Vec<Vec3>, Vec<[f32; 4]>, Vec<[u32; 3]>, Vec<usize>) =
            Default::default();
        let mut weights: Vec<Vec<(usize, f32)>> = vec![];
        let mut any_colour = false;
        for pr in mesh.primitives() {
            let r = pr.reader(|_| Some(&blob[..]));
            let base = pos.len() as u32;
            let p: Vec<Vec3> = r.read_positions().map(|i| i.map(Vec3::from).collect()).unwrap_or_default();
            let count = p.len();
            pos.extend(p);
            nor.extend(r.read_normals().map(|i| i.map(Vec3::from).collect::<Vec<_>>()).unwrap_or_else(|| vec![Vec3::Y; count]));
            match r.read_colors(0) {
                Some(c) => {
                    any_colour = true;
                    col.extend(c.into_rgba_f32());
                }
                None => {
                    let f = pr.material().pbr_metallic_roughness().base_color_factor();
                    col.extend(std::iter::repeat_n(f, count));
                }
            }
            let js: Vec<[u16; 4]> = r.read_joints(0).map(|j| j.into_u16().collect()).unwrap_or_else(|| vec![[0; 4]; count]);
            let ws: Vec<[f32; 4]> = r.read_weights(0).map(|w| w.into_f32().collect()).unwrap_or_else(|| vec![[0.0; 4]; count]);
            for (j, w) in js.iter().zip(&ws) {
                weights.push((0..4).filter(|k| w[*k] > 0.0).map(|k| (j[k] as usize, w[k])).collect());
            }
            let index: Vec<u32> = r.read_indices().map(|i| i.into_u32().collect()).unwrap_or_else(|| (0..count as u32).collect());
            for t in index.chunks(3).filter(|t| t.len() == 3) {
                tris.push([t[0] + base, t[1] + base, t[2] + base]);
                mats.push(pr.material().index().unwrap_or(0));
            }
        }
        let geo = ids.next();
        let _ = write!(objects, "\tGeometry: {geo}, \"Geometry::{}\", \"Mesh\" {{\n", n.name().unwrap_or("Mesh"));
        objects.push_str(&array("Vertices", pos.iter().flat_map(|p| [p.x as f64, p.y as f64, p.z as f64])));
        objects.push_str(&array("PolygonVertexIndex", tris.iter().flat_map(|t| [t[0] as i64, t[1] as i64, -(t[2] as i64) - 1])));
        objects.push_str("\t\tGeometryVersion: 124\n\t\tLayerElementNormal: 0 {\n\t\t\tVersion: 101\n\t\t\tName: \"\"\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n");
        objects.push_str(&array("Normals", nor.iter().flat_map(|p| [p.x as f64, p.y as f64, p.z as f64])).replace("\t\t", "\t\t\t"));
        objects.push_str("\t\t}\n");
        if any_colour {
            objects.push_str("\t\tLayerElementColor: 0 {\n\t\t\tVersion: 101\n\t\t\tName: \"\"\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n");
            objects.push_str(&array("Colors", col.iter().flat_map(|c| c.map(|x| x as f64))).replace("\t\t", "\t\t\t"));
            objects.push_str("\t\t}\n");
        }
        objects.push_str("\t\tLayerElementMaterial: 0 {\n\t\t\tVersion: 101\n\t\t\tName: \"\"\n\t\t\tMappingInformationType: \"ByPolygon\"\n\t\t\tReferenceInformationType: \"IndexToDirect\"\n");
        objects.push_str(&array("Materials", mats.iter().copied()).replace("\t\t", "\t\t\t"));
        objects.push_str("\t\t}\n\t\tLayer: 0 {\n\t\t\tVersion: 100\n\t\t\tLayerElement:  {\n\t\t\t\tType: \"LayerElementNormal\"\n\t\t\t\tTypedIndex: 0\n\t\t\t}\n");
        if any_colour {
            objects.push_str("\t\t\tLayerElement:  {\n\t\t\t\tType: \"LayerElementColor\"\n\t\t\t\tTypedIndex: 0\n\t\t\t}\n");
        }
        objects.push_str("\t\t\tLayerElement:  {\n\t\t\t\tType: \"LayerElementMaterial\"\n\t\t\t\tTypedIndex: 0\n\t\t\t}\n\t\t}\n\t}\n");
        links.push(format!("\tC: \"OO\",{geo},{}\n", model_id[ni]));
        for m in &mat_ids {
            links.push(format!("\tC: \"OO\",{m},{}\n", model_id[ni]));
        }
        if !joints.is_empty() {
            let skin_id = ids.next();
            let _ = write!(
                objects,
                "\tDeformer: {skin_id}, \"Deformer::Skin\", \"Skin\" {{\n\t\tVersion: 101\n\t\tLink_DeformAcuracy: 50\n\t}}\n"
            );
            links.push(format!("\tC: \"OO\",{skin_id},{geo}\n"));
            let mesh_world = world[ni];
            for (ji, node) in joints.iter().enumerate() {
                let (idx, wts): (Vec<usize>, Vec<f32>) =
                    weights.iter().enumerate().filter_map(|(vi, list)| list.iter().find(|(j, _)| *j == ji).map(|(_, w)| (vi, *w))).unzip();
                let cluster = ids.next();
                let _ = write!(
                    objects,
                    "\tDeformer: {cluster}, \"SubDeformer::{}\", \"Cluster\" {{\n\t\tVersion: 100\n\t\tUserData: \"\", \"\"\n",
                    nodes[*node].name().unwrap_or("Bone")
                );
                if !idx.is_empty() {
                    objects.push_str(&array("Indexes", idx.iter().copied()));
                    objects.push_str(&array("Weights", wts.iter().map(|w| *w as f64)));
                }
                objects.push_str(&array("Transform", matrix(&(world[*node].inverse() * mesh_world))));
                objects.push_str(&array("TransformLink", matrix(&world[*node])));
                objects.push_str("\t}\n");
                links.push(format!("\tC: \"OO\",{cluster},{skin_id}\n"));
                links.push(format!("\tC: \"OO\",{},{cluster}\n", model_id[*node]));
            }
            let pose = ids.next();
            let _ = write!(
                objects,
                "\tPose: {pose}, \"Pose::BIND_POSES\", \"BindPose\" {{\n\t\tType: \"BindPose\"\n\t\tVersion: 100\n\t\tNbPoseNodes: {}\n",
                joints.len() + 1
            );
            for i in joints.iter().copied().chain([ni]) {
                let _ = write!(objects, "\t\tPoseNode:  {{\n\t\t\tNode: {}\n", model_id[i]);
                objects.push_str(&array("Matrix", matrix(&world[i])).replace("\t\t", "\t\t\t"));
                objects.push_str("\t\t}\n");
            }
            objects.push_str("\t}\n");
        }
    }
    for anim in doc.animations() {
        let stack = ids.next();
        let layer = ids.next();
        let mut end = 0.0f32;
        let mut body = String::new();
        let mut anim_links: Vec<String> = vec![];
        for ch in anim.channels() {
            let target = ch.target().node().index();
            if model_id[target] == 0 {
                continue;
            }
            let r = ch.reader(|_| Some(&blob[..]));
            let times: Vec<f32> = r.read_inputs().map(|i| i.collect()).unwrap_or_default();
            end = end.max(times.last().copied().unwrap_or(0.0));
            let (label, prop, values): (&str, &str, Vec<Vec3>) = match r.read_outputs() {
                Some(gltf::animation::util::ReadOutputs::Rotations(q)) => {
                    ("R", "Lcl Rotation", q.into_f32().map(|v| euler(Quat::from_array(v))).collect())
                }
                Some(gltf::animation::util::ReadOutputs::Translations(t)) => ("T", "Lcl Translation", t.map(Vec3::from).collect()),
                Some(gltf::animation::util::ReadOutputs::Scales(s)) => ("S", "Lcl Scaling", s.map(Vec3::from).collect()),
                _ => continue,
            };
            let node_id = ids.next();
            let first = values.first().copied().unwrap_or_default();
            let _ = write!(
                body,
                "\tAnimationCurveNode: {node_id}, \"AnimCurveNode::{label}\", \"\" {{\n\t\tProperties70:  {{\n\t\t\tP: \"d|X\", \"Number\", \"\", \"A\",{}\n\t\t\tP: \"d|Y\", \"Number\", \"\", \"A\",{}\n\t\t\tP: \"d|Z\", \"Number\", \"\", \"A\",{}\n\t\t}}\n\t}}\n",
                first.x, first.y, first.z
            );
            anim_links.push(format!("\tC: \"OO\",{node_id},{layer}\n"));
            anim_links.push(format!("\tC: \"OP\",{node_id},{},\"{prop}\"\n", model_id[target]));
            for (axis, pick) in [("X", 0usize), ("Y", 1), ("Z", 2)] {
                let curve = ids.next();
                let _ = write!(body, "\tAnimationCurve: {curve}, \"AnimCurve::\", \"\" {{\n\t\tDefault: 0\n\t\tKeyVer: 4009\n");
                body.push_str(&array("KeyTime", times.iter().map(|t| (*t as f64 * KTIME).round() as i64)));
                body.push_str(&array("KeyValueFloat", values.iter().map(|v| v.to_array()[pick])));
                body.push_str(
                    "\t\tKeyAttrFlags: *1 {\n\t\t\ta: 24840\n\t\t}\n\t\tKeyAttrDataFloat: *4 {\n\t\t\ta: 0,0,255790911,0\n\t\t}\n",
                );
                let _ = write!(body, "\t\tKeyAttrRefCount: *1 {{\n\t\t\ta: {}\n\t\t}}\n\t}}\n", times.len());
                anim_links.push(format!("\tC: \"OP\",{curve},{node_id},\"d|{axis}\"\n"));
            }
        }
        let name = anim.name().unwrap_or("Take");
        let stop = (end as f64 * KTIME).round() as i64;
        let _ = write!(
            objects,
            "\tAnimationStack: {stack}, \"AnimStack::{name}\", \"\" {{\n\t\tProperties70:  {{\n\t\t\tP: \"LocalStop\", \"KTime\", \"Time\", \"\",{stop}\n\t\t\tP: \"ReferenceStop\", \"KTime\", \"Time\", \"\",{stop}\n\t\t}}\n\t}}\n\tAnimationLayer: {layer}, \"AnimLayer::BaseLayer\", \"\" {{\n\t}}\n"
        );
        objects.push_str(&body);
        links.push(format!("\tC: \"OO\",{layer},{stack}\n"));
        links.extend(anim_links);
    }
    let mut out = String::new();
    out.push_str("; FBX 7.4.0 project file\n; Made by Kiln\n\nFBXHeaderExtension:  {\n\tFBXHeaderVersion: 1003\n\tFBXVersion: 7400\n\tCreator: \"Kiln\"\n}\n");
    out.push_str("GlobalSettings:  {\n\tVersion: 1000\n\tProperties70:  {\n\t\tP: \"UpAxis\", \"int\", \"Integer\", \"\",1\n\t\tP: \"UpAxisSign\", \"int\", \"Integer\", \"\",1\n\t\tP: \"FrontAxis\", \"int\", \"Integer\", \"\",2\n\t\tP: \"FrontAxisSign\", \"int\", \"Integer\", \"\",1\n\t\tP: \"CoordAxis\", \"int\", \"Integer\", \"\",0\n\t\tP: \"CoordAxisSign\", \"int\", \"Integer\", \"\",1\n\t\tP: \"UnitScaleFactor\", \"double\", \"Number\", \"\",100\n\t\tP: \"TimeMode\", \"enum\", \"\", \"\",6\n\t}\n}\n");
    out.push_str("Documents:  {\n\tCount: 1\n}\nReferences:  {\n}\nDefinitions:  {\n\tVersion: 100\n}\n");
    out.push_str("Objects:  {\n");
    out.push_str(&objects);
    out.push_str("}\nConnections:  {\n");
    for l in links {
        out.push_str(&l);
    }
    out.push_str("}\n");
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/export/fbx/tests.rs"]
mod tests;
