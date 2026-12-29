//! Tests of builds and of sending them. A small script stands in for the engine and the programs of itch.io and Steam, so
//! these show what Kiln asks them to do, not what they make of it.

use std::fs;

use kiln_game::Game;
use kiln_game::game::FILE;
use kiln_project::project::Project;
use kiln_publish::build::{MARK, PRESETS, Preset, presets, zip_build};
use kiln_publish::stores::{Depot, itch_channel, write_steam_files};
use tempfile::TempDir;

const TWO: &str = "[preset.0]\n\nname=\"Linux\"\nplatform=\"Linux\"\n\n[preset.0.options]\n\nname=\"not this\"\n\n[preset.1]\n\nname=\"My \\\"web\\\"\"\nplatform=\"Web\"\n";

fn game() -> (TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create(at.path(), "Moss").unwrap();
    fs::write(at.path().join(FILE), "[application]\n\nconfig/name=\"Moss: 2\"\n").unwrap();
    fs::write(at.path().join(PRESETS), TWO).unwrap();
    (at, project)
}
fn linux() -> Preset {
    Preset { name: "Linux".into(), platform: "Linux".into() }
}

#[test]
fn presets_are_read() {
    let (at, project) = game();
    let game = Game::of(&project).unwrap();
    let web = Preset { name: "My \"web\"".into(), platform: "Web".into() };
    assert_eq!(presets(&game), Ok(vec![linux(), web.clone()]));
    assert_eq!([web.folder_name(), itch_channel(&web), itch_channel(&linux())], ["my-web", "html5", "linux"]);
    fs::remove_file(at.path().join(PRESETS)).unwrap();
    assert_eq!(presets(&game), Ok(vec![]));
}

#[test]
fn a_zip_holds_the_build_without_kilns_mark() {
    let at = tempfile::tempdir().unwrap();
    let build = at.path().join("linux");
    fs::create_dir_all(build.join("data")).unwrap();
    for file in ["game", "data/a.pck", MARK] {
        fs::write(build.join(file), "x").unwrap();
    }
    let zip = at.path().join("game.zip");
    zip_build(&build, &zip, |_| {}).unwrap();
    let mut read = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
    let names: Vec<String> = (0..read.len()).map(|n| read.by_index(n).unwrap().name().unwrap().to_string()).collect();
    assert_eq!(names, ["data/a.pck", "game"]);
    // Windows does not replace a file that is open.
    drop(read);
    let old = fs::read(&zip).unwrap();
    fs::write(build.join("game"), "newer").unwrap();
    // The log is called while the zip is written: nothing has its name until it is whole.
    zip_build(&build, &zip, |_| assert_eq!(fs::read(&zip).unwrap(), old)).unwrap();
    assert_ne!(fs::read(&zip).unwrap(), old);
}

#[test]
fn steam_gets_the_files_of_its_guide() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("steam");
    let depot = |id: &str| Depot { build: at.path().join("linux"), id: id.into() };
    let script = write_steam_files(&folder, " 480 ", &[depot("481"), depot(" 482")], "1.2 \"gold\"\n").unwrap();
    assert_eq!(script, folder.join("app_build_480_481_482.vdf"));
    let app = fs::read_to_string(script).unwrap();
    assert!(app.starts_with("\"AppBuild\"\n{\n\t\"AppID\" \"480\"\n\t\"Desc\" \"1.2 'gold' \"\n"), "{app}");
    assert!(app.contains("\t\t\"481\" \"depot_build_481.vdf\"\n\t\t\"482\" \"depot_build_482.vdf\"\n"), "{app}");
    let text = fs::read_to_string(folder.join("depot_build_482.vdf")).unwrap();
    let content = format!("\"ContentRoot\" \"{}\"", at.path().join("linux").to_string_lossy().replace('\\', "/"));
    assert!(text.contains("\"DepotID\" \"482\"") && text.contains(&content) && text.contains(MARK), "{text}");
    for (app, depots) in [("", vec![depot("1")]), ("480", vec![depot("../1")]), ("480", vec![]), ("480", vec![depot("1"), depot("1")])] {
        assert!(write_steam_files(&folder, app, &depots, "").is_err(), "{app} {depots:?}");
    }
}

