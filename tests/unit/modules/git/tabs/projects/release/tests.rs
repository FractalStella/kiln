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
    let mut pc = net::ProjCfg::default();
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
    let script = steam_files(&folder, " 480 ", "481", "1.2 \"gold\"").unwrap();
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
        assert!(steam_files(&folder, app, depot, "1").is_err(), "{app} {depot}");
    }
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
