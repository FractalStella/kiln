use super::*;

pub fn glb_for(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool, godot: bool) -> Result<(String, Vec<u8>, String)> {
    let k = 1.0 / ppu.max(1.0);
    let mut bin = Bin { data: vec![], views: vec![], accs: vec![] };
    let mut rest = doc.eval_pose(None, 0.0);
    let mut anim_poses: Vec<Vec<Pose>> = doc
        .anims
        .iter()
        .map(|a| {
            let nf = a.frames();
            (0..nf).into_par_iter().map(|f| doc.eval_pose(Some(a), f as f32 / a.fps)).collect()
        })
        .collect();
    const A0: f32 = 0.004;
    let nn = doc.nodes.len();
    let mul_layer = |i: usize| doc.layer(i).is_some_and(|l| l.blend == crate::model::Blend::Multiply);
    let fac = |i: usize, p: &Pose, a: Option<&Anim>, t: f32| -> [f32; 4] {
        let Some(l) = doc.layer(i) else { return [1.0, 1.0, 1.0, p.nodes[i].eff_alpha.clamp(0.0, 1.0)] };
        let (al, c) = if l.fx.iter().any(|f| f.on && color_fx(&f.ty)) {
            let (_, al, tn) = doc.deform_local(i, a, t, true);
            let mut c = [1.0f32; 3];
            if let Some((col, amt)) = tn {
                for k in 0..3 {
                    c[k] = 1.0 + (col[k] - 1.0) * amt;
                }
            }
            (al, c)
        } else {
            (1.0, [1.0; 3])
        };
        let tn = if godot && mul_layer(i) { [1.0; 3] } else { l.tint };
        [tn[0] * c[0], tn[1] * c[1], tn[2] * c[2], (p.nodes[i].eff_alpha * al).clamp(0.0, 1.0)]
    };
    let fac_rest: Vec<[f32; 4]> = (0..nn).map(|i| fac(i, &rest, None, 0.0)).collect();
    let fac_anim: Vec<Vec<Vec<[f32; 4]>>> = doc
        .anims
        .iter()
        .zip(&anim_poses)
        .map(|(a, ps)| ps.par_iter().enumerate().map(|(f, p)| (0..nn).map(|i| fac(i, p, Some(a), f as f32 / a.fps)).collect()).collect())
        .collect();
    let base_fac: Vec<[f32; 4]> = (0..nn)
        .map(|i| {
            let mut b = fac_rest[i];
            if rest.nodes[i].eff_alpha <= A0 {
                b[3] = anim_poses
                    .iter()
                    .zip(&fac_anim)
                    .flat_map(|(ps, fs)| ps.iter().zip(fs))
                    .filter(|(p, _)| p.nodes[i].eff_alpha > A0)
                    .map(|(_, f)| f[i][3])
                    .fold(0.0f32, f32::max)
                    .max(A0)
                    .min(1.0);
            }
            b
        })
        .collect();
    let alpha_ptr: Vec<bool> = (0..nn)
        .map(|i| {
            anim_poses
                .iter()
                .zip(&fac_anim)
                .flat_map(|(ps, fs)| ps.iter().zip(fs))
                .any(|(p, f)| p.nodes[i].eff_alpha > A0 && (0..4).any(|c| (f[i][c] - base_fac[i][c]).abs() > 1e-3))
        })
        .collect();
    for n in rest.nodes.iter_mut().chain(anim_poses.iter_mut().flatten().flat_map(|p| p.nodes.iter_mut())) {
        if n.eff_alpha <= A0 {
            n.hidden = true;
        }
    }
    let hid_rest: Vec<bool> = rest.nodes.iter().map(|n| n.hidden).collect();
    let ever: Vec<bool> =
        (0..doc.nodes.len()).map(|i| !hid_rest[i] || anim_poses.iter().any(|ps| ps.iter().any(|p| !p.nodes[i].hidden))).collect();
    let vis_baked = (0..doc.nodes.len())
        .filter(|i| ever[*i] && (hid_rest[*i] || anim_poses.iter().any(|ps| ps.iter().any(|p| p.nodes[*i].hidden))))
        .count();
    let mut nodes: Vec<Value> = vec![];
    let mut names = std::collections::HashSet::<String>::new();
    let mut uniq = |base: &str| {
        let b = slug(base);
        let mut n = b.clone();
        let mut i = 2;
        while !names.insert(n.clone()) {
            n = format!("{b}_{i}");
            i += 1;
        }
        n
    };
    let quat = |rot: f32| {
        let h = rot.to_radians() / 2.0;
        [0.0, 0.0, h.sin(), h.cos()]
    };
    let skel = nodes.len();
    nodes.push(json!({"name": "Skeleton2D", "children": []}));
    let mut bone_node = std::collections::HashMap::new();
    let mut bone_name = std::collections::HashMap::new();
    for b in &doc.bones {
        let n = uniq(&b.name);
        bone_node.insert(b.id, nodes.len());
        bone_name.insert(b.id, n.clone());
        nodes.push(json!({"name": n, "translation": [b.x * k, b.y * k, 0.0], "rotation": quat(b.rot), "scale": [b.sx, b.sy, 1.0], "children": [], "extras": {"kiln_length": b.len * k}}));
    }
    for b in &doc.bones {
        let me = bone_node[&b.id];
        let parent = b.parent.and_then(|p| bone_node.get(&p).copied()).unwrap_or(skel);
        nodes[parent]["children"].as_array_mut().unwrap().push(json!(me));
    }
    let att: AttMap = (0..doc.nodes.len())
        .filter_map(|id| att_local(doc, &rest, id).map(|v| (id, (bone_node[&doc.attach_of(id).unwrap().bone], v))))
        .collect();
    let mut node_of: std::collections::HashMap<Id, usize> = std::collections::HashMap::new();
    let mut gname = std::collections::HashMap::new();
    fn walk(
        doc: &Doc,
        ids: &[Id],
        parent_node: Option<usize>,
        nodes: &mut Vec<Value>,
        node_of: &mut std::collections::HashMap<Id, usize>,
        gname: &mut std::collections::HashMap<Id, String>,
        uniq: &mut dyn FnMut(&str) -> String,
        k: f32,
        scene_roots: &mut Vec<usize>,
        ever: &[bool],
        hid: &[bool],
        att: &AttMap,
    ) {
        for &id in ids {
            if !ever[id] || doc.ext.scene.cameras.contains_key(&id) {
                continue;
            }
            if let Kind::Group { children } = &doc.nodes[id].kind {
                let x = att_xf(att, id, doc.nodes[id].xf);
                let n = uniq(&doc.nodes[id].name);
                let me = nodes.len();
                let h = x.rot.to_radians() / 2.0;
                nodes.push(json!({"name": n, "translation": [x.x * k, x.y * k, 0.0], "rotation": [0.0, 0.0, h.sin(), h.cos()], "scale": if hid[id] { [0.0, 0.0, 0.0] } else { [x.sx, x.sy, 1.0] }, "children": []}));
                node_of.insert(id, me);
                gname.insert(id, n);
                match att.get(&id).map(|a| a.0).or(parent_node) {
                    Some(p) => nodes[p]["children"].as_array_mut().unwrap().push(json!(me)),
                    None => scene_roots.push(me),
                }
                walk(doc, children, Some(me), nodes, node_of, gname, uniq, k, scene_roots, ever, hid, att);
            }
        }
    }
    let mut scene_roots = vec![skel];
    walk(doc, &doc.roots, None, &mut nodes, &mut node_of, &mut gname, &mut uniq, k, &mut scene_roots, &ever, &hid_rest, &att);
    let mut meshes: Vec<Value> = vec![];
    let mut images: Vec<Value> = vec![];
    let mut textures: Vec<Value> = vec![];
    let mut materials: Vec<Value> = vec![];
    let mut skins: Vec<Value> = vec![];
    struct MeshInfo {
        node: usize,
        id: Id,
        bound: bool,
        tnames: Vec<String>,
        ranges: Vec<(u32, usize, usize)>,
        hide: Option<usize>,
        mat: usize,
    }
    let mut infos: Vec<MeshInfo> = vec![];
    let mut warnings: Vec<String> = vec![];
    let (mut blend_lost, mut mul_fade, mut shade_lost): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let mut order = 0f32;
    fn flat(doc: &Doc, ids: &[Id], out: &mut Vec<Id>) {
        for &i in ids {
            match &doc.nodes[i].kind {
                Kind::Group { children } => flat(doc, children, out),
                Kind::Layer(_) => {
                    if !doc.fx.is_effect(i) {
                        out.push(i)
                    }
                }
            }
        }
    }
    let mut layer_ids = vec![];
    flat(doc, &doc.roots, &mut layer_ids);
    let cnames = clip_names(doc);
    doc.bake_liquids_static();
    let mut bake_notes: Vec<String> = vec![];
    let pngs: Vec<Option<Vec<u8>>> = layer_ids
        .iter()
        .map(|&i| {
            let l = doc.layer(i).unwrap();
            let mut px = g.read_tex(&l.color, 4);
            if let Some(animated) = doc.bake_masks(g, i, &mut px) {
                if animated {
                    bake_notes.push(format!(
                        "'{}': animated mask exported as its rest-pose shape (use sprite sheet / GIF / video for the animated cut)",
                        doc.nodes[i].name
                    ));
                }
            }
            if doc.ext.liquids.contains_key(&i) {
                bake_notes.push(format!(
                    "'{}': liquid exported as one developed still (glTF cannot play procedural drips; use sprite sheet / GIF / video)",
                    doc.nodes[i].name
                ));
            }
            if ever[i] && (!l.masks.is_empty() || l.clip.is_some()) && px.len() >= (l.w * l.h * 4) as usize {
                let (sx, sy) = (l.src[2] / l.w.max(1) as f32, l.src[3] / l.h.max(1) as f32);
                let lw = l.w as usize;
                let at = |x: usize, y: usize| [l.src[0] + (x as f32 + 0.5) * sx, l.src[1] + (y as f32 + 0.5) * sy];
                let mut cover = vec![1.0f32; lw * l.h as usize];
                for m in &l.masks {
                    let mt = g.read_tex(&m.tex, 1);
                    let (mw, mh) = (m.tex.w as i64, m.tex.h as i64);
                    if mt.len() < (mw * mh) as usize {
                        continue;
                    }
                    for (j, c) in cover.iter_mut().enumerate() {
                        let d = at(j % lw, j / lw);
                        let (qx, qy) = ((d[0] - m.x as f32).floor() as i64, (d[1] - m.y as f32).floor() as i64);
                        *c *= if qx < 0 || qy < 0 || qx >= mw || qy >= mh { m.init } else { mt[(qy * mw + qx) as usize] as f32 / 255.0 };
                    }
                }
                if let Some(b) = l.clip.and_then(|c| doc.layer(c)) {
                    let bt = g.read_tex(&b.color, 4);
                    let (bw, bh) = (b.w as i64, b.h as i64);
                    if bt.len() >= (bw * bh * 4) as usize {
                        for (j, c) in cover.iter_mut().enumerate() {
                            let d = at(j % lw, j / lw);
                            let (qx, qy) = ((d[0] - b.src[0]).floor() as i64, (d[1] - b.src[1]).floor() as i64);
                            *c *= if qx < 0 || qy < 0 || qx >= bw || qy >= bh {
                                0.0
                            } else {
                                bt[((qy * bw + qx) * 4 + 3) as usize] as f32 / 255.0
                            };
                        }
                    }
                }
                for (p, c) in px.chunks_mut(4).zip(&cover) {
                    p[3] = (p[3] as f32 * c.clamp(0.0, 1.0)).round() as u8;
                }
            }
            if godot && ever[i] && l.blend == crate::model::Blend::Multiply {
                for p in px.chunks_mut(4) {
                    let a = p[3] as f32 / 255.0 * base_fac[i][3];
                    for c in 0..3 {
                        p[c] = (255.0 - (255.0 - p[c] as f32 * l.tint[c]) * a).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            if ever[i] && (l.w > 16384 || l.h > 16384) {
                bake_notes.push(format!(
                    "'{}': texture {}x{} px is over Godot's 16384 px limit (Godot will fail to import it; scale the layer down)",
                    doc.nodes[i].name, l.w, l.h
                ));
            }
            (ever[i], px, l.w, l.h)
        })
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|(on, px, w, h)| if !on { None } else { png(w, h, &px).ok() })
        .collect();
    warnings.extend(bake_notes);
    if let Some(n) = filter_note(doc, true) {
        warnings.push(n);
    }
    for (li, &id) in layer_ids.iter().enumerate() {
        if !ever[id] {
            continue;
        }
        let l = doc.layer(id).unwrap();
        let z = order * 0.002;
        order += 1.0;
        let bound = doc.is_bound(id);
        let m0 = rest.nodes[id].world;
        let v = doc.rest_local(id);
        let n = v.len();
        let pos: Vec<f32> = v
            .iter()
            .flat_map(|p| {
                let q = if bound { apply(&m0, p[0], p[1]) } else { *p };
                [q[0] * k, q[1] * k, z]
            })
            .collect();
        let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in pos.chunks(3) {
            for c in 0..3 {
                mn[c] = mn[c].min(p[c]);
                mx[c] = mx[c].max(p[c]);
            }
        }
        let uv: Vec<f32> = l.uvs().into_owned();
        let idx: Vec<u32> = l.tris().into_owned();
        let mut attrs = json!({});
        attrs["POSITION"] = json!(bin.f32s(&pos, "VEC3", n, Some((mn, mx))));
        attrs["TEXCOORD_0"] = json!(bin.f32s(&uv, "VEC2", n, None));
        let ia = bin.acc(bytemuck::cast_slice(&idx), Some(34963), 5125, idx.len(), "SCALAR", None, false);
        let mut skin_ix: Option<usize> = None;
        if bound {
            let bd = l.bind.as_ref().unwrap();
            attrs["JOINTS_0"] = json!(bin.acc(&bd.idx, None, 5121, n, "VEC4", None, false));
            attrs["WEIGHTS_0"] = json!(bin.f32s(&bd.wt, "VEC4", n, None));
            let ibm: Vec<f32> = bd
                .bones
                .iter()
                .flat_map(|b| {
                    let w = rest.bones[b].world;
                    let m = [w[0], w[1], 0.0, 0.0, w[2], w[3], 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, w[4] * k, w[5] * k, 0.0, 1.0];
                    let iv = inv(&[w[0], w[1], w[2], w[3], w[4] * k, w[5] * k]);
                    let _ = m;
                    vec![iv[0], iv[1], 0.0, 0.0, iv[2], iv[3], 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, iv[4], iv[5], 0.0, 1.0]
                })
                .collect();
            let ibma = bin.f32s(&ibm, "MAT4", bd.bones.len(), None);
            skins.push(
                json!({"inverseBindMatrices": ibma, "joints": bd.bones.iter().map(|b| bone_node[b]).collect::<Vec<_>>(), "skeleton": skel}),
            );
            skin_ix = Some(skins.len() - 1);
        }
        let deforms = l.fx.iter().any(|f| f.on && !color_fx(&f.ty))
            || doc.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| !t.ffd.is_empty()))
            || doc.ext.rigx.touches_deform(id)
            || doc.ext.bends_touch(doc, id);
        let (mut targets, mut tnames, mut ranges) = (vec![], vec![], vec![]);
        if deforms {
            let always = l.fx.iter().any(|f| f.on && !color_fx(&f.ty)) || doc.ext.rigx.touches_deform(id) || doc.ext.bends_touch(doc, id);
            let used = |a: &Anim| always || a.nodes.get(&id).is_some_and(|t| !t.ffd.is_empty());
            let total: usize = doc.anims.iter().filter(|a| used(a)).map(|a| a.frames()).sum();
            if total > 480 {
                warnings.push(format!("'{}': effects not baked ({total} frames over the 480 limit)", doc.nodes[id].name));
            } else {
                for (ai, a) in doc.anims.iter().enumerate() {
                    if !used(a) {
                        ranges.push((a.id, tnames.len(), 0));
                        continue;
                    }
                    ranges.push((a.id, tnames.len(), a.frames()));
                    let fr: Vec<Vec<f32>> = (0..a.frames())
                        .into_par_iter()
                        .map(|f| {
                            let (mut dv, _, _) = doc.deform_local(id, Some(a), f as f32 / a.fps, true);
                            doc.ext.bend_local(doc, id, Some(a), f as f32 / a.fps, anim_poses[ai].get(f), Some(&rest), &mut dv);
                            dv.iter()
                                .zip(&v)
                                .flat_map(|(p, q)| {
                                    let (mut dx, mut dy) = (p[0] - q[0], p[1] - q[1]);
                                    if bound {
                                        let t = dx;
                                        dx = m0[0] * dx + m0[2] * dy;
                                        dy = m0[1] * t + m0[3] * dy;
                                    }
                                    [dx * k, dy * k, 0.0]
                                })
                                .collect()
                        })
                        .collect();
                    for (f, d) in fr.iter().enumerate() {
                        targets.push(json!({"POSITION": bin.f32s(d, "VEC3", n, None)}));
                        tnames.push(format!("{}_{f}", cnames[ai]));
                    }
                }
            }
        }
        let mut hide_ix: Option<usize> = None;
        if bound && (hid_rest[id] || anim_poses.iter().any(|ps| ps.iter().any(|p| p.nodes[id].hidden))) {
            let off: Vec<f32> = (0..n).flat_map(|_| [1.0e5f32, 1.0e5, 0.0]).collect();
            hide_ix = Some(tnames.len());
            targets.push(json!({"POSITION": bin.f32s(&off, "VEC3", n, None)}));
            tnames.push("hide".to_string());
        }
        let mut prim = json!({"attributes": attrs, "indices": ia, "material": materials.len(), "mode": 4});
        if !targets.is_empty() {
            prim["targets"] = json!(targets);
        }
        let mut mesh = json!({"primitives": [prim]});
        if !tnames.is_empty() {
            let mut w0 = vec![0.0; tnames.len()];
            if let (Some(h), true) = (hide_ix, hid_rest[id]) {
                w0[h] = 1.0;
            }
            mesh["weights"] = json!(w0);
            mesh["extras"] = json!({"targetNames": tnames});
        }
        let Some(pngb) = &pngs[li] else { continue };
        let bv = bin.view(pngb, None);
        images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": slug(&doc.nodes[id].name)}));
        textures.push(json!({"source": images.len() - 1, "sampler": 0}));
        let suffix = if godot { godot_blend(l.blend) } else { (l.blend == crate::model::Blend::Normal).then_some("") };
        if suffix.is_none() {
            blend_lost.push(format!("{} ({})", doc.nodes[id].name, l.blend.label()));
        } else if godot && l.blend == crate::model::Blend::Multiply && (base_fac[id][3] < 0.999 || alpha_ptr[id]) {
            mul_fade.push(doc.nodes[id].name.clone());
        }
        let hard = cutout && base_fac[id][3] >= 0.999 && !alpha_ptr[id] && l.blend == crate::model::Blend::Normal;
        let mut mat = json!({"name": slug(&doc.nodes[id].name), "pbrMetallicRoughness": {"baseColorTexture": {"index": textures.len() - 1}, "metallicFactor": 0.0, "roughnessFactor": 1.0}, "doubleSided": true, "alphaMode": if hard { "MASK" } else { "BLEND" }, "extensions": {"KHR_materials_unlit": {}}});
        if hard {
            mat["alphaCutoff"] = json!(0.5);
        }
        if let Some(mode) = suffix.filter(|m| godot && !m.is_empty()) {
            mat["extras"] = json!({"kiln_blend": mode});
        }
        {
            let f = base_fac[id];
            if f.iter().any(|c| *c < 0.999) {
                mat["pbrMetallicRoughness"]["baseColorFactor"] = json!([lin(f[0]), lin(f[1]), lin(f[2]), f[3]]);
            }
        }
        if l.mesh.shade.on && l.mesh.shade.strength > 0.0 {
            shade_lost.push(doc.nodes[id].name.clone());
        }
        materials.push(mat);
        meshes.push(mesh);
        let nm = uniq(&doc.nodes[id].name);
        let me = nodes.len();
        let mut node = json!({"name": nm, "mesh": meshes.len() - 1, "children": []});
        if let Some(s) = skin_ix {
            node["skin"] = json!(s);
        }
        if !bound {
            let x = att_xf(&att, id, doc.nodes[id].xf);
            let h = x.rot.to_radians() / 2.0;
            node["translation"] = json!([x.x * k, x.y * k, 0.0]);
            node["rotation"] = json!([0.0, 0.0, h.sin(), h.cos()]);
            node["scale"] = if hid_rest[id] { json!([0.0, 0.0, 0.0]) } else { json!([x.sx, x.sy, 1.0]) };
        }
        nodes.push(node);
        match if bound { None } else { att.get(&id).map(|a| a.0).or_else(|| doc.nodes[id].parent.and_then(|p| node_of.get(&p).copied())) } {
            Some(p) => nodes[p]["children"].as_array_mut().unwrap().push(json!(me)),
            None => scene_roots.push(me),
        }
        node_of.insert(id, me);
        infos.push(MeshInfo { node: me, id, bound, tnames, ranges, hide: hide_ix, mat: materials.len() - 1 });
    }
    if !blend_lost.is_empty() {
        warnings.push(format!(
            "blend mode exported as Normal (no {} equivalent): {}",
            if godot { "Godot" } else { "glTF" },
            blend_lost.join(", ")
        ));
    }
    if !mul_fade.is_empty() {
        warnings.push(format!(
            "Multiply layers keep their rest opacity in Godot (its multiply blend has no opacity, fades do not play): {}",
            mul_fade.join(", ")
        ));
    }
    if !shade_lost.is_empty() {
        warnings.push(format!("mesh shading is not exported: {}", shade_lost.join(", ")));
    }
    {
        let lost: Vec<String> = doc
            .ext
            .groups
            .iter()
            .filter(|(id, _)| **id < doc.nodes.len() && ever[**id])
            .filter_map(|(&id, gp)| {
                let fades = rest.nodes[id].eff_alpha < 0.999 || anim_poses.iter().flatten().any(|p| p.nodes[id].eff_alpha < 0.999);
                let multi = matches!(&doc.nodes[id].kind, Kind::Group { children } if children.len() > 1);
                (gp.blend() != crate::model::Blend::Normal || (gp.isolated && fades && multi)).then(|| doc.nodes[id].name.clone())
            })
            .collect();
        if !lost.is_empty() {
            warnings.push(format!(
                "group blend mode / isolated group opacity not exported (opacity goes on each layer, overlaps show through): {}",
                lost.join(", ")
            ));
        }
    }
    if godot && infos.len() > 256 {
        warnings.push(format!(
            "{} layers: Godot's render priority covers 256, the rest are ordered by depth only (merge layers if the order looks wrong)",
            infos.len()
        ));
    }
    let mut cams_json: Vec<Value> = vec![];
    let mut cam_nodes: Vec<(Id, usize, usize)> = vec![];
    let mut uses_pointer = false;
    {
        let mut cids: Vec<Id> = doc.ext.scene.cameras.keys().copied().filter(|i| doc.is_live(*i)).collect();
        if let Some(ac) = doc.active_camera() {
            cids.sort_by_key(|i| if *i == ac { 0 } else { 1 });
        }
        for cid in cids {
            let cam = &doc.ext.scene.cameras[&cid];
            let v = doc.camera_view_in(&rest, cid, cam, None, 0.0);
            let d = decompose(&v.world);
            let nm = uniq(&doc.nodes[cid].name);
            let me = nodes.len();
            let h = d.rot.to_radians() / 2.0;
            cams_json.push(json!({"type": "orthographic", "name": nm, "orthographic": {"xmag": v.w * k / 2.0, "ymag": v.h * k / 2.0, "znear": 0.1, "zfar": 100.0}}));
            nodes.push(json!({"name": nm, "camera": cams_json.len() - 1, "translation": [d.x * k, d.y * k, 10.0], "rotation": [0.0, 0.0, h.sin(), h.cos()], "extras": {"kiln_resolution": [cam.w, cam.h], "kiln_active": doc.active_camera() == Some(cid)}}));
            scene_roots.push(me);
            cam_nodes.push((cid, me, cams_json.len() - 1));
        }
    }
    let fx_note = if !godot {
        if doc.fx.effect_layers.values().any(|e| e.stack.any_active()) {
            " · screen effects are not in a plain glTF (use the Godot export, or bake to a sheet / GIF)".to_string()
        } else {
            String::new()
        }
    } else {
        let mut order: Vec<usize> = vec![];
        let mut st: Vec<usize> = doc.roots.iter().rev().copied().collect();
        while let Some(i) = st.pop() {
            if i >= doc.nodes.len() {
                continue;
            }
            order.push(i);
            for c in doc.children(i).iter().rev() {
                st.push(*c);
            }
        }
        let mut groups: Vec<crate::screenfx::lang::SpatialGroup> = vec![];
        let mut layer_shaders = 0;
        let mut mask_layers: Vec<usize> = vec![];
        let mut dropped_masks = 0;
        let mut group_ids: Vec<usize> = vec![];
        for &id in &order {
            if !doc.is_live(id) || doc.nodes[id].hidden {
                continue;
            }
            if let Some(e) = doc.fx.effect_layers.get(&id) {
                let act: Vec<_> = e.stack.items.iter().filter(|i| i.active()).filter_map(|i| i.template().map(|t| (t, i))).collect();
                if act.is_empty() {
                    continue;
                }
                let masked = !doc.ext.chain_defs(doc, id).is_empty();
                let ch = if masked {
                    if mask_layers.len() < 3 {
                        mask_layers.push(id);
                        Some(mask_layers.len() - 1)
                    } else {
                        dropped_masks += 1;
                        None
                    }
                } else {
                    None
                };
                let (opacity, blend) = (
                    rest.nodes[id].eff_alpha.clamp(0.0, 1.0),
                    doc.layer(id).map_or(0, |l| crate::screenfx::lang::blend_from_layer(l.blend.index())),
                );
                groups.push(crate::screenfx::lang::SpatialGroup { items: act, mask: ch, opacity, blend, alpha_mask: e.alpha_mask });
                group_ids.push(id);
            }
            if doc.fx.layer_stacks.get(&id).is_some_and(|s| s.any_active()) {
                layer_shaders += 1;
            }
        }
        let n_items: usize = groups.iter().map(|g| g.items.len()).sum();
        let mut note = String::new();
        if n_items > 0 {
            let mut slice = 0usize;
            let mut used = vec![false; groups.len() + 1];
            for &id in &order {
                if group_ids.contains(&id) {
                    slice += 1;
                    continue;
                }
                if let Some(&n) = node_of.get(&id)
                    && doc.layer(id).is_some()
                    && !doc.fx.is_effect(id)
                    && nodes[n].get("mesh").is_some()
                {
                    used[slice] = true;
                    let o = nodes[n].as_object_mut().unwrap();
                    let e = o.entry("extras").or_insert(json!({}));
                    e["kiln_slice"] = json!(slice);
                }
            }
            let mut passes: Vec<Value> = vec![];
            for (n, g) in groups.iter().enumerate() {
                for (t, item) in &g.items {
                    passes.push(
                        json!({"t": "fx", "shader": crate::screenfx::lang::godot_pass(t, item, &format!("{} (layer {})", t.label, n + 1))}),
                    );
                }
                passes.push(json!({"t": "grp", "shader": crate::screenfx::lang::godot_group_pass(g.opacity, g.blend, g.alpha_mask, g.mask, &format!("layer {}", n + 1))}));
                if used[n + 1] {
                    passes.push(json!({"t": "over", "slice": n + 1}));
                }
            }
            let extras = json!({"kiln_fx": {"passes": passes, "canvas_units": [doc.width as f32 * k, doc.height as f32 * k], "canvas_px": [doc.width, doc.height], "effects": n_items, "slices": groups.len() + 1}});
            let pos = [-1.0f32, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0];
            let pa = bin.f32s(&pos, "VEC3", 4, Some(([-1.0, -1.0, 0.0], [1.0, 1.0, 0.0])));
            let idx: [u16; 6] = [0, 1, 2, 0, 2, 3];
            let ia = bin.acc(bytemuck::cast_slice(&idx), None, 5123, 6, "SCALAR", None, false);
            let mut mat = json!({"name": "kiln_fx_hidden", "pbrMetallicRoughness": {"baseColorFactor": [1.0, 1.0, 1.0, 0.0], "metallicFactor": 0.0, "roughnessFactor": 1.0}, "doubleSided": true, "alphaMode": "BLEND", "extensions": {"KHR_materials_unlit": {}}});
            if !mask_layers.is_empty() {
                let (dw, dh) = (doc.width.max(1) as f32, doc.height.max(1) as f32);
                let to_px = move |p: V2| [p[0] + dw / 2.0, dh / 2.0 - p[1]];
                let (sw, sh) = (doc.width.max(1) as usize, doc.height.max(1) as usize);
                let kk = (1024.0 / sw as f32).min(1.0);
                let (mw, mh) = (((sw as f32 * kk) as usize).max(1), ((sh as f32 * kk) as usize).max(1));
                let mut img = vec![255u8; mw * mh * 4];
                for (ch, &id) in mask_layers.iter().enumerate() {
                    let Some(m) = doc.ext.rt_masks_stage(doc, id, &rest, &to_px).into_iter().next() else { continue };
                    let full = g.read_tex(&m.tex, 1);
                    if full.len() < sw * sh {
                        continue;
                    }
                    for y in 0..mh {
                        for x in 0..mw {
                            let (x0, x1, y0, y1) = (
                                x * sw / mw,
                                ((x + 1) * sw / mw).max(x * sw / mw + 1).min(sw),
                                y * sh / mh,
                                ((y + 1) * sh / mh).max(y * sh / mh + 1).min(sh),
                            );
                            let (mut acc, mut n) = (0u32, 0u32);
                            for yy in y0..y1 {
                                for xx in x0..x1 {
                                    acc += full[yy * sw + xx] as u32;
                                    n += 1;
                                }
                            }
                            img[(y * mw + x) * 4 + ch] = (acc / n.max(1)) as u8;
                        }
                    }
                }
                if let Ok(pngb) = png(mw as u32, mh as u32, &img) {
                    let bv = bin.view(&pngb, None);
                    images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": "kiln_fx_masks"}));
                    textures.push(json!({"source": images.len() - 1, "sampler": 0}));
                    mat["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": textures.len() - 1});
                }
            }
            materials.push(mat);
            meshes
                .push(json!({"primitives": [{"attributes": {"POSITION": pa}, "indices": ia, "material": materials.len() - 1, "mode": 4}]}));
            let me = nodes.len();
            nodes.push(json!({"name": "Kiln_FX", "mesh": meshes.len() - 1, "extras": extras}));
            scene_roots.push(me);
            note.push_str(&crate::pl(format!(
                " · {} screen effect(s) as a live Godot shader (drag the saved .tscn into your scene){}",
                n_items,
                if mask_layers.is_empty() {
                    String::new()
                } else {
                    format!(" · {} effect mask(s) included (positioned for the exported camera)", mask_layers.len())
                }
            )));
            if dropped_masks > 0 {
                note.push_str(&crate::pl(format!(" · {dropped_masks} more masked effect layer(s) exported without a mask (3 maximum)")));
            }
        }
        if n_items > 0
            && (doc.anims.iter().any(|a| !a.params.is_empty())
                || group_ids
                    .iter()
                    .any(|&id| anim_poses.iter().flatten().any(|p| (p.nodes[id].eff_alpha - rest.nodes[id].eff_alpha).abs() > 1e-3)))
        {
            note.push_str(" · animated screen-effect settings and effect-layer opacity play at their rest values in Godot (bake to a sheet / GIF / video for those)");
        }
        if layer_shaders > 0 {
            note.push_str(&crate::pl(format!(" · {layer_shaders} per-layer shader(s) cannot be exported")));
        }
        note
    };
    let mut anims: Vec<Value> = vec![];
    for (ai, a) in doc.anims.iter().enumerate() {
        let nf = a.frames();
        let times: Vec<f32> = (0..nf).map(|f| f as f32 / a.fps).collect();
        let poses: &Vec<Pose> = &anim_poses[ai];
        let t_acc = bin.f32s(&times, "SCALAR", nf, Some(([0.0; 3], [a.length, 0.0, 0.0])));
        let (mut samplers, mut channels): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
        let mut trs_channels = |bin: &mut Bin, node: usize, get: &dyn Fn(&Pose) -> (f32, f32, f32, f32, f32, bool)| {
            let (mut p, mut r, mut s, mut hid) = (vec![], vec![], vec![], vec![]);
            for pose in poses {
                let (x, y, rot, sx, sy, h) = get(pose);
                p.extend_from_slice(&[x * k, y * k, 0.0]);
                let h2 = rot.to_radians() / 2.0;
                r.extend_from_slice(&[0.0, 0.0, h2.sin(), h2.cos()]);
                s.extend_from_slice(&[sx, sy, 1.0]);
                hid.push(h);
            }
            for (path, data, ty) in [("translation", p, "VEC3"), ("rotation", r, "VEC4")] {
                let o = bin.f32s(&data, ty, nf, None);
                samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": path}}));
            }
            let input = if hid.windows(2).all(|w| w[0] == w[1]) {
                t_acc
            } else {
                let (mut st, mut sv) = (vec![], vec![]);
                for f in 0..nf {
                    if f > 0 && hid[f] != hid[f - 1] {
                        st.push(times[f] - (times[f] - times[f - 1]).min(1.0) * 0.01);
                        sv.extend_from_slice(&s[(f - 1) * 3..f * 3]);
                    }
                    st.push(times[f]);
                    sv.extend_from_slice(&s[f * 3..f * 3 + 3]);
                }
                s = sv;
                let n = st.len();
                bin.f32s(&st, "SCALAR", n, Some(([st[0], 0.0, 0.0], [st[n - 1], 0.0, 0.0])))
            };
            let cnt = s.len() / 3;
            let o = bin.f32s(&s, "VEC3", cnt, None);
            samplers.push(json!({"input": input, "output": o, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": "scale"}}));
        };
        for b in &doc.bones {
            if a.bones.get(&b.id).is_some_and(|t| t.animates_trs()) || b.phys.active() || doc.ext.rigx.touches_bone(b.id) {
                let id = b.id;
                trs_channels(&mut bin, bone_node[&id], &|p: &Pose| {
                    let b = &p.bones[&id];
                    (b.x, b.y, b.rot, b.sx, b.sy, false)
                });
            }
        }
        for (&nid, &gn) in node_of.iter() {
            let vis_chg = poses.iter().any(|p| p.nodes[nid].hidden != hid_rest[nid]);
            let att_moves = att.contains_key(&nid) && {
                let r0 = att_local(doc, &rest, nid);
                poses.iter().any(|p| differs(&att_local(doc, p, nid), &r0))
            };
            let animated = a.nodes.get(&nid).is_some_and(|t| t.animates_trs()) || doc.ext.rigx.touches_node(nid) || vis_chg || att_moves;
            let is_bound_mesh = infos.iter().any(|m| m.id == nid && m.bound);
            if animated && !is_bound_mesh {
                trs_channels(&mut bin, gn, &|p: &Pose| {
                    let x = &p.nodes[nid].xf;
                    let h = p.nodes[nid].hidden;
                    let (px, py, pr, psx, psy) = match att_local(doc, p, nid) {
                        Some(v) => (v[0], v[1], v[2], v[3], v[4]),
                        None => (x.x, x.y, x.rot, x.sx, x.sy),
                    };
                    (px, py, pr, if h { 0.0 } else { psx }, if h { 0.0 } else { psy }, h)
                });
            }
        }
        for m in &infos {
            if m.tnames.is_empty() {
                continue;
            }
            let (at, cnt) = m.ranges.iter().find(|r| r.0 == a.id).map_or((0, 0), |r| (r.1, r.2));
            let tn = m.tnames.len();
            let mut w = vec![0f32; nf * tn];
            for f in 0..cnt.min(nf) {
                w[f * tn + at + f] = 1.0;
            }
            if let Some(h) = m.hide {
                for f in 0..nf {
                    if poses[f].nodes[m.id].hidden {
                        w[f * tn + h] = 1.0;
                    }
                }
            }
            let o = bin.f32s(&w, "SCALAR", nf * tn, None);
            samplers.push(json!({"input": t_acc, "output": o, "interpolation": "STEP"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": m.node, "path": "weights"}}));
        }
        for m in &infos {
            if !alpha_ptr[m.id] {
                continue;
            }
            uses_pointer = true;
            let cv = |c: f32| if godot { c.clamp(0.0, 1.0) } else { lin(c) };
            let data: Vec<f32> = fac_anim[ai]
                .iter()
                .flat_map(|f| {
                    let c = f[m.id];
                    [cv(c[0]), cv(c[1]), cv(c[2]), c[3]]
                })
                .collect();
            let o = bin.f32s(&data, "VEC4", nf, None);
            samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"path": "pointer", "extensions": {"KHR_animation_pointer": {"pointer": format!("/materials/{}/pbrMetallicRoughness/baseColorFactor", m.mat)}}}}));
        }
        for &(cid, cn, ci) in &cam_nodes {
            let cam = &doc.ext.scene.cameras[&cid];
            let views: Vec<CamView> = (0..nf).map(|f| doc.camera_view_in(&poses[f], cid, cam, Some(a), f as f32 / a.fps)).collect();
            let r0 = &views[0];
            let moves = views.iter().any(|v| {
                (v.world[4] - r0.world[4]).abs() > 1e-3
                    || (v.world[5] - r0.world[5]).abs() > 1e-3
                    || (v.world[0] - r0.world[0]).abs() > 1e-5
                    || (v.world[1] - r0.world[1]).abs() > 1e-5
            });
            if moves {
                let (mut p, mut r) = (vec![], vec![]);
                for v in &views {
                    let d = decompose(&v.world);
                    p.extend_from_slice(&[d.x * k, d.y * k, 10.0]);
                    let h = d.rot.to_radians() / 2.0;
                    r.extend_from_slice(&[0.0, 0.0, h.sin(), h.cos()]);
                }
                for (path, data, ty) in [("translation", p, "VEC3"), ("rotation", r, "VEC4")] {
                    let o = bin.f32s(&data, ty, nf, None);
                    samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"}));
                    channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": cn, "path": path}}));
                }
            }
            if views.iter().any(|v| (v.w - r0.w).abs() > 1e-3) {
                uses_pointer = true;
                for (axis, get) in [("xmag", (|v: &CamView| v.w) as fn(&CamView) -> f32), ("ymag", |v: &CamView| v.h)]
                    .into_iter()
                    .filter(|(ax, _)| !godot || *ax == "ymag")
                {
                    let data: Vec<f32> = views.iter().map(|v| get(v) * k / 2.0).collect();
                    let o = bin.f32s(&data, "SCALAR", nf, None);
                    samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"}));
                    channels.push(json!({"sampler": samplers.len() - 1, "target": {"path": "pointer", "extensions": {"KHR_animation_pointer": {"pointer": format!("/cameras/{ci}/orthographic/{axis}")}}}}));
                }
            }
        }
        let _ = gname.len();
        let _ = &names;
        if !channels.is_empty() {
            anims.push(json!({"name": clip_gltf_name(&cnames[ai], a.looping, godot), "samplers": samplers, "channels": channels}));
        }
    }
    for n in nodes.iter_mut() {
        if n["children"].as_array().is_some_and(|c| c.is_empty()) {
            n.as_object_mut().unwrap().remove("children");
        }
    }
    let sfx_note = if !godot {
        String::new()
    } else {
        match crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx") {
            Some((t, files)) => {
                let me = nodes.len();
                nodes.push(json!({"name": "Kiln_SFX", "extras": {"kiln_sfx": t}}));
                scene_roots.push(me);
                crate::pl(format!(" · {} sound file(s) in rig2d_sfx/", files.len()))
            }
            None => String::new(),
        }
    };
    let mut root = json!({"asset": {"version": "2.0", "generator": "Kiln"}, "scene": 0, "scenes": [{"nodes": scene_roots}], "nodes": nodes, "meshes": meshes, "materials": materials, "bufferViews": bin.views, "accessors": bin.accs, "buffers": [{"byteLength": bin.data.len()}], "extensionsUsed": ["KHR_materials_unlit"]});
    if godot {
        // Lets Kiln's engine recognise a Rig 2D character on import (godot/patches/kiln/kiln_gltf.h).
        root["asset"]["extras"] = json!({"kiln": "rig2d"});
    }
    if !cams_json.is_empty() {
        root["cameras"] = json!(cams_json);
    }
    if uses_pointer {
        root["extensionsUsed"].as_array_mut().unwrap().push(json!("KHR_animation_pointer"));
    }
    if !images.is_empty() {
        root["images"] = json!(images);
        root["textures"] = json!(textures);
        root["samplers"] = json!([{"magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071}]);
    }
    if !skins.is_empty() {
        root["skins"] = json!(skins);
    }
    if !anims.is_empty() {
        root["animations"] = json!(anims);
    }
    let mut js = serde_json::to_vec(&root)?;
    while js.len() % 4 != 0 {
        js.push(b' ');
    }
    while bin.data.len() % 4 != 0 {
        bin.data.push(0);
    }
    let total = 12 + 8 + js.len() + 8 + bin.data.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin.data);
    Ok((
        "rig2d.glb".into(),
        out,
        sfx_note
            + &crate::pl(format!(
                "{} bones, {} meshes, {} clip(s){}{}{}",
                doc.bones.len(),
                meshes.len(),
                anims.len(),
                if cam_nodes.is_empty() {
                    String::new()
                } else {
                    format!(
                        " · {} orthographic camera(s){}",
                        cam_nodes.len(),
                        if uses_pointer { " (zoom animated via KHR_animation_pointer)" } else { "" }
                    )
                },
                if vis_baked == 0 {
                    String::new()
                } else {
                    format!(
                        " · {vis_baked} node(s) with switch / visibility changes baked as scale 0 (skinned layers: far-away morph target); KHR_node_visibility is not used because engines ignore it"
                    )
                },
                if warnings.is_empty() { String::new() } else { format!(" · {}", warnings.join("; ")) }
            ))
            + &fx_note,
    ))
}