#[cfg(unix)]
mod with_programs {
    use super::*;
    use kiln_publish::build::{Kind, build, last_build};
    use kiln_publish::stores::{ItchPage, send_to_itch, send_to_steam};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    /// A program that does what the script says.
    fn program(at: &Path, script: &str) -> PathBuf {
        let file = at.join(".program");
        kiln_base::files::save_file(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    /// The last thing that the engine is told is the file to make.
    const MAKE: &str = "echo \"$@\"; for f in \"$@\"; do :; done; echo built > \"$f\"; echo side > \"$(dirname \"$f\")/$NAME.txt\"";

    #[test]
    fn a_build_takes_the_place_of_the_last_one_when_it_is_whole() {
        let (at, project) = game();
        let game = Game::of(&project).unwrap();
        let built_by = |engine: &Path, kind| {
            let mut log = vec![];
            (build(&game, &linux(), kind, engine, |_| Ok(()), |line| log.push(line)), log)
        };
        let folder = at.path().join("builds/linux");
        assert_eq!(last_build(&game, &linux()), None);
        let (built, log) = built_by(&program(at.path(), &MAKE.replace("$NAME", "old")), Kind::Release);
        assert_eq!((built, last_build(&game, &linux())), (Ok(folder.clone()), Some(folder.clone())));
        assert!(log[1].starts_with(&format!("--headless --path {} --export-release Linux /", at.path().display())), "{log:?}");
        assert!(folder.join("Moss_2.x86_64").is_file() && folder.join("old.txt").is_file());

        for bad in ["exit 1", "true"] {
            assert!(built_by(&program(at.path(), bad), Kind::Release).0.is_err());
            assert!(folder.join("Moss_2.x86_64").is_file(), "the last build stays");
        }
        let engine = program(at.path(), &MAKE.replace("$NAME", "new"));
        let refused = build(&game, &linux(), Kind::Debug, &engine, |_| Err(kiln_game::Error::Failed("no".into())), |_| {});
        assert!(refused.is_err() && folder.join("old.txt").is_file());
        built_by(&engine, Kind::Debug).0.unwrap();
        assert!(!folder.join("old.txt").exists() && folder.join("new.txt").is_file(), "nothing old is left in it");
        built_by(&engine, Kind::Pack).0.unwrap();
        assert!(folder.join("Moss_2.pck").is_file());
        let mut left: Vec<_> = fs::read_dir(at.path().join("builds")).unwrap().map(|file| file.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, [".gdignore", ".gitignore", "linux"]);
    }

    #[test]
    fn a_folder_of_the_user_is_never_replaced() {
        let (at, project) = game();
        let game = Game::of(&project).unwrap();
        fs::create_dir_all(at.path().join("builds/linux")).unwrap();
        fs::write(at.path().join("builds/linux/mine.txt"), "mine").unwrap();
        for beside in ["old", "bad", "next", "part"] {
            fs::create_dir(at.path().join(format!("builds/linux-kiln.{beside}"))).unwrap();
        }
        let engine = program(at.path(), &MAKE.replace("$NAME", "a"));
        for _ in 0..2 {
            let built = build(&game, &linux(), Kind::Release, &engine, |_| Ok(()), |_| {});
            assert_eq!(built, Ok(at.path().join("builds/linux-kiln")));
        }
        assert_eq!(fs::read_to_string(at.path().join("builds/linux/mine.txt")).unwrap(), "mine");
        assert!(["old", "bad", "next", "part"].iter().all(|beside| at.path().join(format!("builds/linux-kiln.{beside}")).is_dir()));
    }

    #[test]
    fn itch_and_steam_are_asked_the_right_thing() {
        let at = tempfile::tempdir().unwrap();
        let program = program(at.path(), "echo \"$BUTLER_API_KEY|$@\"");
        let page = ItchPage { game: "me/moss".into(), channel: "linux".into(), version: "1.2".into() };
        let mut log = vec![];
        send_to_itch(&program, Path::new("/b"), &page, " key ", |line| log.push(line)).unwrap();
        assert_eq!(log, [format!("key|push /b me/moss:linux --userversion 1.2 --ignore {MARK}")]);
        for (game, key) in [("moss", "key"), ("/moss", "key"), ("--x/y", "key"), ("me/moss", " ")] {
            let page = ItchPage { game: game.into(), ..page.clone() };
            assert!(send_to_itch(&program, Path::new("/b"), &page, key, |_| {}).is_err(), "{game}");
        }
        let mut log = vec![];
        send_to_steam(&program, Path::new("/a.vdf"), "me", |line| log.push(line)).unwrap();
        assert_eq!(log, ["|+login me +run_app_build /a.vdf +quit"]);
        assert!(send_to_steam(&program, Path::new("/a.vdf"), "+quit", |_| {}).is_err());
    }
}
