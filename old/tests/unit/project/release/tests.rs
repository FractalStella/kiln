use super::*;

fn built_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("kiln-{name}-{}", std::process::id())).join("linux");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_build_counts_while_its_folder_is_there() {
    let folder = built_folder("last-build");
    let preset = |name: &str| Preset { name: name.into(), platform: "Linux".into() };
    let mut pc = accounts::ProjCfg::default();
    assert_eq!(last_build(&pc, &preset("Linux")), None);
    pc.last_build.insert(slug("Linux"), folder.to_string_lossy().into_owned());
    assert_eq!(last_build(&pc, &preset("Linux")), Some(folder.clone()));
    assert_eq!(last_build(&pc, &preset("Windows")), None, "the build of another preset");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    assert_eq!(last_build(&pc, &preset("Linux")), None);
}

#[test]
fn steam_gets_the_two_files_of_its_guide() {
    let folder = built_folder("steam-files");
    let script = steam_files(" 480 ", &[(folder.clone(), "481".into())], "1.2 \"gold\"").unwrap();
    let steam = folder.parent().unwrap().join("steam");
    assert_eq!(script, steam.join("app_build_480_481.vdf"));
    let app = std::fs::read_to_string(&script).unwrap();
    assert!(
        app.starts_with("\"AppBuild\"\n{") && app.contains("\"AppID\" \"480\"") && app.contains("\"481\" \"depot_build_481.vdf\""),
        "{app}"
    );
    assert!(app.contains("\"Desc\" \"1.2 'gold'\""), "{app}");
    let depot = std::fs::read_to_string(steam.join("depot_build_481.vdf")).unwrap();
    let content = format!("\"ContentRoot\" \"{}\"", folder.to_string_lossy().replace('\\', "/"));
    assert!(depot.starts_with("\"DepotBuild\"\n{") && depot.contains("\"DepotID\" \"481\"") && depot.contains(&content), "{depot}");
    for (app, depot) in [("", "481"), ("480", ""), ("480", "../481"), ("my game", "481")] {
        assert!(steam_files(app, &[(folder.clone(), depot.into())], "1").is_err(), "{app} {depot}");
    }
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn one_steam_upload_sends_every_preset_with_a_depot_id() {
    let linux = built_folder("steam-together");
    let windows = linux.with_file_name("windows");
    let presets = ["Linux", "Windows", "Web"].map(|name| Preset { name: name.into(), platform: name.into() });
    let mut pc = accounts::ProjCfg { steam_app: "480".into(), ..Default::default() };
    assert!(steam_builds(&pc, &presets).is_err(), "no depot id");
    pc.steam_depots = [("linux".to_string(), "481".to_string()), ("windows".to_string(), " 482".to_string())].into();
    pc.last_build =
        [&linux, &windows].map(|f| (f.file_name().unwrap().to_string_lossy().into_owned(), f.to_string_lossy().into_owned())).into();
    let missing = steam_builds(&pc, &presets).unwrap_err().to_string();
    assert!(missing.contains("Build Windows first"), "{missing}");
    std::fs::create_dir_all(&windows).unwrap();
    let builds = steam_builds(&pc, &presets).unwrap();
    assert_eq!(builds, [(linux.clone(), "481".to_string()), (windows, "482".to_string())]);
    let script = steam_files("480", &builds, "1").unwrap();
    assert_eq!(script.file_name().unwrap(), "app_build_480_481_482.vdf");
    let text = std::fs::read_to_string(&script).unwrap();
    for depot in ["481", "482"] {
        assert!(text.contains(&format!("\"{depot}\" \"depot_build_{depot}.vdf\"")), "{text}");
        assert!(script.with_file_name(format!("depot_build_{depot}.vdf")).is_file());
    }
    pc.steam_depots.insert("windows".into(), "481".into());
    assert!(steam_builds(&pc, &presets).is_err(), "one depot for two presets");
    std::fs::remove_dir_all(linux.parent().unwrap()).unwrap();
}

#[test]
fn a_zip_leaves_kilns_own_mark_out() {
    let folder = built_folder("zip-mark");
    std::fs::write(folder.join("game"), "x").unwrap();
    std::fs::write(folder.join(BUILD_MARK), "").unwrap();
    let out = package_zip(&folder, &folder.with_file_name("game.zip"), &|_| {}).unwrap();
    let zip = zip::ZipArchive::new(std::fs::File::open(out).unwrap()).unwrap();
    let names: Vec<String> = zip.file_names().filter_map(|n| n.ok().map(|n| n.to_string())).collect();
    assert_eq!(names, ["game"]);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}
