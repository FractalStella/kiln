use super::*;
// Needs a Moho-exported glTF rig, which cannot ship in the repo (someone's game asset).
// Run: KILN_RIG_GLTF=<rig .gltf> cargo test matches_reference_skinning -- --ignored
#[test]
#[ignore = "needs KILN_RIG_GLTF"]
fn matches_reference_skinning() {
    let path = std::env::var("KILN_RIG_GLTF").expect("set KILN_RIG_GLTF to a Moho-exported .gltf rig");
    let p = std::path::Path::new(&path);
    let Some(g) = crate::gpu::blend_test::test_gpu() else { return };
    let bytes = std::fs::read(p).unwrap();
    let rig = read_bytes(&bytes, p.parent(), "w").unwrap();
    let doc = crate::gfx::rig2d::doc::Doc::from_gltf_rig(&g, rig);
    let gl = gltf::Gltf::from_slice(&bytes).unwrap();
    let d = &gl.document;
    let blob = crate::gfx::scene3d::import::load_uri(
        match d.buffers().next().unwrap().source() {
            gltf::buffer::Source::Uri(u) => u,
            _ => panic!(),
        },
        p.parent(),
    )
    .unwrap();
    let bufs = vec![blob];
    let n = d.nodes().len();
    let mut parent = vec![None; n];
    for nd in d.nodes() {
        for c in nd.children() {
            parent[c.index()] = Some(nd.index());
        }
    }
    let rest: Vec<(Vec3, Quat, Vec3)> = d
        .nodes()
        .map(|nd| {
            let (t, r, s) = nd.transform().decomposed();
            (Vec3::from(t), Quat::from_array(r), Vec3::from(s))
        })
        .collect();
    let skin = d.skins().next().unwrap();
    let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
    let ibm: Vec<Mat4> = skin
        .reader(|b| bufs.get(b.index()).map(|v| v.as_slice()))
        .read_inverse_bind_matrices()
        .unwrap()
        .map(|m| Mat4::from_cols_array_2d(&m))
        .collect();
    let an = d.animations().find(|a| a.name() == Some("Idle")).unwrap();
    for (label, frame) in [("rest", None), ("idle k3", Some(3usize)), ("idle k20", Some(20))] {
        let mut loc = rest.clone();
        let mut tt = 0.0f32;
        if let Some(f) = frame {
            for ch in an.channels() {
                let r = ch.reader(|b| bufs.get(b.index()).map(|v| v.as_slice()));
                let times: Vec<f32> = r.read_inputs().unwrap().collect();
                let ni = ch.target().node().index();
                tt = times[f.min(times.len() - 1)];
                match r.read_outputs().unwrap() {
                    gltf::animation::util::ReadOutputs::Translations(it) => {
                        loc[ni].0 = Vec3::from(it.collect::<Vec<_>>()[f.min(times.len() - 1)])
                    }
                    gltf::animation::util::ReadOutputs::Rotations(rr) => {
                        loc[ni].1 = Quat::from_array(rr.into_f32().collect::<Vec<_>>()[f.min(times.len() - 1)])
                    }
                    gltf::animation::util::ReadOutputs::Scales(it) => {
                        loc[ni].2 = Vec3::from(it.collect::<Vec<_>>()[f.min(times.len() - 1)])
                    }
                    _ => {}
                }
            }
        }
        let mut world: Vec<Option<Mat4>> = vec![None; n];
        fn w(i: usize, parent: &[Option<usize>], loc: &[(Vec3, Quat, Vec3)], world: &mut Vec<Option<Mat4>>) -> Mat4 {
            if let Some(m) = world[i] {
                return m;
            }
            let l = Mat4::from_scale_rotation_translation(loc[i].2, loc[i].1, loc[i].0);
            let m = match parent[i] {
                Some(p) => w(p, parent, loc, world) * l,
                None => l,
            };
            world[i] = Some(m);
            m
        }
        let jm: Vec<Mat4> = joints.iter().enumerate().map(|(k, &j)| w(j, &parent, &loc, &mut world) * ibm[k]).collect();
        let anim = frame.map(|_| doc.anims.iter().find(|a| a.name == "Idle").unwrap().clone());
        let t = if frame.is_some() { tt } else { 1e-5 };
        let pose = doc.eval_pose(anim.as_ref(), t);
        let mut worst: (f32, String, usize) = (0.0, String::new(), 0);
        let mut scale = 0.0f32;
        for nd in d.nodes().filter(|nd| nd.skin().is_some()) {
            let m = nd.mesh().unwrap();
            let pr = m.primitives().next().unwrap();
            let r = pr.reader(|b| bufs.get(b.index()).map(|v| v.as_slice()));
            let pos: Vec<[f32; 3]> = r.read_positions().unwrap().collect();
            let jj: Vec<[u16; 4]> = r.read_joints(0).unwrap().into_u16().collect();
            let ww: Vec<[f32; 4]> = r.read_weights(0).unwrap().into_f32().collect();
            let Some(id) = doc.nodes.iter().position(|x| Some(x.name.as_str()) == nd.name()) else { continue };
            let dv = doc.deform(id, anim.as_ref(), t, &pose, false).world;
            scale = 1197.0;
            for k in 0..pos.len().min(dv.len()) {
                let mut acc = Vec3::ZERO;
                for q in 0..4 {
                    acc += ww[k][q] * jm[jj[k][q] as usize].transform_point3(Vec3::from(pos[k]));
                }
                let e = ((acc.x * scale - dv[k][0]).powi(2) + (acc.y * scale - dv[k][1]).powi(2)).sqrt();
                if e > worst.0 {
                    worst = (e, nd.name().unwrap_or("").to_string(), k);
                }
            }
        }
        {
            let sc = 1197.0f32;
            let mut rows: Vec<(f32, String, f32, f32)> = vec![];
            for b in &doc.bones {
                let Some(ni) = d.nodes().find(|nd| nd.name() == Some(b.name.as_str())) else { continue };
                let ni = ni.index();
                let wm = w(ni, &parent, &loc, &mut world);
                let bp = pose.bones[&b.id].world;
                let e = ((wm.w_axis.x * sc - bp[4]).powi(2) + (wm.w_axis.y * sc - bp[5]).powi(2)).sqrt();
                let (rz, _) = (crate::import::gltf_rig::z_deg_pub(Quat::from_mat4(&wm)), 0);
                let br = bp[1].atan2(bp[0]).to_degrees();
                rows.push((e, b.name.clone(), rz, br));
            }
            rows.sort_by(|a, b| b.0.total_cmp(&a.0));
            for r in rows.iter().take(3) {
                eprintln!("  {label}: bone {} position error {:.1}px  ref rot {:.1} ours {:.1}", r.1, r.0, r.2, r.3);
            }
            if label == "rest" {
                for nm in ["B|B52", "B|B69"] {
                    let mut cur = doc.bones.iter().find(|b| b.name == nm);
                    let mut chain = vec![];
                    while let Some(b) = cur {
                        chain.push(format!("{}(rot {:.0}, x {:.0}, y {:.0})", b.name, b.rot, b.x, b.y));
                        cur = b.parent.and_then(|p| doc.bones.iter().find(|x| x.id == p));
                    }
                    eprintln!("  OURS chain {}", chain.join(" <- "));
                    let mut j = d.nodes().find(|x| x.name() == Some(nm)).map(|x| x.index());
                    let mut rc = vec![];
                    while let Some(i) = j {
                        rc.push(format!("{}(rot {:.0})", d.nodes().nth(i).unwrap().name().unwrap_or(""), z_deg(loc[i].1)));
                        j = parent[i];
                    }
                    eprintln!("  FILE chain {}", rc.join(" <- "));
                }
            }
            let first = doc.bones.iter().find(|b| b.parent.is_none());
            if let Some(b) = first {
                eprintln!("  root bone {} rest ({:.1},{:.1}) rot {:.1}", b.name, b.x, b.y, b.rot);
            }
        }
        eprintln!("{label}: px/unit ~{scale:.1}, worst vertex error {:.2} px in '{}' vertex {}", worst.0, worst.1, worst.2);
    }
}

#[test]
fn a_model_file_names_its_animations() {
    let file = std::env::temp_dir().join(format!("kiln-model-names-{}.gltf", std::process::id()));
    std::fs::write(&file, "{\"animations\": [{\"name\": \"Idle\"}, {}]}").unwrap();
    assert_eq!(animation_names(&file), vec!["Idle".to_string(), "animation_1".to_string()]);
    let _ = std::fs::remove_file(&file);
}
