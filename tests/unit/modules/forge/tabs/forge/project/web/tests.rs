use super::*;
fn opts() -> WebOpts {
    WebOpts {
        title: "Moth <Garden>".into(),
        width: 1280,
        height: 720,
        links: vec![
            Link { label: "Discord".into(), url: "discord.gg/x".into() },
            Link { label: "Bad".into(), url: "javascript:alert(1)".into() },
        ],
        features: vec!["Cute".into()],
        screenshots: vec!["res://art/s 1.png".into()],
        description: "A game.\nWith <b>tags</b>.".into(),
        ..Default::default()
    }
}
#[test]
fn the_shell_keeps_godots_placeholders_and_fills_ours() {
    for fit in ["contain", "fill", "integer", "fixed", "responsive"] {
        let mut o = opts();
        o.fit = fit.into();
        let s = shell(&o);
        for need in ["$GODOT_URL", "$GODOT_CONFIG", "$GODOT_THREADS_ENABLED", "$GODOT_HEAD_INCLUDE"] {
            assert!(s.contains(need), "{fit} {need}");
        }
        assert!(!s.contains("{{"), "{fit} left a marker");
        assert!(s.contains(&format!("\"fit\":\"{fit}\"")));
        assert!(s.contains("Moth &lt;Garden&gt;"));
    }
}
#[test]
fn the_shell_takes_over_the_canvas_size() {
    let s = shell(&opts());
    assert!(s.contains("GODOT_CONFIG['canvasResizePolicy'] = 0"));
    assert!(s.contains("function layout()") && s.contains("fullscreenchange") && s.contains("requestFullscreen"));
}
#[test]
fn gate_and_orientation_options_reach_the_page() {
    let mut o = opts();
    o.gate = true;
    o.orientation = "portrait".into();
    let s = shell(&o);
    assert!(s.contains("\"gate\":true") && s.contains("\"orientation\":\"portrait\"") && s.contains("portrait mode"));
    o.template = "landing".into();
    assert!(shell(&o).contains("\"gate\":false"));
}
#[test]
fn backgrounds_come_out_as_css() {
    let mut o = opts();
    o.bg_mode = "gradient".into();
    assert!(shell(&o).contains("linear-gradient"));
    o.bg_mode = "image".into();
    o.bg_image = "res://art/bg 1.png".into();
    assert!(shell(&o).contains("media/bg_1.png"));
    o.bg = "not a colour".into();
    assert!(shell(&o).contains("--bg:#0d0f12"));
}
#[test]
fn the_site_is_safe_and_complete() {
    let mut o = opts();
    o.template = "landing".into();
    let s = site_index(&o, Some(41.7));
    assert!(!s.contains("{{"));
    assert!(
        s.contains("Moth &lt;Garden&gt;")
            && s.contains("https://discord.gg/x")
            && s.contains("https://javascript:alert(1)")
            && !s.contains("href=\"javascript:")
    );
    assert!(
        s.contains("media/s_1.png") && s.contains("Downloads about 42 MB") && s.contains("src = 'play.html'")
            || s.contains("frame.src = 'play.html'")
    );
    assert!(s.contains("A game.\nWith &lt;b&gt;tags&lt;/b&gt;."));
    o.template = "framed".into();
    let f = site_index(&o, None);
    assert!(!f.contains("Screenshots") && !f.contains("id=\"about\"") && f.contains("min-height:calc(100vh - 90px)"));
}
#[test]
fn host_files_follow_the_threads_choice() {
    let mut o = opts();
    o.hosts = vec!["netlify".into(), "github".into(), "apache".into(), "nginx".into(), "vercel".into()];
    let names: Vec<String> = host_files(&o).into_iter().map(|f| f.0).collect();
    for n in ["_headers", ".nojekyll", ".htaccess", "nginx.conf.example", "vercel.json"] {
        assert!(names.contains(&n.to_string()), "{n}");
    }
    assert!(!host_files(&o).iter().any(|f| f.1.contains("Cross-Origin-Opener-Policy")));
    o.threads = true;
    assert!(host_files(&o).iter().filter(|f| f.1.contains("Cross-Origin-Opener-Policy")).count() == 4);
    let v = host_files(&o).into_iter().find(|f| f.0 == "vercel.json").unwrap().1;
    assert!(serde_json::from_str::<serde_json::Value>(&v).is_ok(), "{v}");
    o.threads = false;
    let v2 = host_files(&o).into_iter().find(|f| f.0 == "vercel.json").unwrap().1;
    assert!(serde_json::from_str::<serde_json::Value>(&v2).is_ok(), "{v2}");
}
#[test]
fn presets_get_the_web_options_only_for_web() {
    let t = "[preset.0]\n\nname=\"Linux\"\nplatform=\"Linux\"\n\n[preset.0.options]\n\nx=1\n\n[preset.1]\n\nname=\"Web\"\nplatform=\"Web\"\n\n[preset.1.options]\n\nhtml/custom_html_shell=\"\"\nvariant/thread_support=true\n";
    let n = set_web_options(t, &option_values(&opts(), true));
    assert!(
        n.contains("html/custom_html_shell=\"res://kiln/web/shell.html\"")
            && n.contains("html/canvas_resize_policy=0")
            && n.contains("variant/thread_support=false")
    );
    assert_eq!(n.matches("variant/thread_support").count(), 1);
    assert!(n.contains("x=1") && !n.contains("[preset.0.options]\n\nhtml"));
    assert_eq!(set_web_options(&n, &option_values(&opts(), true)), n);
}
#[test]
fn intents_pick_sensible_settings() {
    let mut o = opts();
    apply_intent(&mut o, "itch");
    assert!(o.zip && o.template == "game" && o.fit == "fill" && o.hosts == vec!["itch".to_string()] && !o.threads);
    apply_intent(&mut o, "landing");
    assert!(!o.zip && o.template == "landing" && !o.hosts.contains(&"itch".to_string()));
    apply_intent(&mut o, "game");
    assert_eq!(o.fit, "contain");
}
#[test]
fn project_defaults_come_from_project_godot_and_settings_persist() {
    let d = std::env::temp_dir().join(format!("kiln-web-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"Moth\"\n[display]\nwindow/size/viewport_width=480\nwindow/size/viewport_height=270\nwindow/handheld/orientation=1\n").unwrap();
    let mut o = load(&d);
    assert_eq!((o.title.as_str(), o.width, o.height, o.orientation.as_str()), ("Moth", 480, 270, "portrait"));
    o.accent = "#00ff00".into();
    save(&d, &o).unwrap();
    assert_eq!(load(&d).accent, "#00ff00");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn finish_builds_the_site_hosting_files_and_zip() {
    let d = std::env::temp_dir().join(format!("kiln-webfin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let out = d.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::create_dir_all(d.join("proj/art")).unwrap();
    std::fs::write(out.join("index.html"), "game").unwrap();
    std::fs::write(out.join("index.js"), "x".repeat(2000)).unwrap();
    std::fs::write(d.join("proj/art/s 1.png"), "png").unwrap();
    let mut o = opts();
    o.template = "landing".into();
    o.hosts = vec!["netlify".into()];
    o.zip = true;
    save(&d.join("proj"), &o).unwrap();
    let notes = finish(&d.join("proj"), &out, &|_| {}).unwrap();
    assert!(
        out.join("play.html").is_file()
            && std::fs::read_to_string(out.join("index.html")).unwrap().contains("play.html")
            && out.join("media/s_1.png").is_file()
            && out.join("_headers").is_file()
            && out.join("README-deploy.txt").is_file()
    );
    let zip = d.join("moth--garden--web.zip");
    assert!(zip.is_file() || notes.iter().any(|n| n.starts_with("zip:")), "{notes:?}");
    let z = zip::ZipArchive::new(std::fs::File::open(notes.iter().find_map(|n| n.strip_prefix("zip:")).unwrap()).unwrap()).unwrap();
    let names: Vec<String> = z.file_names().filter_map(|n| n.ok().map(|c| c.to_string())).collect();
    assert!(names.iter().any(|n| n == "index.html") && names.iter().any(|n| n == "media/s_1.png"), "{names:?}");
    let _ = std::fs::remove_dir_all(&d);
}
fn real_project(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-webreal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("scenes")).unwrap();
    std::fs::create_dir_all(d.join("art")).unwrap();
    std::fs::write(d.join("project.godot"), "config_version=5\n\n[application]\nconfig/name=\"Probe\"\nrun/main_scene=\"res://scenes/main.tscn\"\n\n[display]\nwindow/size/viewport_width=640\nwindow/size/viewport_height=360\n").unwrap();
    std::fs::write(d.join("scenes/main.tscn"), "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n").unwrap();
    let mut img = image::RgbaImage::new(64, 36);
    for p in img.pixels_mut() {
        *p = image::Rgba([200, 120, 40, 255]);
    }
    img.save(d.join("art/shot.png")).unwrap();
    d
}
#[test]
// Not e2e_*: it also needs the web export templates, which the engine test run does not download.
#[ignore = "needs the patched engine (KILN_GODOT) and Kiln's web export templates"]
fn web_export_makes_a_page_a_site_and_a_zip() {
    let game = real_project("game");
    let mut o = load(&game);
    o.template = "game".into();
    o.title = "Probe game".into();
    o.gate = true;
    save(&game, &o).unwrap();
    let out = build_web(&game, &|l| eprintln!("{l}")).unwrap();
    for f in ["index.html", "index.js", "index.wasm", "index.pck", "README-deploy.txt"] {
        assert!(out.join(f).is_file(), "missing {f}");
    }
    let html = std::fs::read_to_string(out.join("index.html")).unwrap();
    assert!(!html.contains("$GODOT_"), "placeholders left");
    assert!(
        html.contains("const KILN = {") && html.contains("\"gate\":true") && html.contains("canvasResizePolicy"),
        "{}",
        &html[..400.min(html.len())]
    );
    assert!(std::fs::read_to_string(game.join("export_presets.cfg")).unwrap().contains("res://kiln/web/shell.html"));
    let pck = std::fs::read(out.join("index.pck")).unwrap();
    assert!(
        !pck.windows(14).any(|w| w == b"web_export.jso") && !pck.windows(10).any(|w| w == b"shell.html"),
        "editor files leaked into the pack"
    );
    let site = real_project("site");
    let mut o = load(&site);
    apply_intent(&mut o, "landing");
    o.title = "Probe site".into();
    o.tagline = "A tiny test".into();
    o.description = "About the game.".into();
    o.features = vec!["One".into(), "Two".into()];
    o.screenshots = vec!["res://art/shot.png".into()];
    o.links = vec![Link { label: "Itch".into(), url: "https://example.itch.io/probe".into() }];
    o.hosts = vec!["netlify".into()];
    o.zip = true;
    save(&site, &o).unwrap();
    let out2 = build_web(&site, &|l| eprintln!("{l}")).unwrap();
    for f in ["index.html", "play.html", "index.wasm", "_headers", "media/shot.png"] {
        assert!(out2.join(f).is_file(), "missing {f}");
    }
    assert!(
        std::fs::read_to_string(out2.join("index.html")).unwrap().contains("Probe site")
            && !std::fs::read_to_string(out2.join("play.html")).unwrap().contains("$GODOT_")
    );
    assert!(out2.parent().unwrap().join("probe-site-web.zip").is_file());
    if let Ok(keep) = std::env::var("KILN_WEB_OUT") {
        let k = PathBuf::from(keep);
        let _ = std::fs::remove_dir_all(&k);
        for (n, src) in [("game", &out), ("site", &out2)] {
            let dst = k.join(n);
            std::fs::create_dir_all(&dst).unwrap();
            for e in std::fs::read_dir(src).unwrap().flatten() {
                let p = e.path();
                if p.is_file() {
                    std::fs::copy(&p, dst.join(e.file_name())).unwrap();
                }
            }
            if src.join("media").is_dir() {
                std::fs::create_dir_all(dst.join("media")).unwrap();
                for e in std::fs::read_dir(src.join("media")).unwrap().flatten() {
                    std::fs::copy(e.path(), dst.join("media").join(e.file_name())).unwrap();
                }
            }
        }
    }
}
#[test]
fn the_preview_server_sends_the_right_types_and_headers() {
    use std::io::{Read, Write};
    let d = std::env::temp_dir().join(format!("kiln-webserve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("index.html"), "hi").unwrap();
    std::fs::write(d.join("a.wasm"), [0u8, 97, 115, 109]).unwrap();
    let s = serve(d.clone(), true).unwrap();
    let get = |path: &str| {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        c.write_all(format!("GET {path} HTTP/1.0\r\n\r\n").as_bytes()).unwrap();
        let mut r = Vec::new();
        c.read_to_end(&mut r).unwrap();
        String::from_utf8_lossy(&r).to_lowercase()
    };
    let root = get("/");
    assert!(
        root.contains("200")
            && root.contains("text/html")
            && root.contains("cross-origin-opener-policy: same-origin")
            && root.ends_with("hi"),
        "{root}"
    );
    assert!(get("/a.wasm").contains("application/wasm"));
    assert!(get("/../secret").contains("404"));
    assert!(get("/nope").contains("404"));
    s.stop();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn site_exports_get_a_versioned_service_worker_and_compressed_copies() {
    let d = std::env::temp_dir().join(format!("kiln-webx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("index.html"), "<html><head></head><body>hi</body></html>").unwrap();
    std::fs::write(d.join("play.wasm"), vec![7u8; 5000]).unwrap();
    let o = WebOpts { title: "Quest".into(), template: "landing".into(), pwa: true, ..Default::default() };
    let (sw, manifest) = site_pwa(&o, &d);
    let v = cache_version(&d);
    assert!(sw.contains(&format!("kiln-{v}")) && sw.contains("'./play.wasm'"));
    assert!(manifest.contains("\"name\":\"Quest\""));
    let tagged = with_pwa_tags("<html><head></head></html>", &v);
    assert!(tagged.contains("manifest.webmanifest") && tagged.contains(&format!("sw.js?v={v}")));
    assert_eq!(precompress(&d).unwrap(), 1);
    assert!(d.join("play.wasm.gz").is_file() && d.join("play.wasm.br").is_file());
    std::fs::write(d.join("play.wasm"), vec![8u8; 5001]).unwrap();
    assert_ne!(cache_version(&d), v);
    assert!(fallback_head(&o).contains("webgl2"));
    let _ = std::fs::remove_dir_all(&d);
}
