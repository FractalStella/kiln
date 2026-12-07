#[test]
#[ignore]
fn dump_godot_exports() {
    use crate::tabs::build::{emesh::make_box, glb, model::*};
    use crate::tabs::shaders::{ShaderDef, generate_godot_shader, publish_shaders};
    use crate::texgen::anim;
    use glam::Vec3;
    let Ok(dir) = crate::dev_env("KILN_GODOT_DUMP") else { return };
    let root = std::path::PathBuf::from(dir);
    let put = |rel: &str, b: &[u8]| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    };
    let mut shared = super::Shared::default();
    let px: Vec<u8> = [200u8, 120, 60, 255].repeat(16);
    let (t_plain, t_anim, t_book) = (
        shared.add_texture("Bricks", 4, 4, px.clone()),
        shared.add_texture("Water Flow", 4, 4, px.clone()),
        shared.add_texture("Book", 4, 4, px.clone()),
    );
    anim::store_set(t_anim, anim::build_quick(&anim::QuickOpts { kind: "scroll".into(), ..Default::default() }));
    let mut q = anim::QuickOpts { kind: "flipbook".into(), ..Default::default() };
    q.cols = 2;
    q.rows = 2;
    anim::store_set(t_book, anim::build_quick(&q));
    let defs: Vec<ShaderDef> = crate::tabs::shaders::PRESETS
        .iter()
        .map(|(k, _)| {
            let mut d = ShaderDef::new(k, k);
            d.id = format!("id_{k}");
            d
        })
        .collect();
    publish_shaders(&defs);
    let mut s = BuildScene::default();
    s.name = "lobby".into();
    let (mp, ma, mb, ms) = (
        s.new_material("Bricks", Some(t_plain)),
        s.new_material("Water", Some(t_anim)),
        s.new_material("Book", Some(t_book)),
        s.new_material("Lava", Some(t_plain)),
    );
    s.mat_mut(ms).unwrap().shader_id = Some("id_lava".into());
    let add = |s: &mut BuildScene, name: &str, m: MatId, c: Collision| {
        let mut me = make_box(1.0, 1.0, 1.0);
        for f in me.faces.iter_mut() {
            f.m = Some(m);
        }
        let id = s.add_mesh_object(name, me);
        s.obj_mut(id).unwrap().collision = c;
        id
    };
    add(&mut s, "Wall", mp, Collision::Trimesh);
    add(&mut s, "Anim Cube", ma, Collision::None);
    add(&mut s, "Book Cube", mb, Collision::Convex);
    add(&mut s, "Hidden Block", mp, Collision::ColOnly);
    add(&mut s, "Hidden Hull", mp, Collision::ConvColOnly);
    let par = add(&mut s, "Parent", mp, Collision::None);
    let kid = add(&mut s, "Kid", ms, Collision::None);
    s.obj_mut(kid).unwrap().parent = Some(par);
    let mix = add(&mut s, "Mixed", mp, Collision::None);
    {
        let o = s.obj_mut(mix).unwrap();
        let m = o.mesh_mut();
        m.faces[0].m = Some(ma);
        m.faces[1].m = Some(ms);
    }
    for (n, e, b) in [("Fog Box", false, false), ("Fog Ball", true, false), ("Fog Wall", false, true)] {
        let id = add(&mut s, n, mp, Collision::None);
        s.obj_mut(id).unwrap().fog =
            Some(FogVol { ellipsoid: e, blocks: b, emission: [0.1, 0.0, 0.0], height_falloff: 0.5, ..Default::default() });
    }
    {
        let id = add(&mut s, "Fog Cone", mp, Collision::None);
        s.obj_mut(id).unwrap().fog = Some(FogVol { shape: 3, ..Default::default() });
        let id = add(&mut s, "Fog Cylinder", mp, Collision::None);
        s.obj_mut(id).unwrap().fog = Some(FogVol { shape: 2, ..Default::default() });
    }
    {
        let f = &mut s.env.fog;
        f.on = true;
        f.strength = 0.8;
        f.curve = 2.0;
        f.light_energy = 1.5;
        f.sun_scatter = 0.3;
        f.aerial = 0.2;
        f.sky_affect = 0.7;
        f.height = 1.0;
        f.height_density = 0.1;
        let v = &mut s.env.vol;
        v.on = true;
        v.density = 0.07;
        v.anisotropy = 0.4;
        v.length = 80.0;
        v.emission = [0.1, 0.1, 0.0];
        v.temporal = false;
    }
    let cut = add(&mut s, "Uncut Hole", mp, Collision::None);
    s.obj_mut(cut).unwrap().cutter = true;
    let snd = crate::sfx::bank().add_pcm("door", &crate::sfx::Pcm { data: vec![0.1; 44100], rate: 44100.0 });
    let wall = s.objects[0].id;
    let mut a = crate::tabs::animate::clip::Anim::new(1, "Open");
    let mut tr = crate::tabs::animate::clip::Track::default();
    tr.pos = vec![
        crate::tabs::animate::clip::Key { t: 0.0, v: [0.0; 3], e: Default::default(), b: None },
        crate::tabs::animate::clip::Key { t: 2.0, v: [1.0, 0.0, 0.0], e: Default::default(), b: None },
    ];
    a.tracks.insert(wall, tr);
    a.sfx.push(crate::sfx::SfxEvent { id: 1, t: 0.5, sound: snd, vol: 1.0, pitch: 0.0, rand: 0.0 });
    s.anims.push(a);
    use crate::godot_props::{T, key, table::GODOT};
    let mut seen_names = serde_json::Map::new();
    let bump = |p: &crate::godot_props::P| -> Option<[f32; 4]> {
        let mut v = p.def;
        match p.ty {
            T::Float => v[0] += if v[0] >= 0.5 { -0.125 } else { 0.125 },
            T::Int => v[0] += 1.0,
            T::Bool => v[0] = if v[0] > 0.5 { 0.0 } else { 1.0 },
            T::Enum => {
                let o = p.labels.iter().find(|l| l.1 as f32 != p.def[0])?;
                v[0] = o.1 as f32;
            }
            T::Color => v[0] = if v[0] > 0.5 { v[0] - 0.25 } else { v[0] + 0.25 },
            T::Vec3 => v[0] += 0.125,
        }
        Some(v)
    };
    let fill = |classes: &[&str], o: &mut crate::godot_props::Opts, seen: &mut serde_json::Map<String, serde_json::Value>, tag: &str| {
        let mut l = vec![];
        for p in GODOT.iter().filter(|p| classes.contains(&p.class)) {
            if let Some(v) = bump(p) {
                o.insert(key(p), v);
                l.push(serde_json::json!(p.name));
            }
        }
        seen.insert(tag.to_string(), serde_json::json!(l));
    };
    let mut ex = crate::godot_props::Opts::new();
    fill(&["Environment"], &mut ex, &mut seen_names, "env");
    fill(&["ProceduralSkyMaterial"], &mut ex, &mut seen_names, "sky");
    fill(&["CameraAttributesPractical"], &mut ex, &mut seen_names, "cam_attr");
    fill(&["Light3D", "DirectionalLight3D"], &mut ex, &mut seen_names, "sun");
    let mut lobby_all = s.clone();
    lobby_all.name = "allset".into();
    lobby_all.env.extra = ex;
    {
        let mut pl = crate::godot_props::Opts::new();
        fill(&["BaseMaterial3D"], &mut pl, &mut seen_names, "mat");
        pl.insert("BaseMaterial3D.stencil_mode".into(), [3.0, 0.0, 0.0, 0.0]);
        pl.remove("BaseMaterial3D.proximity_fade_enabled");
        pl.remove("BaseMaterial3D.emission_intensity");
        pl.remove("BaseMaterial3D.proximity_fade_distance");
        lobby_all.mat_mut(mp).unwrap().engine = pl;
        let mut go = crate::godot_props::Opts::new();
        fill(&["GeometryInstance3D"], &mut go, &mut seen_names, "mesh");
        lobby_all.objects[0].engine = go;
    }
    {
        let mut sel = crate::tabs::build::sel::Sel::default();
        let pl = crate::tabs::build::ops::Place { x: 0.0, y: 2.0, z: 0.0, rot_y: 0.0, snap: false };
        let l = crate::tabs::build::ops::add_entity(&mut lobby_all, &mut sel, "omni", &pl);
        let mut lo = crate::godot_props::Opts::new();
        fill(&["Light3D", "OmniLight3D"], &mut lo, &mut seen_names, "omni");
        lobby_all.obj_mut(l).unwrap().engine = lo;
        lobby_all.obj_mut(l).unwrap().name = "TheLamp".into();
        let c = crate::tabs::build::ops::add_camera(&mut lobby_all, &mut sel, Vec3::new(1.0, 1.0, 1.0), Vec3::ZERO);
        let mut co = crate::godot_props::Opts::new();
        fill(&["Camera3D"], &mut co, &mut seen_names, "camera");
        lobby_all.obj_mut(c).unwrap().engine = co;
        lobby_all.obj_mut(c).unwrap().name = "TheCam".into();
        lobby_all.reindex();
    }
    {
        let id = lobby_all.objects.iter().find(|o| o.name == "Fog Box").unwrap().id;
        lobby_all.obj_mut(id).unwrap().fog.as_mut().unwrap().noise = 0.05;
    }
    for (n, f) in glb::godot_bundle(&lobby_all, &shared, "res://levels/allset").unwrap() {
        put(&format!("levels/allset/{n}"), &f);
    }
    let mut phys = crate::godot_props::Opts::new();
    fill(&["PhysicalSkyMaterial"], &mut phys, &mut seen_names, "phys");
    put("levels/phys_env.tres", glb::env_tres(&Env { sky_physical: true, extra: phys, ..Env::default() }).as_bytes());
    {
        use crate::godot_props::{LINKS, LK, link_key};
        let (tx, mut names) = (t_plain.to_string(), serde_json::Map::new());
        put("levels/comp.tres", b"[gd_resource type=\"Compositor\" format=3]\n\n[resource]\n");
        put("levels/next.tres", b"[gd_resource type=\"StandardMaterial3D\" format=3]\n\n[resource]\n");
        put("levels/env_only.tres", b"[gd_resource type=\"Environment\" format=3]\n\n[resource]\n");
        put("levels/attr.tres", b"[gd_resource type=\"CameraAttributesPractical\" format=3]\n\n[resource]\n");
        let val = |l: &crate::godot_props::L| -> String {
            match l.kind {
                LK::Tex => tx.clone(),
                LK::Path("Compositor") => "res://levels/comp.tres".into(),
                LK::Path("Material") => "res://levels/next.tres".into(),
                LK::Path("Environment") => "res://levels/env_only.tres".into(),
                LK::Path("CameraAttributes") => "res://levels/attr.tres".into(),
                LK::Path(_) => String::new(),
                LK::Literal(v) => v.replace("0, 0, 0, 1, 1, 1", "1, 2, 3, 4, 5, 6").replace("Vector2(0, 0)", "Vector2(0.5, 0.25)"),
            }
        };
        let mut fl = |classes: &[&str], tag: &str, o: &mut crate::godot_props::Links| {
            let mut l = vec![];
            for x in LINKS.iter().filter(|x| classes.contains(&x.class)) {
                let v = val(x);
                if !v.is_empty() {
                    o.insert(link_key(x), v);
                    l.push(serde_json::json!(x.name));
                }
            }
            names.insert(tag.to_string(), serde_json::json!(l));
        };
        let mut e = crate::godot_props::Links::new();
        fl(&["Environment"], "env", &mut e);
        fl(&["ProceduralSkyMaterial"], "sky", &mut e);
        fl(&["Light3D"], "sun", &mut e);
        fl(&["WorldEnvironment"], "we", &mut e);
        lobby_all.env.links = e;
        let mut pm = crate::godot_props::Links::new();
        fl(&["BaseMaterial3D"], "mat", &mut pm);
        lobby_all.mat_mut(mp).unwrap().links = pm;
        let mut g = crate::godot_props::Links::new();
        fl(&["GeometryInstance3D"], "mesh", &mut g);
        lobby_all.objects[0].links = g;
        for (tag, nm, cl) in [("omni", "TheLamp", "Light3D"), ("camera", "TheCam", "Camera3D")] {
            let mut o = crate::godot_props::Links::new();
            fl(&[cl], tag, &mut o);
            lobby_all.objects.iter_mut().find(|x| x.name == nm).unwrap().links = o;
        }
        for (n, f) in glb::godot_bundle(&lobby_all, &shared, "res://levels/allset").unwrap() {
            put(&format!("levels/allset/{n}"), &f);
        }
        for (kind, c) in [("phys", "PhysicalSkyMaterial"), ("pano", "PanoramaSkyMaterial")] {
            let mut lk = crate::godot_props::Links::new();
            fl(&[c], &format!("sky_{kind}"), &mut lk);
            let mut en = Env { sky_physical: kind == "phys", sky_panorama: kind == "pano", links: lk, ..Env::default() };
            if kind == "pano" {
                en.extra.insert("PanoramaSkyMaterial.energy_multiplier".into(), [2.0, 0.0, 0.0, 0.0]);
            }
            let mut fx = vec![];
            let t = glb::env_tres_files(&en, &shared, "res://levels/skies", &mut fx);
            for (n, f) in fx {
                put(&format!("levels/skies/{n}"), &f);
            }
            put(&format!("levels/skies/{kind}.tres"), t.as_bytes());
        }
        put("links.json", serde_json::to_string(&names).unwrap().as_bytes());
    }
    put("expected.json", serde_json::to_string(&seen_names).unwrap().as_bytes());
    for (n, f) in glb::godot_bundle(&s, &shared, "res://levels/lobby").unwrap() {
        put(&format!("levels/lobby/{n}"), &f);
    }
    {
        use crate::tabs::animate::clip::{Anim, set_key};
        use crate::tabs::build::modifiers::{ModKind, Modifier};
        let mut r = BuildScene::default();
        r.name = "extras".into();
        let eng = |m: &mut Material| {
            m.engine.insert("BaseMaterial3D.rim_enabled".into(), [1.0, 0.0, 0.0, 0.0]);
        };
        let d1 = r.new_material("Dup", None);
        {
            let m = r.mat_mut(d1).unwrap();
            m.color = [0.0, 0.0, 1.0];
            m.alpha = AlphaMode::Blend;
            eng(m);
        }
        let d2 = r.new_material("Dup", None);
        {
            let m = r.mat_mut(d2).unwrap();
            m.color = [1.0, 0.0, 0.0];
            eng(m);
        }
        let pl = r.new_material("Plain", None);
        let gl = r.new_material("Glow", None);
        {
            let m = r.mat_mut(gl).unwrap();
            m.emissive = [1.0, 0.5, 0.0];
            m.emissive_strength = 4.0;
        }
        let ex = r.new_material("Eng", None);
        eng(r.mat_mut(ex).unwrap());
        let al = r.new_material("AnimCut", Some(t_anim));
        {
            let m = r.mat_mut(al).unwrap();
            m.alpha = AlphaMode::Cutout;
            m.double_sided = true;
        }
        let add = |r: &mut BuildScene, n: &str, m: MatId, c: Collision| {
            let mut me = make_box(1.0, 1.0, 1.0);
            for f in me.faces.iter_mut() {
                f.m = Some(m);
            }
            let id = r.add_mesh_object(n, me);
            r.obj_mut(id).unwrap().collision = c;
            id
        };
        add(&mut r, "Blue", d1, Collision::None);
        add(&mut r, "Red", d2, Collision::None);
        add(&mut r, "Glow", gl, Collision::None);
        add(&mut r, "AnimCut", al, Collision::None);
        let pc = add(&mut r, "Painted", pl, Collision::None);
        for f in r.obj_mut(pc).unwrap().mesh_mut().faces.iter_mut() {
            f.c = Some(vec![[1.0, 0.0, 0.0]; f.v.len()]);
        }
        let rb = r.add_object("RootBone", ObjKind::Bone);
        let arm = r.add_object("Arm", ObjKind::Bone);
        r.obj_mut(arm).unwrap().parent = Some(rb);
        r.obj_mut(arm).unwrap().pos = [0.0, 1.0, 0.0];
        let body = add(&mut r, "Body", ex, Collision::None);
        {
            let o = r.obj_mut(body).unwrap();
            let n = o.mesh.verts.len();
            o.skin = Some(Skin {
                joints: vec![rb, arm],
                ibm: vec![glam::Mat4::IDENTITY.to_cols_array(); 2],
                j: vec![[0, 1, 0, 0]; n],
                w: vec![[0.5, 0.5, 0.0, 0.0]; n],
            });
        }
        for n in ["Sword", "Shield"] {
            let k = add(&mut r, n, ex, Collision::None);
            r.obj_mut(k).unwrap().parent = Some(arm);
        }
        let wall = add(&mut r, "WallCol", pl, Collision::ColOnly);
        let lamp = add(&mut r, "Lamp", ex, Collision::None);
        r.obj_mut(lamp).unwrap().parent = Some(wall);
        let door = add(&mut r, "Door", pl, Collision::Trimesh);
        let knob = add(&mut r, "Knob", ex, Collision::None);
        r.obj_mut(knob).unwrap().parent = Some(door);
        let mi = add(&mut r, "Mirrored", pl, Collision::None);
        {
            let o = r.obj_mut(mi).unwrap();
            let v: Vec<[f32; 3]> = o.mesh.verts.iter().map(|p| [p[0], p[1] * 2.0, p[2]]).collect();
            o.morphs.push(Morph { name: "Blink Left".into(), weight: 0.0, verts: v });
            o.mods.push(Modifier::new(ModKind::new("mirror").unwrap()));
        }
        let mut an = Anim::new(7, "Move");
        for id in [lamp, knob, door, arm] {
            let tr = an.tracks.entry(id).or_default();
            set_key(&mut tr.pos, 0.0, [0.0; 3], None);
            set_key(&mut tr.pos, 1.0, [0.0, 1.0, 0.0], None);
        }
        {
            let mut k = vec![];
            set_key(&mut k, 0.0, [0.0; 3], None);
            set_key(&mut k, 1.0, [1.0, 0.0, 0.0], None);
            an.tracks.entry(mi).or_default().morph.insert("Blink Left".into(), k);
        }
        r.anims.push(an);
        for (n, f) in glb::godot_bundle(&r, &shared, "res://levels/extras").unwrap() {
            put(&format!("levels/extras/{n}"), &f);
        }
    }
    let mut off = s.clone();
    off.export_env = false;
    off.name = "noenv".into();
    for (n, f) in glb::godot_bundle(&off, &shared, "res://levels/noenv").unwrap() {
        put(&format!("levels/noenv/{n}"), &f);
    }
    for d in &defs {
        put(&format!("shaders/preset_{}.gdshader", d.name), generate_godot_shader(d).as_bytes());
    }
    let mut all = ShaderDef::new("everything", "psx_lit");
    for e in ["wave", "wind", "triplanar", "psx_snap", "affine", "uv_anim", "quantize", "emission", "rim", "toon"] {
        all.params.entry(e.to_string()).or_default().insert("on".to_string(), serde_json::json!(true));
    }
    put("shaders/preset_everything.gdshader", generate_godot_shader(&all).as_bytes());
    for (k, _, _) in anim::EFFECTS {
        if let Some(t) =
            anim::build_quick(&anim::QuickOpts { kind: k.to_string(), ..Default::default() }).and_then(|g| g.godot_shader("check"))
        {
            put(&format!("shaders/anim_{k}.gdshader"), t.as_bytes());
        }
    }
    use crate::screenfx::{
        lang,
        lib::TEMPLATES,
        stack::{FxItem, FxStack},
    };
    for t in TEMPLATES {
        let it = FxItem::new(1, t.id);
        put(&format!("fx/{}.gdshader", t.id), lang::godot_shader(t, &it, "check").as_bytes());
        put(&format!("fx/pass_{}.gdshader", t.id), lang::godot_pass(t, &it, "check").as_bytes());
    }
    put("fx/group_normal.gdshader", lang::godot_group_pass(0.6, 0, false, None, "check").as_bytes());
    put("fx/group_masked.gdshader", lang::godot_group_pass(1.0, 3, true, Some(1), "check").as_bytes());
    let mut st = FxStack::new("Stack");
    for (i, t) in TEMPLATES.iter().take(3).enumerate() {
        st.items.push(FxItem::new(i as u32 + 1, t.id));
    }
    for (n, f) in crate::screenfx::godot_files(&st, "fxstack") {
        put(&format!("fxstack/{n}"), &f);
    }
    let lobby = glb::godot_bundle(&s, &shared, "res://rig").unwrap().into_iter().find(|f| f.0.ends_with(".glb")).unwrap().1;
    put("rig/m.glb", &lobby);
    put("rig/kiln_fx.gd", crate::export::KILN_FX_SCRIPT.as_bytes());
    for (n, f) in glb::godot_bundle(&s, &shared, "res://rig").unwrap() {
        if n.contains("_sfx/") {
            put(&format!("rig/{n}"), &f);
        }
    }
    put("rig/m.tscn", crate::export::godot_scene("m.glb", "res://rig", true).as_bytes());
    put("sheet/walk.png", &crate::tabs::library::export::png_bytes(4, 4, &px));
    put("sheet/walk.tres", crate::export::sprite_frames_tres("walk", 2, 2, 2, 2, 12.0, true).as_bytes());
    put("sheet/walk_film.tres", crate::export::sprite_frames_tres("walk", 2, 2, 2, 2, 23.976, false).as_bytes());
    if let Some(g) = crate::gpu::blend_test::test_gpu() {
        let doc = crate::export::deform_godot::rig_fixture(&g);
        let (_, b, note) = crate::export::glb(&g, &doc, 100.0, true).unwrap();
        eprintln!("rig2d: {note}");
        put("rig2d/r.glb", &b);
        put("rig2d/kiln_rig_import.gd", crate::export::RIG_IMPORT_SCRIPT.as_bytes());
        put("rig2d/r.glb.import", crate::export::rig_import_file(None, "res://rig2d/kiln_rig_import.gd").unwrap().as_bytes());
    }
    let md = s.mat(mp).unwrap().clone();
    put("library/textures/b.png", &crate::tabs::library::export::png_bytes(4, 4, &px));
    put(
        "library/shaders/b.gdshader",
        anim::build_quick(&anim::QuickOpts { kind: "scroll".into(), ..Default::default() }).unwrap().godot_shader("b").unwrap().as_bytes(),
    );
    put(
        "library/materials/plain.tres",
        crate::tabs::library::export::material_tres(&md, "res://library", Some("textures/b.png"), None).as_bytes(),
    );
    put(
        "library/materials/anim.tres",
        crate::tabs::library::export::material_tres(&md, "res://library", Some("textures/b.png"), Some(("shaders/b.gdshader", 2, 2)))
            .as_bytes(),
    );
    let mut d = crate::tabs::dialogue::model::Dialogue::default();
    let mut nid = 0;
    crate::tabs::dialogue::model::make_sample(&mut d, &mut |_, _| {
        nid += 1;
        nid
    });
    for (n, f) in crate::tabs::dialogue::addon::build_files(&d, "story", &|_| None) {
        put(&n, &f);
    }
    {
        use crate::tabs::dialogue::model::*;
        let mut g = Graph { id: "g1".into(), name: "Mix".into(), start: "s".into(), nodes: vec![], groups: vec![] };
        let mut st = Node::new(Ty::Start, 0.0, 0.0);
        st.id = "s".into();
        st.next = "a".into();
        let mut a = Node::new(Ty::Set, 0.0, 0.0);
        a.id = "a".into();
        a.variable = "who".into();
        a.op = "+=".into();
        a.value = "gold".into();
        a.next = "l".into();
        let mut l = Node::new(Ty::Line, 0.0, 0.0);
        l.id = "l".into();
        l.text = "Hi {who}".into();
        g.nodes = vec![st, a, l];
        let mix = Dialogue {
            graphs: vec![g],
            variables: vec![
                Var { name: "gold".into(), ty: "int".into(), default: "3".into() },
                Var { name: "who".into(), ty: "string".into(), default: "Bob".into() },
            ],
            ..Default::default()
        };
        for (n, f) in crate::tabs::dialogue::addon::build_files(&mix, "mix", &|_| None) {
            if n.starts_with("dialogue/") {
                put(&n, &f);
            }
        }
    }
    {
        use crate::tabs::dialogue::expr::{V, Vars, check_typed};
        let vars = Vars(vec![
            ("gold".into(), V::Int(10)),
            ("flag".into(), V::Bool(true)),
            ("name".into(), V::Str("Bob".into())),
            ("x".into(), V::Float(1.5)),
        ]);
        let cases: Vec<serde_json::Value> = [
            "'x' + gold",
            "name + 1",
            "flag == 1",
            "flag > 0",
            "1 + flag",
            "name == 1",
            "-flag",
            "gold % 2.0",
            "len(name)",
            "abs(flag)",
            "true or name + 1",
            "flag == true",
            "true < false",
            "gold == 10.0",
            "name + '!'",
            "str(x) + name",
            "int(flag) + 1",
            "not name",
            "gold >= 5 and not flag",
            "max(gold, 20)",
            "clamp(gold, 0, 5)",
            "7 / 2",
            "7 % 4",
        ]
        .iter()
        .map(|e| serde_json::json!({"expr": e, "ok": check_typed(e, &vars).is_empty()}))
        .collect();
        put(
            "dialogue/expr_cases.json",
            serde_json::json!({"vars": {"gold": 10, "flag": true, "name": "Bob", "x": 1.5}, "cases": cases}).to_string().as_bytes(),
        );
    }
    let fx = crate::tabs::particles::sample_effect();
    put("kfire.tscn", crate::tabs::particles::godot_scene(&fx, "kfire").as_bytes());
    for i in 0..2 {
        put(&format!("kfire_{i}.png"), &crate::tabs::library::export::png_bytes(4, 4, &px));
    }
    for (n, f) in crate::tabs::tiles::godot_sample_files("kmap") {
        put(&n, &f);
    }
    put("audio/loop.wav", &crate::tabs::music::export::encode_wav(&[vec![0.25; 200], vec![-0.25; 200]], 44100, Some((10, 149)), 16));
}
