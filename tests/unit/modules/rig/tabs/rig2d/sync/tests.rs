use super::*;
#[test]
#[ignore = "needs KILN_SYNC_A and KILN_SYNC_B and KILN_SYNC_DIR"]
fn live_sync_end_to_end() {
    let (Ok(a), Ok(b), Ok(dir)) = (std::env::var("KILN_SYNC_A"), std::env::var("KILN_SYNC_B"), std::env::var("KILN_SYNC_DIR")) else {
        return;
    };
    let (gpu, rs) = crate::test_support::gpu::headless();
    let ctx = egui::Context::default();
    let mut r = Rig2d::new(&gpu, &rs);
    let f = PathBuf::from(&dir).join("live.clip");
    std::fs::copy(&a, &f).unwrap();
    r.start_open(f.clone());
    let t0 = std::time::Instant::now();
    while r.doc.is_none() {
        r.poll_loading();
        assert!(t0.elapsed().as_secs() < 60, "open timed out: {}", r.status);
        std::thread::sleep(Duration::from_millis(20));
    }
    let n_layers = |r: &Rig2d| {
        let d = r.doc.as_ref().unwrap();
        keys(d).iter().filter(|(i, _)| d.layer(*i).is_some()).count()
    };
    let n0 = n_layers(&r);
    assert!(r.doc.as_ref().unwrap().ext.source.is_some(), "a freshly opened .clip is linked");
    println!("opened A: {n0} layers");
    let ls: Vec<Id> = {
        let d = r.doc.as_ref().unwrap();
        keys(d).into_iter().map(|x| x.0).filter(|i| d.layer(*i).is_some()).collect()
    };
    {
        let d = r.doc.as_mut().unwrap();
        d.nodes[ls[0]].name = "renamed in kiln".into();
        let gone = ls[1];
        match d.nodes[gone].parent {
            Some(p) => {
                if let Kind::Group { children } = &mut d.nodes[p].kind {
                    children.retain(|x| *x != gone)
                }
            }
            None => d.roots.retain(|x| *x != gone),
        }
    }
    let wait = |r: &mut Rig2d| {
        let t0 = std::time::Instant::now();
        r.status.clear();
        while !r.status.starts_with("Synced") {
            r.sync_tick(&ctx);
            assert!(t0.elapsed().as_secs() < 30, "no sync: {}", r.status);
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("{}", r.status);
    };
    r.sync_tick(&ctx);
    std::thread::sleep(Duration::from_millis(500));
    let touch = |p: &Path, from: &str| {
        std::fs::copy(from, p).unwrap();
        let fl = std::fs::File::options().write(true).open(p).unwrap();
        fl.set_modified(std::time::SystemTime::now() + Duration::from_secs(2)).unwrap();
    };
    touch(&f, &a);
    wait(&mut r);
    assert_eq!(n_layers(&r), n0 - 1, "the deleted layer stays deleted and nothing is duplicated");
    assert_eq!(r.doc.as_ref().unwrap().nodes[ls[0]].name, "renamed in kiln", "Kiln's name stays");
    let fit = ls[0];
    {
        let d = r.doc.as_mut().unwrap();
        d.bones.push(Bone {
            id: 7,
            name: "b".into(),
            parent: None,
            x: 0.0,
            y: 0.0,
            rot: 0.0,
            sx: 1.0,
            sy: 1.0,
            len: 100.0,
            phys: Default::default(),
        });
        let m = d.layer(fit).unwrap().mesh.clone();
        d.set_contour(&gpu, fit, m.detail, m.density, m.margin).expect("contour");
        d.auto_bind(fit, &[7], 2.0);
        let n = d.rest_local(fit).len();
        let mut an = Anim::new(9, "a");
        an.nodes.entry(fit).or_default().ffd = vec![VKey { t: 0.5, v: vec![3.0; n * 2], e: Ease::Linear }];
        d.anims.push(an);
    }
    touch(&f, &b);
    wait(&mut r);
    println!("after B: {} layers", n_layers(&r));
    {
        let d = r.doc.as_ref().unwrap();
        let l = d.layer(fit).unwrap();
        let n = d.rest_local(fit).len();
        assert!(l.mesh.is_contour(), "still a fitted mesh");
        let bd = l.bind.as_ref().expect("still skinned");
        assert_eq!(bd.wt.len(), n * 4);
        assert!(bd.bones == vec![7]);
        let k = &d.anims.iter().find(|a| a.id == 9).unwrap().nodes[&fit].ffd[0];
        assert_eq!(k.v.len(), n * 2, "deform key follows the new points");
        assert!(k.v.iter().all(|x| (x - 3.0).abs() < 1e-3), "and keeps its values");
        let (pw, ph) = (l.pick.w as usize, l.pick.h as usize);
        let v = d.rest_local(fit);
        let t = l.tris();
        let (x0, y1) = (-l.pivot[0] * l.w as f32, (1.0 - l.pivot[1]) * l.h as f32);
        let mut miss = 0;
        let mut seen = 0;
        for y in 0..ph {
            for x in 0..pw {
                if l.pick.a[y * pw + x] < 200 {
                    continue;
                }
                seen += 1;
                let q = [x0 + (x as f32 + 0.5) * 8.0, y1 - (y as f32 + 0.5) * 8.0];
                if !t.chunks_exact(3).any(|tr| {
                    let (a, b, c) = (v[tr[0] as usize], v[tr[1] as usize], v[tr[2] as usize]);
                    let s = |p: V2, q: V2, r: V2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
                    let (d1, d2, d3) = (s(a, b, q), s(b, c, q), s(c, a, q));
                    !((d1 < -1e-3 || d2 < -1e-3 || d3 < -1e-3) && (d1 > 1e-3 || d2 > 1e-3 || d3 > 1e-3))
                }) {
                    miss += 1;
                }
            }
        }
        println!("fitted mesh covers {}/{} solid cells", seen - miss, seen);
        assert!(miss * 50 <= seen, "the refitted mesh must cover the new picture");
    }
    {
        let d = r.doc.as_mut().unwrap();
        d.ext.source = None;
        d.ext.src_keys.clear();
    }
    r.sync_tick(&ctx);
    let before = n_layers(&r);
    r.link_source_file(f.clone());
    wait(&mut r);
    assert_eq!(n_layers(&r), before, "linking adds no layers");
}
