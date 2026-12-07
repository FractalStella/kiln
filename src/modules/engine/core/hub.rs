use super::*;
use eframe::egui::{Color32, RichText};

pub(super) struct KitFile {
    pub kit: &'static str,
    pub name: &'static str,
    pub text: &'static str,
}
pub(super) const KIT_FILES: &[KitFile] = &[
    KitFile { kit: "mods", name: "mods.gd", text: include_str!("../../../../engine/kit/mods.gd") },
    KitFile { kit: "save", name: "save.gd", text: include_str!("../../../../engine/kit/save.gd") },
    KitFile { kit: "ui", name: "ui.gd", text: include_str!("../../../../engine/kit/ui.gd") },
    KitFile { kit: "events", name: "events.gd", text: include_str!("../../../../engine/kit/events.gd") },
    KitFile { kit: "events", name: "event_node.gd", text: include_str!("../../../../engine/kit/event_node.gd") },
    KitFile { kit: "events", name: "screen.gd", text: include_str!("../../../../engine/kit/screen.gd") },
    KitFile { kit: "maps", name: "maps.gd", text: include_str!("../../../../engine/kit/maps.gd") },
    KitFile { kit: "maps", name: "player.gd", text: include_str!("../../../../engine/kit/player.gd") },
    KitFile { kit: "maps", name: "warp.gd", text: include_str!("../../../../engine/kit/warp.gd") },
    KitFile { kit: "maps", name: "spawn.gd", text: include_str!("../../../../engine/kit/spawn.gd") },
    KitFile { kit: "maps", name: "npc.gd", text: include_str!("../../../../engine/kit/npc.gd") },
    KitFile { kit: "maps", name: "path.gd", text: include_str!("../../../../engine/kit/path.gd") },
    KitFile { kit: "achievements", name: "achievements.gd", text: include_str!("../../../../engine/kit/achievements.gd") },
    KitFile { kit: "touch", name: "touch.gd", text: include_str!("../../../../engine/kit/touch.gd") },
    KitFile { kit: "hub", name: "character_creator.gd", text: include_str!("../../../../engine/kit/character_creator.gd") },
    KitFile { kit: "hub", name: "hub.gd", text: include_str!("../../../../engine/kit/hub.gd") },
    KitFile { kit: "hub", name: "gallery.gd", text: include_str!("../../../../engine/kit/gallery.gd") },
    KitFile { kit: "hub", name: "music_room.gd", text: include_str!("../../../../engine/kit/music_room.gd") },
    KitFile { kit: "vn", name: "vn.gd", text: include_str!("../../../../engine/kit/vn.gd") },
    KitFile { kit: "i18n", name: "i18n.gd", text: include_str!("../../../../engine/kit/i18n.gd") },
    KitFile { kit: "text", name: "text.gd", text: include_str!("../../../../engine/kit/text.gd") },
    KitFile { kit: "items", name: "items.gd", text: include_str!("../../../../engine/kit/items.gd") },
    KitFile { kit: "battle", name: "battle.gd", text: include_str!("../../../../engine/kit/battle.gd") },
    KitFile { kit: "time", name: "time.gd", text: include_str!("../../../../engine/kit/time.gd") },
    KitFile { kit: "quests", name: "quests.gd", text: include_str!("../../../../engine/kit/quests.gd") },
    KitFile { kit: "relations", name: "relations.gd", text: include_str!("../../../../engine/kit/relations.gd") },
    KitFile { kit: "jiggle", name: "jiggle.gd", text: include_str!("../../../../engine/kit/jiggle.gd") },
    KitFile { kit: "tests", name: "test.gd", text: include_str!("../../../../engine/kit/test.gd") },
    KitFile { kit: "vn", name: "lipsync.gd", text: include_str!("../../../../engine/kit/lipsync.gd") },
    KitFile { kit: "cutscene", name: "cutscene.gd", text: include_str!("../../../../engine/kit/cutscene.gd") },
    KitFile { kit: "report", name: "report.gd", text: include_str!("../../../../engine/kit/report.gd") },
    KitFile { kit: "graphics", name: "graphics.gd", text: include_str!("../../../../engine/kit/graphics.gd") },
    KitFile { kit: "censor", name: "censor.gd", text: include_str!("../../../../engine/kit/censor.gd") },
    KitFile { kit: "scene_player", name: "scene_player.gd", text: include_str!("../../../../engine/kit/scene_player.gd") },
    KitFile { kit: "gacha", name: "gacha.gd", text: include_str!("../../../../engine/kit/gacha.gd") },
    KitFile { kit: "online", name: "online.gd", text: include_str!("../../../../engine/kit/online.gd") },
    KitFile { kit: "puzzle", name: "puzzle.gd", text: include_str!("../../../../engine/kit/puzzle.gd") },
    KitFile { kit: "puzzle", name: "puzzle_board.gd", text: include_str!("../../../../engine/kit/puzzle_board.gd") },
];
const KIT_README: &str = include_str!("../../../../engine/kit/README.md");
pub(super) const KITS: &[(&str, &str, &str, &[&str], Option<(&str, &str)>)] = &[
    (
        "mods",
        "Mods",
        "Players drop .zip packs in a mods folder to add items, quests, characters, music, text and scripts. Merges on top of your data, with a manager window, load order and requirements.",
        &["save"],
        Some(("KilnMods", "mods.gd")),
    ),
    (
        "save",
        "Saves and settings",
        "Save slots with thumbnails, autosave, version migrations, settings, and the shared state (switches, variables, items).",
        &[],
        Some(("KilnSave", "save.gd")),
    ),
    (
        "ui",
        "Dialogue UI",
        "Text box with typewriter, names, portraits, choices, backlog, auto and skip, fades, shake.",
        &["save"],
        Some(("KilnUI", "ui.gd")),
    ),
    (
        "events",
        "Events",
        "RPG-style event command lists (text, choices, conditions, loops, warps, sounds) plus the KilnEvent node. Works for visual novels too and can run Story (.kdlg) dialogues.",
        &["save", "ui"],
        Some(("KilnEvents", "events.gd")),
    ),
    (
        "maps",
        "Maps and collisions",
        "Map changes with fade, spawn points, a top-down player, warps, camera limits. Uses the TileMapLayer scenes from the Tiles module.",
        &["save", "ui", "events"],
        Some(("KilnMaps", "maps.gd")),
    ),
    (
        "hub",
        "Cast, moments and ledger",
        "Characters, CGs and scenes as data, the unlock ledger, a gallery with silhouettes, picture pages, scene options and unlock-all, a music room, content filters and censor variants.",
        &["save"],
        Some(("KilnHub", "hub.gd")),
    ),
    (
        "vn",
        "Visual novel",
        "Sprites with expressions and positions, backgrounds with transitions, voice per line with mouths that follow it, rollback, auto-read marks, skip-read, quick save/load.",
        &["save", "ui", "events"],
        Some(("KilnVN", "vn.gd")),
    ),
    (
        "i18n",
        "Localisation",
        "Language tables in kiln/i18n, picked up by dialogue, choices and the UI. Switch language at run time.",
        &["save"],
        Some(("KilnI18n", "i18n.gd")),
    ),
    (
        "text",
        "Text templates",
        "Lines that adapt to the game: {variables}, pronouns and verbs that agree, {if}/{else} blocks, plurals and random picks. Dialogue and choices fill them in by themselves.",
        &["save"],
        Some(("KilnText", "text.gd")),
    ),
    (
        "items",
        "Items and shops",
        "An item list, money, buying and selling, equipment with stats, usable items, a shop window and a bag window. Adds the shop and inventory event commands.",
        &["save"],
        Some(("KilnItems", "items.gd")),
    ),
    (
        "battle",
        "Turn-based battles",
        "Actors, enemies, skills, status effects, troops, levels, drops and a battle window. Adds the battle event command with win, lose and escape handlers.",
        &["save"],
        Some(("KilnBattle", "battle.gd")),
    ),
    (
        "time",
        "Clock and schedules",
        "A game clock with days, weekdays, months, phases of the day, holidays and character schedules. KilnNPC can show up only where and when its schedule says.",
        &["save"],
        Some(("KilnTime", "time.gd")),
    ),
    (
        "quests",
        "Quests and journal",
        "Quests with steps and rewards, a journal window, and the quest event command. State shows in variables for conditions.",
        &["save"],
        Some(("KilnQuests", "quests.gd")),
    ),
    (
        "relations",
        "Relationships",
        "Points per character with named levels, gifts that depend on tastes, once-a-day talking and the relation event command.",
        &["save"],
        Some(("KilnRelations", "relations.gd")),
    ),
    (
        "tests",
        "Game tests",
        "Test scripts for your game: files named test_*.gd whose test_ functions use check(). Run them from Project > Code tools > Tests.",
        &[],
        None,
    ),
    (
        "jiggle",
        "Secondary motion",
        "Hair, tails, ears and soft parts that lag, bounce and settle: a wobble node for sprites and meshes, and one call to set up Godot's spring bones on a skeleton. Presets for hair, tail, ear, chest, skirt, cloth and jelly.",
        &[],
        None,
    ),
    (
        "cutscene",
        "Cutscenes",
        "A timeline of camera and property moves, animations and poses, voice, music, subtitles and event commands, played from an event. Skippable, with the skipped end state applied.",
        &["save"],
        Some(("KilnCutscene", "cutscene.gd")),
    ),
    (
        "report",
        "Crash reports",
        "Saves error reports from your shipped game. Nothing is sent unless you call it.",
        &[],
        Some(("KilnReport", "report.gd")),
    ),
    (
        "graphics",
        "Graphics quality",
        "Lets players pick Low, Medium, High or Ultra in the game (the presets from Project > Graphics), remembers the choice, and warms up materials during a loading screen so the first fight does not hitch.",
        &["save"],
        Some(("KilnGraphics", "graphics.gd")),
    ),
    (
        "censor",
        "Censor regions",
        "Mosaic, bars, blur or light over marked regions of a scene or CG, driven by the build's censor mode.",
        &["hub"],
        None,
    ),
    (
        "scene_player",
        "Scene player",
        "Plays scene moments with layered animation, timed lines and voice, for adult or story scenes.",
        &["save", "ui", "hub", "vn", "censor"],
        None,
    ),
    (
        "gacha",
        "Gacha",
        "Banners, soft and hard pity, 50/50 featured items, sparks, daily login and stamina.",
        &["save"],
        Some(("KilnGacha", "gacha.gd")),
    ),
    (
        "achievements",
        "Achievements",
        "Goals defined as data (variables, switches, items, gallery completion) that unlock by themselves and toast.",
        &["save", "ui", "hub"],
        Some(("KilnAchievements", "achievements.gd")),
    ),
    (
        "touch",
        "Touch controls",
        "On-screen stick and buttons for phones and tablets that press the project's input actions; safe-area helper.",
        &["ui"],
        None,
    ),
    ("online", "Online", "Accounts, cloud saves and rooms through the Kiln server.", &["save"], Some(("KilnOnline", "online.gd"))),
    (
        "puzzle",
        "Puzzle board",
        "Match-three boards defined as data: swaps, cascades, blocked squares, hints, goals and best scores. Playable from an event.",
        &["save"],
        Some(("KilnPuzzle", "puzzle.gd")),
    ),
];

pub(super) fn kit_dir(project: &Path) -> PathBuf {
    project.join("addons").join("kiln_kit")
}

pub(super) fn with_deps(sel: &HashSet<&'static str>) -> HashSet<&'static str> {
    let mut out = sel.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for (id, _, _, deps, _) in KITS {
            if out.contains(id) {
                for d in *deps {
                    if let Some((k, ..)) = KITS.iter().find(|x| x.0 == *d) {
                        if out.insert(k) {
                            changed = true;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Sets the `[autoload]` entries in the text of a project.godot.
pub(super) fn set_autoloads(text: &str, entries: &[(String, String)], remove: &[String]) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let start = lines.iter().position(|l| l.trim() == "[autoload]");
    let start = match start {
        Some(s) => s,
        None => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            lines.push(String::new());
            lines.push("[autoload]".into());
            lines.push(String::new());
            lines.len() - 2
        }
    };
    let mut end = lines.len();
    for (i, l) in lines.iter().enumerate().skip(start + 1) {
        if l.starts_with('[') {
            end = i;
            break;
        }
    }
    let mut body: Vec<String> = lines[start + 1..end]
        .iter()
        .filter(|l| {
            let n = l.split('=').next().unwrap_or("").trim();
            !l.trim().is_empty() && !entries.iter().any(|e| e.0 == n) && !remove.iter().any(|r| r == n)
        })
        .cloned()
        .collect();
    for (n, p) in entries {
        body.push(format!("{n}=\"*{p}\""));
    }
    let mut out: Vec<String> = lines[..=start].to_vec();
    out.push(String::new());
    out.extend(body);
    out.push(String::new());
    out.extend(lines[end..].iter().cloned());
    let mut s = out.join("\n");
    while s.ends_with("\n\n") {
        s.pop();
    }
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// The kits whose autoload the project already lists in project.godot (what a teammate's copy needs on this computer).
pub(super) fn needed_kits(project: &Path) -> HashSet<&'static str> {
    let text = std::fs::read_to_string(project.join("project.godot")).unwrap_or_default();
    KITS.iter().filter(|k| k.4.is_some_and(|(_, file)| text.contains(&format!("kiln_kit/{file}")))).map(|k| k.0).collect()
}

pub(super) fn install_kits(project: &Path, sel: &HashSet<&'static str>) -> Result<(), String> {
    forget_kit_states();
    let sel = with_deps(sel);
    let dir = kit_dir(project);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for f in KIT_FILES {
        if sel.contains(f.kit) {
            let file = dir.join(f.name);
            if std::fs::read_to_string(&file).is_ok_and(|old| old != f.text) && super::watch::keep_their_version(project, &file).is_none() {
                return Err(format!("{} was changed and a copy of it could not be kept, so nothing more was updated", f.name));
            }
            crate::util::files::save_file(file, f.text).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(dir.join("README.md"), KIT_README).map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(project.join("kiln"));
    for k in KITS.iter().filter(|k| sel.contains(k.0)) {
        super::kit_samples::write(project, k.0, k.1, k.2, k.4, KIT_README)?;
    }
    let kd = project.join("kiln");
    for (n, t) in [("cast.json", "[]\n"), ("moments.json", "[]\n"), ("fire.json", "[]\n")] {
        if sel.contains("hub") && !kd.join(n).exists() {
            let _ = std::fs::write(kd.join(n), t);
        }
    }
    let pg = project.join("project.godot");
    let text = std::fs::read_to_string(&pg).map_err(|e| e.to_string())?;
    let entries: Vec<(String, String)> = KITS
        .iter()
        .filter(|k| sel.contains(k.0))
        .filter_map(|k| k.4.map(|(n, f)| (n.to_string(), format!("res://addons/kiln_kit/{f}"))))
        .collect();
    let new = set_autoloads(&text, &entries, &[]);
    if new != text {
        crate::util::files::save_file(&pg, new).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn remove_kit(project: &Path, kit: &str) -> Result<(), String> {
    forget_kit_states();
    let dir = kit_dir(project);
    for f in KIT_FILES {
        if f.kit == kit {
            let file = dir.join(f.name);
            if std::fs::read_to_string(&file).is_ok_and(|old| old != f.text) && super::watch::keep_their_version(project, &file).is_none() {
                return Err(format!("{} was changed and a copy of it could not be kept, so it was not removed", f.name));
            }
            let _ = std::fs::remove_file(file);
        }
    }
    if !KIT_FILES.iter().any(|f| dir.join(f.name).is_file()) {
        let _ = std::fs::remove_file(dir.join("README.md"));
        let _ = std::fs::remove_dir(&dir);
    }
    if let Some((_, _, _, _, Some((n, _)))) = KITS.iter().find(|k| k.0 == kit) {
        let pg = project.join("project.godot");
        if let Ok(t) = std::fs::read_to_string(&pg) {
            let _ = crate::util::files::save_file(&pg, set_autoloads(&t, &[], &[n.to_string()]));
        }
    }
    Ok(())
}

thread_local! {
    static KIT_STATES: std::cell::RefCell<std::collections::HashMap<(PathBuf, String), (Instant, &'static str)>> = std::cell::RefCell::new(Default::default());
}

/// Installing or removing a package changes the answer at once.
pub(super) fn forget_kit_states() {
    KIT_STATES.with(|c| c.borrow_mut().clear());
}

/// The state of a package in a project. Read from disk at most every 750 ms: the panels ask many times a frame.
pub(super) fn kit_state(project: &Path, kit: &str) -> &'static str {
    let key = (project.to_path_buf(), kit.to_string());
    if let Some((at, state)) = KIT_STATES.with(|c| c.borrow().get(&key).copied()) {
        if at.elapsed() < Duration::from_millis(750) {
            return state;
        }
    }
    let state = kit_state_from_disk(project, kit);
    KIT_STATES.with(|c| c.borrow_mut().insert(key, (Instant::now(), state)));
    state
}

fn kit_state_from_disk(project: &Path, kit: &str) -> &'static str {
    let dir = kit_dir(project);
    let mut any = false;
    let mut all = true;
    let mut same = true;
    for f in KIT_FILES.iter().filter(|f| f.kit == kit) {
        match std::fs::read_to_string(dir.join(f.name)) {
            Ok(t) => {
                any = true;
                if t != f.text {
                    same = false;
                }
            }
            Err(_) => all = false,
        }
    }
    if !any {
        "Not installed"
    } else if !all {
        "Incomplete"
    } else if !same {
        "Update available"
    } else {
        "Installed"
    }
}

// ---------------- events schema
#[derive(Clone, Copy, PartialEq)]
enum K {
    Text,
    Multi,
    Num,
    Bool,
    Pick(&'static [&'static str]),
    Path,
}
struct Field {
    key: &'static str,
    label: &'static str,
    kind: K,
}
const OPS: &[&str] = &["=", "+=", "-=", "*=", "/="];
const CMP: &[&str] = &["==", "!=", ">", ">=", "<", "<="];
const fn f(key: &'static str, label: &'static str, kind: K) -> Field {
    Field { key, label, kind }
}
pub(super) fn command_kit(command: &str) -> Option<&'static str> {
    match command {
        "battle" => Some("battle"),
        "shop" | "inventory" => Some("items"),
        "quest" => Some("quests"),
        "relation" | "relations" => Some("relations"),
        "advance_time" | "set_time" | "clock" | "calendar" => Some("time"),
        "craft" => Some("items"),
        "timer" | "background" | "tint" | "weather" | "picture" | "screen_clear" | "move_route" | "eval" => Some("events"),
        "cutscene" => Some("cutscene"),
        _ => None,
    }
}

pub(super) fn command_docs() -> Vec<crate::ember::docs::Entry> {
    CMDS.iter()
        .map(|(id, label, fields)| {
            let kind = |k: K| match k {
                K::Text => "text",
                K::Multi => "text",
                K::Num => "number",
                K::Bool => "true or false",
                K::Pick(_) => "one of a list",
                K::Path => "a res:// path",
            };
            let sig = format!("{{\"c\": \"{id}\"{}}}", fields.iter().map(|f| format!(", \"{}\": ...", f.key)).collect::<String>());
            let mut body = format!(
                "An event command. Add it from \"+ Add command\" in the Events editor ({label}), or write it in the event's JSON file.\n\n"
            );
            if let Some(k) = command_kit(id) {
                body.push_str(&format!("Needs the {k} plugin.\n\n"));
            }
            if !fields.is_empty() {
                body.push_str("Fields:\n");
                for f in fields.iter() {
                    body.push_str(&format!("- `{}` ({}): {}\n", f.key, kind(f.kind), f.label));
                }
            }
            crate::ember::docs::Entry {
                id: format!("cmd:{id}"),
                group: "Event commands".into(),
                title: id.to_string(),
                aliases: vec![label.to_string()],
                sig,
                summary: format!("{label}."),
                body,
            }
        })
        .collect()
}

pub(super) fn unused_kits(project: &Path) -> Vec<&'static str> {
    let installed: Vec<String> = installed_kits(project);
    let mut files: Vec<PathBuf> = vec![];
    walk_files(project, project, &mut files, &["gd", "kn", "cs", "json", "tscn", "kdlg"]);
    let skip: PathBuf = kit_dir(project);
    let mut texts: Vec<(bool, String)> = vec![];
    for file in files.iter().filter(|f| {
        !f.starts_with(&skip)
            && !f.starts_with(project.join("addons"))
            && !f.starts_with(project.join(super::kit_samples::FOLDER))
            && *f != &project.join("events/common/hello.json")
    }) {
        let json: bool = file.extension().is_some_and(|x| x == "json" || x == "kdlg");
        if let Ok(text) = std::fs::read_to_string(file) {
            texts.push((json, if json { text.chars().filter(|c| !c.is_whitespace()).collect() } else { text }));
        }
    }
    let used_directly = |kit: &str| -> bool {
        let class: Option<&str> = KITS.iter().find(|k| k.0 == kit).and_then(|k| k.4).map(|a| a.0);
        let commands: Vec<String> = [
            "battle",
            "shop",
            "inventory",
            "quest",
            "relation",
            "advance_time",
            "set_time",
            "clock",
            "calendar",
            "craft",
            "relations",
            "timer",
            "background",
            "tint",
            "weather",
            "picture",
            "screen_clear",
            "move_route",
            "eval",
            "cutscene",
        ]
        .iter()
        .filter(|c| command_kit(c) == Some(kit))
        .map(|c| format!("\"command\":\"{c}\""))
        .collect();
        texts.iter().any(|(json, text)| {
            (!json && class.is_some_and(|c| text.contains(c))) || (*json && commands.iter().any(|c| text.contains(c.as_str())))
        })
    };
    let direct: Vec<&'static str> = KITS.iter().map(|k| k.0).filter(|k| installed.iter().any(|i| i == k) && used_directly(k)).collect();
    KITS.iter()
        .filter(|k| installed.iter().any(|i| i == k.0))
        .filter(|k| !direct.contains(&k.0))
        .filter(|k| !KITS.iter().any(|other| direct.contains(&other.0) && with_deps(&HashSet::from([other.0])).contains(k.0)))
        .map(|k| k.0)
        .collect()
}

/// Writes characters/<id>.tscn for a Cast card: a KilnNPC (or plain CharacterBody2D) with the card's default picture,
/// a capsule collision shape and, with the Events plugin, a talk event that says a first line in the card's name.
pub(super) fn character_scene(project: &Path, card: &Value) -> Result<PathBuf, String> {
    let id: String = card["id"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if id.is_empty() {
        return Err("Give the character an id first".into());
    }
    let has = |kit: &str| kit_state(project, kit) == "Installed";
    let picture = card["portraits"]["default"].as_str().filter(|p| !p.is_empty() && project.join(p.trim_start_matches("res://")).is_file());
    let mut ext = vec![];
    if has("maps") {
        ext.push("[ext_resource type=\"Script\" path=\"res://addons/kiln_kit/npc.gd\" id=\"npc\"]".to_string());
    }
    if has("events") {
        ext.push("[ext_resource type=\"Script\" path=\"res://addons/kiln_kit/event_node.gd\" id=\"event\"]".to_string());
    }
    if let Some(p) = picture {
        ext.push(format!("[ext_resource type=\"Texture2D\" path=\"{p}\" id=\"picture\"]"));
    }
    let name = card["name"].as_str().unwrap_or(&id).replace('"', "'");
    let mut text = format!(
        "[gd_scene format=3]\n\n{}\n\n[sub_resource type=\"CapsuleShape2D\" id=\"body\"]\nradius = 8.0\nheight = 24.0\n\n[sub_resource type=\"CircleShape2D\" id=\"talk\"]\nradius = 20.0\n\n",
        ext.join("\n")
    );
    text.push_str(&format!("[node name=\"{}\" type=\"CharacterBody2D\"]\n", name.replace(' ', "")));
    if has("maps") {
        text.push_str("script = ExtResource(\"npc\")\n");
    }
    text.push_str(&format!("metadata/kiln_cast = \"{id}\"\n\n"));
    if picture.is_some() {
        text.push_str(
            "[node name=\"Picture\" type=\"Sprite2D\" parent=\".\"]\ntexture = ExtResource(\"picture\")\noffset = Vector2(0, -16)\n\n",
        );
    }
    text.push_str("[node name=\"Body\" type=\"CollisionShape2D\" parent=\".\"]\nshape = SubResource(\"body\")\n\n");
    if has("events") {
        let event = serde_json::json!({"pages": [{"trigger": "action", "commands": [{"c": "text", "who": id, "text": format!("Hello, I am {name}.")}]}]}).to_string();
        text.push_str(&format!(
            "[node name=\"Talk\" type=\"Area2D\" parent=\".\"]\nscript = ExtResource(\"event\")\nevent_json = {}\n\n[node name=\"Reach\" type=\"CollisionShape2D\" parent=\"Talk\"]\nshape = SubResource(\"talk\")\n",
            serde_json::to_string(&event).unwrap_or_default()
        ));
    }
    let out = project.join("characters").join(format!("{id}.tscn"));
    std::fs::create_dir_all(out.parent().unwrap_or(project)).map_err(|e| e.to_string())?;
    std::fs::write(&out, text).map_err(|e| e.to_string())?;
    Ok(out)
}

pub(super) fn installed_kits(project: &Path) -> Vec<String> {
    let dir = kit_dir(project);
    KITS.iter().filter(|k| KIT_FILES.iter().filter(|f| f.kit == k.0).all(|f| dir.join(f.name).is_file())).map(|k| k.0.to_string()).collect()
}

const CMDS: &[(&str, &str, &[Field])] = &[
    ("text", "Show text", &[f("who", "Who (cast id or name)", K::Text), f("face", "Face", K::Text), f("text", "Text", K::Multi)]),
    (
        "choice",
        "Show choices",
        &[
            f("prompt", "Prompt", K::Text),
            f("timeout", "Time limit in seconds (0 = none)", K::Num),
            f("default", "Option picked when time runs out (0 = first)", K::Num),
        ],
    ),
    ("bg", "Background (picture or .ogv video)", &[f("path", "File", K::Path), f("time", "Fade seconds", K::Num)]),
    (
        "show",
        "Show character",
        &[
            f("who", "Cast id", K::Text),
            f("face", "Face", K::Text),
            f("pos", "Place", K::Pick(&["far_left", "left", "center", "right", "far_right"])),
            f("time", "Fade seconds", K::Num),
        ],
    ),
    ("hide", "Hide character", &[f("who", "Cast id", K::Text), f("time", "Fade seconds", K::Num)]),
    (
        "move",
        "Move character",
        &[
            f("who", "Cast id", K::Text),
            f("pos", "Place", K::Pick(&["far_left", "left", "center", "right", "far_right"])),
            f("time", "Seconds", K::Num),
        ],
    ),
    ("expression", "Change face", &[f("who", "Cast id", K::Text), f("face", "Face", K::Text)]),
    ("voice", "Voice for the next line", &[f("path", "File", K::Path)]),
    ("clear_stage", "Clear the stage", &[]),
    ("nvl", "NVL page mode", &[f("on", "On", K::Bool)]),
    ("nvl_clear", "Clear the NVL page", &[]),
    ("if", "If", &[]),
    ("loop", "Loop", &[]),
    ("break_loop", "Break loop", &[]),
    ("label", "Label", &[f("name", "Name", K::Text)]),
    ("jump", "Jump to label", &[f("name", "Name", K::Text)]),
    ("set_switch", "Set switch", &[f("name", "Switch", K::Text), f("value", "On", K::Bool)]),
    ("toggle_switch", "Toggle switch", &[f("name", "Switch", K::Text)]),
    ("set_var", "Set variable", &[f("name", "Variable", K::Text), f("op", "Operation", K::Pick(OPS)), f("value", "Value", K::Text)]),
    ("give_item", "Give item", &[f("item", "Item", K::Text), f("count", "Count", K::Num)]),
    ("take_item", "Take item", &[f("item", "Item", K::Text), f("count", "Count", K::Num)]),
    ("wait", "Wait", &[f("seconds", "Seconds", K::Num)]),
    ("warp", "Go to map", &[f("scene", "Scene", K::Path), f("spawn", "Spawn", K::Text), f("time", "Fade seconds", K::Num)]),
    ("fade", "Fade screen", &[f("to", "To", K::Pick(&["black", "clear", "#ffffff"])), f("time", "Seconds", K::Num)]),
    ("shake", "Shake screen", &[f("strength", "Strength", K::Num), f("time", "Seconds", K::Num)]),
    ("play_sound", "Play sound", &[f("path", "File", K::Path)]),
    ("play_music", "Play music", &[f("path", "File", K::Path)]),
    ("stop_music", "Stop music", &[]),
    (
        "set_property",
        "Set a node property",
        &[f("node", "Node path or group:name", K::Text), f("prop", "Property", K::Text), f("value", "Value (Godot text)", K::Text)],
    ),
    ("call", "Call a method", &[f("node", "Node path or group:name", K::Text), f("method", "Method", K::Text)]),
    ("dialogue", "Play a Story dialogue", &[f("file", "Story file (.kdlg)", K::Path), f("graph", "Graph", K::Text)]),
    ("unlock", "Unlock a moment", &[f("moment", "Moment id", K::Text)]),
    ("moment", "Play a moment", &[f("id", "Moment id", K::Text)]),
    ("battle", "Start a battle", &[f("troop", "Troop", K::Text), f("can_lose", "Losing does not end the game", K::Bool)]),
    ("shop", "Open a shop", &[f("title", "Title", K::Text), f("id", "Shop id (keeps its stock)", K::Text)]),
    ("inventory", "Open the bag", &[f("owner", "Whose bag", K::Text)]),
    ("cutscene", "Play a cutscene", &[f("id", "Cutscene id", K::Text)]),
    (
        "quest",
        "Quest",
        &[
            f("id", "Quest id", K::Text),
            f("op", "What", K::Pick(&["start", "step", "advance", "complete", "fail"])),
            f("step", "Step id", K::Text),
        ],
    ),
    (
        "relation",
        "Relationship",
        &[
            f("who", "Character id", K::Text),
            f("add", "Add points", K::Num),
            f("set", "Set points", K::Num),
            f("talk", "Talk (once a day)", K::Bool),
            f("gift", "Give a gift (item id)", K::Text),
        ],
    ),
    ("advance_time", "Pass time", &[f("minutes", "Minutes", K::Num), f("to", "Until (HH:MM)", K::Text), f("days", "Days", K::Num)]),
    ("set_time", "Set the time", &[f("day", "Day", K::Num), f("time", "Time (HH:MM)", K::Text)]),
    (
        "anim",
        "Animate a character",
        &[
            f("who", "Who", K::Text),
            f(
                "name",
                "Animation",
                K::Pick(&[
                    "hop",
                    "bounce",
                    "nod",
                    "shake_no",
                    "tremble",
                    "sway",
                    "breathe",
                    "zoom_in",
                    "zoom_out",
                    "flash",
                    "spin",
                    "slide_in_left",
                    "slide_in_right",
                    "drop_in",
                    "shrink_out",
                ]),
            ),
            f("time", "Seconds", K::Num),
            f("times", "Repeat", K::Num),
        ],
    ),
    ("clock", "Show or hide the clock", &[f("show", "Show", K::Bool)]),
    ("calendar", "Open the calendar", &[]),
    ("relations", "Open the relationship window", &[]),
    ("craft", "Open the crafting window", &[f("station", "Station (empty = anywhere)", K::Text), f("title", "Title", K::Text)]),
    ("save", "Autosave", &[]),
    ("common", "Run a common event", &[f("name", "Name", K::Text)]),
    ("emit", "Send a signal", &[f("name", "Name", K::Text)]),
    ("comment", "Comment", &[f("text", "Note", K::Multi)]),
    (
        "timer",
        "Timer",
        &[
            f("id", "Timer id", K::Text),
            f("op", "What", K::Pick(&["start", "wait", "stop"])),
            f("seconds", "Seconds", K::Num),
            f("common", "Common event when it ends", K::Text),
        ],
    ),
    (
        "background",
        "Repeat in the background",
        &[
            f("id", "Id", K::Text),
            f("op", "What", K::Pick(&["start", "stop"])),
            f("every", "Every how many seconds", K::Num),
            f("common", "Common event to run", K::Text),
        ],
    ),
    ("tint", "Tint the screen", &[f("color", "Colour like #00000080, empty clears", K::Text), f("time", "Seconds", K::Num)]),
    ("weather", "Weather", &[f("kind", "Kind", K::Pick(&["none", "rain", "snow", "leaves", "fog"])), f("amount", "Amount", K::Num)]),
    (
        "picture",
        "Picture on screen",
        &[
            f("op", "What", K::Pick(&["show", "move", "hide"])),
            f("id", "Picture id", K::Text),
            f("path", "File", K::Path),
            f("x", "Across (0 to 1)", K::Num),
            f("y", "Down (0 to 1)", K::Num),
            f("scale", "Scale", K::Num),
            f("opacity", "Opacity (0 to 1)", K::Num),
            f("time", "Seconds", K::Num),
        ],
    ),
    ("screen_clear", "Clear tint, weather and pictures", &[]),
    (
        "move_route",
        "Move a character on the map",
        &[
            f("who", "Node path or group:name", K::Text),
            f("route", "Steps, like: up 2, wait 1, left 3", K::Multi),
            f("speed", "Speed (leave empty for the usual)", K::Num),
            f("wait", "Wait until it arrives", K::Bool),
        ],
    ),
    ("eval", "Run an expression", &[f("code", "Expression", K::Multi), f("into", "Keep the answer in variable", K::Text)]),
    ("end", "End event", &[]),
];

fn kit_cards(ui: &mut egui::Ui, proj: &Path, sel: &mut HashSet<&'static str>, remove: &mut Option<&'static str>) {
    use crate::forge_ui::{Tone, card, chip, tip};
    let cache_id = egui::Id::unique("kit_unused").with(proj);
    let now = std::time::Instant::now();
    let cached: Option<(std::time::Instant, Vec<&'static str>)> = ui.ctx().data(|d| d.get_temp(cache_id));
    let unused: Vec<&'static str> = match cached {
        Some((at, list)) if now.duration_since(at).as_secs() < 5 => list,
        _ => {
            let list = unused_kits(proj);
            ui.ctx().data_mut(|d| d.insert_temp(cache_id, (now, list.clone())));
            list
        }
    };
    let states: Vec<&'static str> = {
        let key = egui::Id::unique(("kit_states", proj));
        let at = ui.input(|i| i.time);
        match ui.data(|d| d.get_temp::<(f64, Vec<&'static str>)>(key)) {
            Some((when, list)) if at - when < 1.0 && list.len() == KITS.len() => list,
            _ => {
                let list: Vec<&'static str> = KITS.iter().map(|k| kit_state(proj, k.0)).collect();
                ui.data_mut(|d| d.insert_temp(key, (at, list.clone())));
                list
            }
        }
    };
    for (index, (id, name, desc, deps, _)) in KITS.iter().enumerate() {
        let st = states[index];
        let tone = match st {
            "Installed" => Tone::Moss,
            "Update available" | "Incomplete" => Tone::Gold,
            _ => Tone::Plain,
        };
        card(ui, "plug", if st == "Installed" { theme::MOSS } else { theme::BONE3 }, sel.contains(id), |ui| {
            theme::row(ui, |ui| {
                let mut on = sel.contains(id);
                if tip(ui.checkbox(&mut on, ""), "Select", "Tick it, then press Install / update selected.").changed() {
                    if on {
                        sel.insert(id);
                    } else {
                        sel.remove(id);
                    }
                }
                ui.label(RichText::new(*name).font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE));
                tip(
                    chip(ui, st, tone),
                    st,
                    match st {
                        "Installed" => "The plugin is in this project and registered.",
                        "Update available" => "This project has an older copy. Install / update selected brings it up to date.",
                        "Incomplete" => "Some of the plugin's files are missing. Install / update selected repairs it.",
                        _ => "Not in this project. Tick it and press Install / update selected.",
                    },
                );
                if unused.contains(id) {
                    tip(
                        chip(ui, "Not used yet", Tone::Gold),
                        "Not used yet",
                        "No script, scene or event in this project uses this plugin, and no other plugin in use needs it. Use it or remove it.",
                    );
                }
                if st != "Not installed"
                    && tip(
                        theme::sbtn(ui, "Remove"),
                        "Remove this plugin",
                        "Deletes its files and unregisters it. Plugins that need it stop working until you add it again.",
                    )
                    .clicked()
                {
                    *remove = Some(id);
                }
            });
            ui.add(egui::Label::new(RichText::new(*desc).color(theme::BONE2).size(12.0)).wrap());
            if !deps.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Needs").size(11.0).color(theme::BONE3));
                    for d in deps.iter() {
                        chip(ui, d, Tone::Teal);
                    }
                });
            }
        });
    }
}

fn parse_scalar(s: &str) -> Value {
    if let Ok(i) = s.trim().parse::<i64>() {
        json!(i)
    } else if let Ok(x) = s.trim().parse::<f64>() {
        json!(x)
    } else if s == "true" {
        json!(true)
    } else if s == "false" {
        json!(false)
    } else {
        json!(s)
    }
}
fn show_val(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}

fn field_ui(ui: &mut egui::Ui, obj: &mut Value, fd: &Field, files: &[String]) {
    theme::row(ui, |ui| {
        crate::forge_ui::left_label(ui, fd.label, 150.0, theme::ROW_H, theme::BONE2);
        match fd.kind {
            K::Bool => {
                let mut b = obj[fd.key].as_bool().unwrap_or(true);
                if crate::forge_ui::toggle(ui, &mut b, "", "") {
                    obj[fd.key] = json!(b);
                }
            }
            K::Pick(opts) => {
                let cur = show_val(&obj[fd.key]);
                egui::ComboBox::from_id_salt(("pick", fd.key, ui.scope_id()))
                    .selected_text(if cur.is_empty() { opts[0].to_string() } else { cur.clone() })
                    .show_ui(ui, |ui| {
                        for o in opts {
                            if ui.selectable_label(cur == *o, *o).clicked() {
                                obj[fd.key] = json!(o);
                            }
                        }
                    });
            }
            K::Multi => {
                let mut s = show_val(&obj[fd.key]);
                if ui.add(egui::TextEdit::multiline(&mut s).desired_rows(2).desired_width(f32::INFINITY)).changed() {
                    obj[fd.key] = json!(s);
                }
            }
            K::Num => {
                let mut s = show_val(&obj[fd.key]);
                if ui.add(egui::TextEdit::singleline(&mut s).desired_width(90.0)).changed() {
                    obj[fd.key] = parse_scalar(&s);
                }
            }
            K::Text | K::Path => {
                let mut s = show_val(&obj[fd.key]);
                let r = ui.add(egui::TextEdit::singleline(&mut s).desired_width(if fd.kind == K::Path { 260.0 } else { 200.0 }));
                if r.changed() {
                    obj[fd.key] = if fd.key == "value" { parse_scalar(&s) } else { json!(s) };
                }
                if fd.kind == K::Path && !files.is_empty() {
                    ui.menu_button("…", |ui| {
                        egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(240.0).show(ui, |ui| {
                            for p in files {
                                if crate::theme::btn_any(ui, p).clicked() {
                                    obj[fd.key] = json!(p);
                                    ui.close();
                                }
                            }
                        });
                    });
                }
            }
        }
    });
}

pub(super) fn cond_ui(ui: &mut egui::Ui, c: &mut Value) {
    let kind = if c.get("switch").is_some() {
        "switch"
    } else if c.get("var").is_some() {
        "var"
    } else if c.get("item").is_some() {
        "item"
    } else if c.get("moment").is_some() {
        "moment"
    } else if c.get("flag").is_some() {
        "flag"
    } else if c.get("all").is_some() {
        "all of"
    } else if c.get("any").is_some() {
        "any of"
    } else if c.is_null() || c.as_object().is_some_and(|o| o.is_empty()) {
        "always"
    } else {
        "raw"
    };
    theme::row(ui, |ui| {
        let mut k = kind.to_string();
        egui::ComboBox::from_id_salt(("cond", ui.scope_id())).selected_text(kind).width(90.0).show_ui(ui, |ui| {
            for o in ["always", "switch", "var", "item", "moment", "flag", "all of", "any of", "raw"] {
                ui.selectable_value(&mut k, o.to_string(), o);
            }
        });
        if k != kind {
            *c = match k.as_str() {
                "switch" => json!({"switch": ["", true]}),
                "var" => json!({"var": ["", "==", 0]}),
                "item" => json!({"item": ["", 1]}),
                "moment" => json!({"moment": ""}),
                "flag" => json!({"flag": ""}),
                "all of" => json!({"all": parts_of(c)}),
                "any of" => json!({"any": parts_of(c)}),
                "raw" => json!({"not": c.clone()}),
                _ => Value::Null,
            };
        }
        let txt = |ui: &mut egui::Ui, v: &mut Value, w: f32| {
            let mut s = show_val(v);
            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(w)).changed() {
                *v = json!(s);
            }
        };
        match kind {
            "switch" => {
                if let Some(a) = c["switch"].as_array_mut() {
                    if a.len() < 2 {
                        a.resize(2, json!(true));
                    }
                    txt(ui, &mut a[0], 140.0);
                    known_menu(ui, "switch", &mut a[0]);
                    let mut b = a[1].as_bool().unwrap_or(true);
                    if crate::forge_ui::toggle(ui, &mut b, "is on", "") {
                        a[1] = json!(b);
                    }
                }
            }
            "var" => {
                if let Some(a) = c["var"].as_array_mut() {
                    if a.len() < 3 {
                        a.resize(3, json!(0));
                    }
                    txt(ui, &mut a[0], 120.0);
                    known_menu(ui, "var", &mut a[0]);
                    let cur = show_val(&a[1]);
                    egui::ComboBox::from_id_salt(("cmp", ui.scope_id())).selected_text(cur.clone()).width(54.0).show_ui(ui, |ui| {
                        for o in CMP {
                            if ui.selectable_label(cur == *o, *o).clicked() {
                                a[1] = json!(o);
                            }
                        }
                    });
                    let mut s = show_val(&a[2]);
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(80.0)).changed() {
                        a[2] = parse_scalar(&s);
                    }
                }
            }
            "item" => {
                if let Some(a) = c["item"].as_array_mut() {
                    if a.len() < 2 {
                        a.resize(2, json!(1));
                    }
                    txt(ui, &mut a[0], 120.0);
                    ui.label("at least");
                    let mut s = show_val(&a[1]);
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(50.0)).changed() {
                        a[1] = parse_scalar(&s);
                    }
                }
            }
            "moment" => txt(ui, &mut c["moment"], 160.0),
            "flag" => txt(ui, &mut c["flag"], 160.0),
            "raw" => {
                let mut s = serde_json::to_string(c).unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut s).desired_width(320.0)).changed() {
                    if let Ok(v) = serde_json::from_str::<Value>(&s) {
                        *c = v;
                    }
                }
            }
            _ => {}
        }
    });
    let key = match kind {
        "all of" => "all",
        "any of" => "any",
        _ => return,
    };
    let mut list: Vec<Value> = c[key].as_array().cloned().unwrap_or_default();
    ui.indent(("conditions", ui.scope_id()), |ui| {
        let mut gone = None;
        for (i, part) in list.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_top(|ui| {
                    if theme::sbtn(ui, "x").on_hover_text("Remove this condition").clicked() {
                        gone = Some(i);
                    }
                    ui.vertical(|ui| cond_ui(ui, part));
                });
            });
        }
        if let Some(i) = gone {
            list.remove(i);
        }
        if theme::sbtn(ui, "+ Condition").clicked() {
            list.push(json!({"switch": ["", true]}));
        }
    });
    c[key] = json!(list);
}

fn parts_of(c: &Value) -> Vec<Value> {
    for key in ["all", "any"] {
        if let Some(list) = c[key].as_array() {
            return list.clone();
        }
    }
    if c.is_null() { vec![] } else { vec![c.clone()] }
}

fn known_id() -> egui::Id {
    egui::Id::unique("kiln_known_names")
}

fn known_menu(ui: &mut egui::Ui, kind: &str, target: &mut Value) {
    let known: Vec<(String, String)> = ui.data(|d| d.get_temp(known_id())).unwrap_or_default();
    let typed = target.as_str().unwrap_or("").to_lowercase();
    let mut names: Vec<&String> = known.iter().filter(|k| k.1 == kind).map(|k| &k.0).collect();
    let exact = names.iter().any(|n| n.to_lowercase() == typed);
    if !exact && !typed.is_empty() {
        names.retain(|n| n.to_lowercase().contains(&typed));
    }
    if names.is_empty() {
        return;
    }
    ui.menu_button("Names", |ui| {
        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            for name in names.into_iter().take(200) {
                if crate::theme::btn_any(ui, name).clicked() {
                    *target = json!(name);
                    ui.close();
                }
            }
        });
    });
}

pub(super) fn cmd_list(ui: &mut egui::Ui, list: &mut Vec<Value>, files: &[String], depth: usize) {
    let mut del: Option<usize> = None;
    let mut mv: Option<(usize, i32)> = None;
    let mut dup: Option<usize> = None;
    let n = list.len();
    for i in 0..n {
        let id = list[i]["c"].as_str().unwrap_or("").to_string();
        let label = CMDS.iter().find(|c| c.0 == id).map(|c| c.1).unwrap_or("Unknown");
        let summary = match id.as_str() {
            "text" => format!("{}: {}", show_val(&list[i]["who"]), show_val(&list[i]["text"]).chars().take(48).collect::<String>()),
            "set_switch" | "toggle_switch" => show_val(&list[i]["name"]),
            "set_var" => format!("{} {} {}", show_val(&list[i]["name"]), show_val(&list[i]["op"]), show_val(&list[i]["value"])),
            "warp" => show_val(&list[i]["scene"]),
            "unlock" => show_val(&list[i]["moment"]),
            "label" | "jump" | "common" | "emit" => show_val(&list[i]["name"]),
            _ => String::new(),
        };
        egui::Frame::NONE.fill(theme::INK1).corner_radius(4.0).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
            theme::row(ui, |ui| {
                ui.label(RichText::new(label).color(theme::EMBER_HI).strong());
                ui.label(RichText::new(summary).color(theme::BONE3).size(12.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::sbtn(ui, "x").on_hover_text("Delete").clicked() {
                        del = Some(i);
                    }
                    if theme::sbtn(ui, "⧉").on_hover_text("Duplicate").clicked() {
                        dup = Some(i);
                    }
                    if theme::sbtn(ui, "Copy").on_hover_text("Copy, to paste here or in another event").clicked() {
                        ui.data_mut(|d| d.insert_temp(clipboard_id(), list[i].clone()));
                    }
                    if i + 1 < n && theme::sbtn(ui, "↓").clicked() {
                        mv = Some((i, 1));
                    }
                    if i > 0 && theme::sbtn(ui, "↑").clicked() {
                        mv = Some((i, -1));
                    }
                });
            });
            if let Some((_, _, fields)) = CMDS.iter().find(|c| c.0 == id).map(|c| (c.0, c.1, c.2)) {
                for fd in fields {
                    field_ui(ui, &mut list[i], fd, files);
                }
            }
            let named = match id.as_str() {
                "set_switch" | "toggle_switch" => Some("switch"),
                "set_var" => Some("var"),
                _ => None,
            };
            if let Some(kind) = named {
                theme::row(ui, |ui| known_menu(ui, kind, &mut list[i]["name"]));
            }
            match id.as_str() {
                "if" => {
                    ui.label(RichText::new("Condition").color(theme::BONE2).size(12.0));
                    cond_ui(ui, &mut list[i]["cond"]);
                    ui.label(RichText::new("Then").color(theme::BONE2).size(12.0));
                    sub_list(ui, &mut list[i], "then", files, depth + 1);
                    ui.label(RichText::new("Else").color(theme::BONE2).size(12.0));
                    sub_list(ui, &mut list[i], "else", files, depth + 1);
                }
                "loop" => sub_list(ui, &mut list[i], "commands", files, depth + 1),
                "choice" => {
                    let mut opts: Vec<Value> = list[i]["options"].as_array().cloned().unwrap_or_default();
                    let mut rm: Option<usize> = None;
                    for (k, o) in opts.iter_mut().enumerate() {
                        theme::row(ui, |ui| {
                            ui.label(RichText::new(format!("Option {}", k + 1)).color(theme::BONE2).size(12.0));
                            let mut s = show_val(&o["text"]);
                            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(240.0).hint_text("Text")).changed() {
                                o["text"] = json!(s);
                            }
                            if theme::sbtn(ui, "x").clicked() {
                                rm = Some(k);
                            }
                        });
                        theme::row(ui, |ui| {
                            ui.label(RichText::new("only if").color(theme::BONE3).size(11.0));
                            cond_ui(ui, &mut o["cond"]);
                        });
                        sub_list(ui, o, "commands", files, depth + 1);
                    }
                    if let Some(k) = rm {
                        opts.remove(k);
                    }
                    if theme::sbtn(ui, "+ Option").clicked() {
                        opts.push(json!({"text": "Option", "commands": []}));
                    }
                    list[i]["options"] = json!(opts);
                }
                _ => {}
            }
        });
        ui.add_space(3.0);
    }
    if let Some(i) = del {
        list.remove(i);
    }
    if let Some(i) = dup {
        let c = list[i].clone();
        list.insert(i + 1, c);
    }
    if let Some((i, d)) = mv {
        let j = (i as i32 + d) as usize;
        list.swap(i, j);
    }
    ui.menu_button(if depth == 0 { "+ Add command" } else { "+ Add" }, |ui| {
        egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(240.0).show(ui, |ui| {
            if let Some(copied) = ui.data(|d| d.get_temp::<Value>(clipboard_id())) {
                let name = CMDS.iter().find(|c| copied["c"] == c.0).map_or("command", |c| c.1);
                if crate::theme::btn_any(ui, format!("Paste: {name}")).clicked() {
                    list.push(copied);
                    ui.close();
                }
                ui.separator();
            }
            let have: Vec<String> = ui.data(|d| d.get_temp(egui::Id::unique("kits_have"))).unwrap_or_default();
            for (id, label, _) in CMDS {
                if command_kit(id).is_some_and(|k| !have.iter().any(|h| h == k)) {
                    continue;
                }
                if crate::theme::btn_any(ui, *label).clicked() {
                    let mut v = json!({"c": id});
                    match *id {
                        "if" => {
                            v["cond"] = Value::Null;
                            v["then"] = json!([]);
                            v["else"] = json!([]);
                        }
                        "loop" => v["commands"] = json!([]),
                        "choice" => v["options"] = json!([{"text": "Yes", "commands": []}, {"text": "No", "commands": []}]),
                        "set_var" => {
                            v["op"] = json!("=");
                            v["value"] = json!(0);
                        }
                        "set_switch" => v["value"] = json!(true),
                        _ => {}
                    }
                    list.push(v);
                    ui.close();
                }
            }
        });
    });
}
fn clipboard_id() -> egui::Id {
    egui::Id::unique("kiln_copied_command")
}
fn sub_list(ui: &mut egui::Ui, parent: &mut Value, key: &str, files: &[String], depth: usize) {
    let mut v: Vec<Value> = parent[key].as_array().cloned().unwrap_or_default();
    ui.indent(("sub", key, depth, ui.scope_id()), |ui| cmd_list(ui, &mut v, files, depth));
    parent[key] = json!(v);
}

// ---------------- state
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum HTab {
    Kits,
    Cast,
    Moments,
    Ledger,
    Fire,
    Events,
    Skins,
    Regions,
    Staging,
    Gacha,
    Online,
    Text,
    Project,
    Goals,
    Data,
    Templates,
    Cutscenes,
}
pub(super) struct HubState {
    pub tab: HTab,
    pub sel_kits: HashSet<&'static str>,
    pub cast: Vec<Value>,
    pub moments: Vec<Value>,
    pub fire: Vec<Value>,
    pub cast_sel: usize,
    pub mom_sel: usize,
    pub fire_sel: usize,
    pub dirty: bool,
    pub events: Vec<PathBuf>,
    pub ev_sel: Option<PathBuf>,
    pub ev: Value,
    pub ev_dirty: bool,
    pub history: super::hub_history::EventHistory,
    pub kit: super::kit_editors::KitEditors,
    pub data: super::data_editors::DataEditors,
    pub templates: super::text_tpl::TextTemplates,
    pub cutscenes: super::cutscene_ed::CutsceneEditor,
    pub ledger_rev: u64,
    pub staging: super::scene_def::SceneDefs,
    pub page: usize,
    pub new_ev: String,
    pub ledger: Vec<(String, String, Vec<String>, Vec<String>)>,
    pub ledger_problems: Vec<String>,
    pub job: Option<mpsc::Receiver<String>>,
    pub log: Vec<String>,
    pub files: Vec<String>,
    pub st: super::studio::Studio,
    pub ps: super::projset::ProjSet,
}

fn read_array(p: &Path) -> Vec<Value> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}
fn write_json(p: &Path, v: &Value) -> Result<(), String> {
    let put = || -> std::io::Result<()> {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut temp = p.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        std::fs::write(&temp, serde_json::to_string_pretty(v).unwrap_or_default() + "\n")?;
        std::fs::rename(&temp, p)
    };
    put().map_err(|e| format!("Could not save {}: {e}", p.display()))
}
fn kept(hs: &mut HubState) -> bool {
    if hs.ev_dirty && hs.ev_sel.as_ref().is_some_and(|old| !save_json(old, &hs.ev)) {
        return false;
    }
    hs.ev_dirty = false;
    true
}
pub(super) fn save_json(p: &Path, v: &Value) -> bool {
    static TOLD: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    match write_json(p, v) {
        Ok(()) => true,
        Err(e) => {
            if let Ok(mut told) = TOLD.lock()
                && told.is_none_or(|t| t.elapsed().as_secs() >= 8)
            {
                *told = Some(std::time::Instant::now());
                notify(Level::Error, e);
            }
            false
        }
    }
}
pub(super) fn walk_files_pub(root: &Path, dir: &Path, out: &mut Vec<PathBuf>, exts: &[&str]) {
    walk_files(root, dir, out, exts)
}
fn walk_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>, exts: &[&str]) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            continue;
        }
        if p.is_dir() {
            if p != root.join("builds") {
                walk_files(root, &p, out, exts);
            }
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| exts.contains(&x)) {
            out.push(p);
        }
    }
}

fn collect_unlocks(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            if o.get("c").and_then(|c| c.as_str()) == Some("unlock") {
                if let Some(m) = o.get("moment").and_then(|m| m.as_str()) {
                    out.push(m.to_string());
                }
            }
            for x in o.values() {
                collect_unlocks(x, out);
            }
        }
        Value::Array(a) => {
            for x in a {
                collect_unlocks(x, out);
            }
        }
        _ => {}
    }
}

/// Which events unlock which moment, plus problems (unreachable moments, unknown ids).
pub(super) fn build_ledger(project: &Path, moments: &[Value]) -> (Vec<(String, String, Vec<String>, Vec<String>)>, Vec<String>) {
    let mut files = vec![];
    walk_files(project, &project.join("events"), &mut files, &["json"]);
    walk_files(project, &project.join("kiln"), &mut files, &["json"]);
    let mut sources: HashMap<String, Vec<String>> = HashMap::new();
    let mut unknown = vec![];
    let ids: HashSet<String> = moments.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect();
    for f in files {
        if f.file_name().is_some_and(|n| {
            ["cast.json", "moments.json", "fire.json", "ledger.json", "build.json"].contains(&n.to_string_lossy().as_ref())
        }) {
            continue;
        }
        if let Ok(t) = std::fs::read_to_string(&f) {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                let mut u = vec![];
                collect_unlocks(&v, &mut u);
                let rel = res_path(project, &f);
                for m in u {
                    if !ids.contains(&m) {
                        unknown.push(format!("{rel} unlocks '{m}', which is not in the moments list"));
                    }
                    sources.entry(m).or_default().push(rel.clone());
                }
            }
        }
    }
    let rows = moments
        .iter()
        .map(|m| {
            let id = m["id"].as_str().unwrap_or("").to_string();
            let tags = m["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
            let src = sources.get(&id).cloned().unwrap_or_default();
            (id, m["title"].as_str().unwrap_or("").to_string(), tags, src)
        })
        .collect::<Vec<_>>();
    let mut problems = unknown;
    for (id, _, _, src) in &rows {
        if src.is_empty() {
            problems.push(format!("'{id}' is never unlocked by any event (add an Unlock command)"));
        }
    }
    let mut seen = HashSet::new();
    for (id, ..) in &rows {
        if !seen.insert(id.clone()) {
            problems.push(format!("Duplicate moment id '{id}'"));
        }
        if id.is_empty() {
            problems.push("A moment has no id".into());
        }
    }
    (rows, problems)
}

impl Engine {
    pub(super) fn open_hub(&mut self) {
        let Some(p) = self.project() else { return };
        let kd = p.join("kiln");
        let mut events = vec![];
        walk_files(&p, &p.join("events"), &mut events, &["json"]);
        events.sort();
        let mut files = vec![];
        walk_files(&p, &p, &mut files, &["tscn", "json", "kdlg", "ogg", "wav", "mp3", "png", "webp"]);
        let mut files: Vec<String> = files
            .iter()
            .filter(|f| !f.starts_with(p.join("addons")) && !f.starts_with(p.join(".godot")))
            .map(|f| res_path(&p, f))
            .collect();
        files.sort();
        self.hub = Some(HubState {
            tab: HTab::Kits,
            sel_kits: HashSet::new(),
            cast: read_array(&kd.join("cast.json")),
            moments: read_array(&kd.join("moments.json")),
            fire: read_array(&kd.join("fire.json")),
            cast_sel: 0,
            mom_sel: 0,
            fire_sel: 0,
            dirty: false,
            events,
            ev_sel: None,
            ev: Value::Null,
            ev_dirty: false,
            history: Default::default(),
            kit: Default::default(),
            data: Default::default(),
            templates: Default::default(),
            cutscenes: Default::default(),
            ledger_rev: 0,
            staging: Default::default(),
            page: 0,
            new_ev: String::new(),
            ledger: vec![],
            ledger_problems: vec![],
            job: None,
            log: vec![],
            files,
            st: Default::default(),
            ps: Default::default(),
        });
        if let Some(h) = self.hub.as_mut() {
            if !h.moments.is_empty() {
                let (rows, problems) = build_ledger(&p, &h.moments);
                h.ledger = rows;
                h.ledger_problems = problems;
            }
        }
    }
    fn save_hub(&mut self) {
        let Some(p) = self.project() else { return };
        let Some(h) = &mut self.hub else { return };
        let kd = p.join("kiln");
        if h.dirty {
            let saved = [
                save_json(&kd.join("cast.json"), &json!(h.cast)),
                save_json(&kd.join("moments.json"), &json!(h.moments)),
                save_json(&kd.join("fire.json"), &json!(h.fire)),
            ];
            h.dirty = saved.contains(&false);
        }
        if h.ev_dirty {
            h.ev_dirty = h.ev_sel.as_ref().is_some_and(|f| !save_json(f, &h.ev));
        }
    }

    pub(super) fn hub_ui(&mut self, ctx: &egui::Context, embed: Option<&mut egui::Ui>) {
        let Some(proj) = self.project() else { return };
        let Some(mut hs) = self.hub.take() else { return };
        let mut open = true;
        let mut do_save = false;
        let mut try_event: Option<PathBuf> = None;
        let embedded = embed.is_some();
        let station = self.xf.station;
        if let Some(rx) = &hs.job {
            while let Ok(l) = rx.try_recv() {
                hs.log.push(l);
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        let heat = self.xf.heat.clone();
        hs.ps.g.host_ready = self.host.as_ref().is_some_and(|h| h.is_ready());
        let mut body = |ui: &mut egui::Ui| {
            theme::row(ui, |ui| {
                if !embedded {
                    let wide = (ui.available_width() - 120.0).max(160.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(wide);
                        ui.horizontal_wrapped(|ui| {
                            for (tab, label, tip) in [
                                (HTab::Kits, "Plugins", "Switch plugins on for this project: the engine is blank until you do"),
                                (HTab::Cast, "Cast", "Characters"),
                                (HTab::Moments, "Moments", "CGs, scenes and replays"),
                                (HTab::Ledger, "Ledger", "What unlocks what"),
                                (HTab::Fire, "Build", "Build profiles"),
                                (HTab::Events, "Events", "Event command lists"),
                                (HTab::Skins, "Text boxes", "Looks for the dialogue box"),
                                (HTab::Regions, "Areas", "Paint censor and touch areas on a picture"),
                                (HTab::Staging, "Animated", "Scene player files: stages, voices, sounds"),
                                (HTab::Gacha, "Gacha", "Banners, pity and odds"),
                                (HTab::Online, "Online", "Server, accounts, cloud saves"),
                                (HTab::Text, "Text", "Translations"),
                                (HTab::Project, "Project", "Input actions, autoloads, layer names"),
                                (HTab::Goals, "Goals", "Achievements"),
                                (HTab::Data, "Data", "Items, battles, quests, people, time, music"),
                                (HTab::Templates, "Templates", "Text templates: try lines, find problems"),
                                (HTab::Cutscenes, "Cutscenes", "Timeline editor for cutscenes"),
                            ] {
                                ui.selectable_value(&mut hs.tab, tab, label).on_hover_text(tip);
                            }
                        });
                    });
                } else {
                    match station {
                        super::forge::Station::Systems => {
                            let has = |id: &str| kit_state(&proj, id) == "Installed";
                            let mut tabs: Vec<(HTab, &str, &str)> = vec![
                                (HTab::Project, "Project", "Input actions, autoloads, layer names"),
                                (HTab::Kits, "Packages", "Optional packages for this project"),
                            ];
                            if has("ui") {
                                tabs.push((HTab::Skins, "Text boxes", "Looks for the dialogue box"));
                            }
                            if has("scene_player") {
                                tabs.push((HTab::Staging, "Animated scenes", "Scene player files: stages, voices, sounds"));
                            }
                            if has("censor") || has("scene_player") {
                                tabs.push((HTab::Regions, "Areas", "Paint censor and touch areas on a picture"));
                            }
                            if has("gacha") {
                                tabs.push((HTab::Gacha, "Gacha", "Banners, pity and odds"));
                            }
                            if has("online") {
                                tabs.push((HTab::Online, "Online", "Server, accounts, cloud saves"));
                            }
                            if has("i18n") {
                                tabs.push((HTab::Text, "Translations", "Every line of text, per language"));
                            }
                            if has("achievements") {
                                tabs.push((HTab::Goals, "Achievements", "Goals that unlock by themselves"));
                            }
                            if has("cutscene") {
                                tabs.push((HTab::Cutscenes, "Cutscenes", "Camera, lines, sounds and poses on a timeline"));
                            }
                            if has("text") {
                                tabs.push((HTab::Templates, "Text templates", "Try lines with sample values and find problems"));
                            }
                            if !super::data_editors::DataEditors::available(&proj).is_empty() {
                                tabs.push((HTab::Data, "Game data", "Items, battles, quests, people, time, music"));
                            }
                            if !tabs.iter().any(|t| t.0 == hs.tab) {
                                hs.tab = HTab::Project;
                            }
                            theme::segmented(ui, &mut hs.tab, &tabs);
                        }
                        other => {
                            hs.tab = match other {
                                super::forge::Station::Cast => HTab::Cast,
                                super::forge::Station::Moments => HTab::Moments,
                                super::forge::Station::Flow => HTab::Events,
                                super::forge::Station::Ledger => HTab::Ledger,
                                super::forge::Station::Fire => HTab::Fire,
                                _ => hs.tab,
                            };
                            let (name, tip) = super::forge::STATIONS.iter().find(|x| x.0 == other).map(|x| (x.1, x.2)).unwrap_or(("", ""));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(name).size(22.0).strong().color(theme::BONE));
                                ui.label(RichText::new(tip).size(12.0).color(theme::BONE3));
                            });
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    crate::theme::enabled_group(ui, hs.dirty || hs.ev_dirty, "There is nothing to save", |ui| {
                        if theme::primary_button(ui, "", "Save changes", "Write the JSON files in the project").clicked() {
                            do_save = true;
                        }
                    });
                });
            });
            ui.separator();
            if !embedded {
                ui.set_min_size(egui::vec2(840.0, 480.0));
            }
            match hs.tab {
                HTab::Kits => {
                    let mut install = false;
                    let mut plug_changed = false;
                    let mut sample: Option<String> = None;
                    let mut remove: Option<&'static str> = None;
                    theme::row(ui, |ui| {
                        if theme::primary_button(ui, "", "Install / update selected", "Copies the files and registers the autoloads")
                            .clicked()
                        {
                            install = true;
                        }
                        if theme::quiet_button(ui, "Select all", "").clicked() {
                            hs.sel_kits = KITS.iter().map(|k| k.0).collect();
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("hub_kits")
                        .max_height(ui.available_height().max(240.0) - 8.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let ready: Vec<(&str, &str)> =
                                KITS.iter().filter(|k| proj.join(super::kit_samples::path(k.0)).is_file()).map(|k| (k.0, k.1)).collect();
                            if !ready.is_empty() {
                                theme::section(ui, "How to use: open a sample, then press Play this scene");
                                ui.horizontal_wrapped(|ui| {
                                    for (kit, title) in ready {
                                        if crate::theme::btn_any(ui, format!("{title} sample")).clicked() {
                                            sample = Some(format!("res://{}", super::kit_samples::path(kit)));
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                            }
                            kit_cards(ui, &proj, &mut hs.sel_kits, &mut remove);
                            if super::plugins::ui(ui, &mut self.xf.plug, &proj) {
                                plug_changed = true;
                            }
                        });
                    if plug_changed {
                        self.scan_files();
                    }
                    if let Some(scene) = sample {
                        crate::tabs::mailbox::post("engine_scene", "open", scene);
                    }
                    if install {
                        match install_kits(&proj, &hs.sel_kits) {
                            Ok(_) => {
                                notify(Level::Success, "Plugins added. Each has a sample scene: open “How to use” below to try it");
                                self.scan_files();
                            }
                            Err(e) => notify(Level::Error, e),
                        }
                    }
                    if let Some(k) = remove {
                        let _ = remove_kit(&proj, k);
                        notify(Level::Info, "Removed. Other kits that depend on it may stop working.");
                    }
                }
                HTab::Cast => {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Pick a character on the left.");
                    theme::row(ui, |ui| {
                        ui.vertical(|ui| { ui.set_width(180.0); for (i, c) in hs.cast.clone().iter().enumerate() { if ui.selectable_label(hs.cast_sel == i, c["name"].as_str().filter(|s| !s.is_empty()).or(c["id"].as_str()).unwrap_or("(new)")).clicked() { hs.cast_sel = i; } } if crate::theme::btn(ui, "+ Character").clicked() { hs.cast.push(json!({"id": format!("char{}", hs.cast.len() + 1), "name": "New character", "color": "#ff7a2e", "portraits": {"default": ""}})); hs.cast_sel = hs.cast.len() - 1; hs.dirty = true; } });
                        ui.separator();
                        if hs.cast.is_empty() {
                            ui.vertical(|ui| {
                                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "No characters yet.");
                            });
                        }
                        let sel = hs.cast_sel.min(hs.cast.len().saturating_sub(1));
                        let files = hs.files.clone();
                        let mut del = false;
                        if let Some(c) = hs.cast.get_mut(sel) {
                            ui.vertical(|ui| {
                                let mut ch = false;
                                for (k, l) in [
                                    ("id", "Id (used in events)"),
                                    ("name", "Name shown"),
                                    ("voice", "Voice bank folder"),
                                    ("notes", "Notes"),
                                ] {
                                    theme::row(ui, |ui| {
                                        crate::forge_ui::left_label(ui, l, 150.0, theme::ROW_H, theme::BONE2);
                                        let mut s = show_val(&c[k]);
                                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(260.0)).changed() {
                                            c[k] = json!(s);
                                            ch = true;
                                        }
                                    });
                                }
                                theme::row(ui, |ui| {
                                    crate::forge_ui::left_label(ui, "Name colour", 150.0, theme::ROW_H, theme::BONE2);
                                    let hex = show_val(&c["color"]);
                                    let col = Color32::from_hex(&hex).unwrap_or(theme::EMBER);
                                    let mut rgba = col.to_array();
                                    let mut f = [rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0];
                                    if ui.color_edit_button_rgb(&mut f).changed() {
                                        rgba = [(f[0] * 255.0) as u8, (f[1] * 255.0) as u8, (f[2] * 255.0) as u8, 255];
                                        c["color"] = json!(format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2]));
                                        ch = true;
                                    }
                                });
                                theme::section(ui, "Portraits (expression: picture)");
                                let mut ports: Vec<(String, String)> = c["portraits"]
                                    .as_object()
                                    .map(|o| o.iter().map(|(k, v)| (k.clone(), show_val(v))).collect())
                                    .unwrap_or_default();
                                let mut rm: Option<usize> = None;
                                let mut pch = false;
                                for (i, (k, v)) in ports.iter_mut().enumerate() {
                                    theme::row(ui, |ui| {
                                        pch |= ui.add(egui::TextEdit::singleline(k).desired_width(100.0)).changed();
                                        pch |= ui.add(egui::TextEdit::singleline(v).desired_width(300.0)).changed();
                                        ui.menu_button("…", |ui| {
                                            egui::ScrollArea::vertical().max_height(220.0).min_scrolled_height(220.0).show(ui, |ui| {
                                                for p in files
                                                    .iter()
                                                    .filter(|p| p.ends_with(".png") || p.ends_with(".webp") || p.ends_with(".tscn"))
                                                {
                                                    if crate::theme::btn_any(ui, p).clicked() {
                                                        *v = p.clone();
                                                        pch = true;
                                                        ui.close();
                                                    }
                                                }
                                            });
                                        });
                                        if theme::sbtn(ui, "x").clicked() {
                                            rm = Some(i);
                                        }
                                    });
                                }
                                if let Some(i) = rm {
                                    ports.remove(i);
                                    pch = true;
                                }
                                if theme::sbtn(ui, "+ Expression").clicked() {
                                    ports.push((format!("mood{}", ports.len() + 1), String::new()));
                                    pch = true;
                                }
                                if pch {
                                    let mut o = serde_json::Map::new();
                                    for (k, v) in ports {
                                        o.insert(k, json!(v));
                                    }
                                    c["portraits"] = Value::Object(o);
                                    ch = true;
                                }
                                {
                                    let files = hs.files.clone();
                                    let before = c.clone();
                                    super::data_editors::edit_fields(ui, c, super::data_editors::CAST_EXTRA, &files);
                                    if *c != before {
                                        ch = true;
                                    }
                                }
                                if crate::theme::btn(ui, "Make a character scene").on_hover_text("characters/<id>.tscn: a walking NPC with its picture, a collision shape and a talk event, ready to drop into a map").clicked() {
                                    match character_scene(&proj, c) {
                                        Ok(path) => crate::tabs::notify(crate::tabs::Level::Info, format!("Made {}", path.display())),
                                        Err(e) => crate::tabs::notify(crate::tabs::Level::Error, e),
                                    }
                                }
                                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete this character").color(crate::theme::DANGER)).clicked() {
                                    del = true;
                                }
                                if ch {
                                    hs.dirty = true;
                                }
                            });
                        }
                        if del && sel < hs.cast.len() {
                            hs.cast.remove(sel);
                            hs.dirty = true;
                        }
                    });
                }
                HTab::Moments => {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Pick a moment on the left. Events unlock it by its id.");
                    egui::CollapsingHeader::new("Pictures: optimise, thumbnails, atlas").default_open(false).show(ui, |ui| {
                        super::pictures::ui(ui, &mut self.xf.pics, &proj);
                    });
                    theme::row(ui, |ui| {
                        ui.vertical(|ui| { ui.set_width(200.0); egui::ScrollArea::vertical().id_salt("hub_moms").min_scrolled_height(300.0).max_height(420.0).show(ui, |ui| { for (i, m) in hs.moments.clone().iter().enumerate() { if ui.selectable_label(hs.mom_sel == i, format!("{}  {}", m["id"].as_str().unwrap_or(""), m["title"].as_str().unwrap_or(""))).clicked() { hs.mom_sel = i; } } }); if crate::theme::btn(ui, "+ Moment").clicked() { hs.moments.push(json!({"id": format!("moment_{}", hs.moments.len() + 1), "title": "New moment", "kind": "events", "path": "", "tags": [], "rarity": "common"})); hs.mom_sel = hs.moments.len() - 1; hs.dirty = true; } });
                        ui.separator();
                        let sel = hs.mom_sel.min(hs.moments.len().saturating_sub(1));
                        let files = hs.files.clone();
                        let (mut del, mut up, mut down) = (false, false, false);
                        let n = hs.moments.len();
                        if let Some(m) = hs.moments.get_mut(sel) {
                            ui.vertical(|ui| {
                                let mut ch = false;
                                for (k, l) in [
                                    ("id", "Id (used by Unlock commands)"),
                                    ("title", "Title"),
                                    ("rarity", "Rarity"),
                                    ("tier", "Patreon tier"),
                                ] {
                                    theme::row(ui, |ui| {
                                        crate::forge_ui::left_label(ui, l, 180.0, theme::ROW_H, theme::BONE2);
                                        let mut s = show_val(&m[k]);
                                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(240.0)).changed() {
                                            m[k] = json!(s);
                                            ch = true;
                                        }
                                    });
                                }
                                theme::row(ui, |ui| {
                                    crate::forge_ui::left_label(ui, "Kind", 180.0, theme::ROW_H, theme::BONE2);
                                    let cur = show_val(&m["kind"]);
                                    egui::ComboBox::from_id_salt("mom_kind")
                                        .selected_text(if cur.is_empty() { "scene".into() } else { cur.clone() })
                                        .show_ui(ui, |ui| {
                                            for k in ["scene", "events", "dialogue", "image"] {
                                                if ui.selectable_label(cur == k, k).clicked() {
                                                    m["kind"] = json!(k);
                                                    ch = true;
                                                }
                                            }
                                        });
                                });
                                for (k, l) in [
                                    ("path", "Scene / event file / .kdlg"),
                                    ("thumb", "Thumbnail picture"),
                                    ("graph", "Dialogue graph (dialogue only)"),
                                ] {
                                    theme::row(ui, |ui| {
                                        crate::forge_ui::left_label(ui, l, 180.0, theme::ROW_H, theme::BONE2);
                                        let mut s = show_val(&m[k]);
                                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(300.0)).changed() {
                                            m[k] = json!(s);
                                            ch = true;
                                        }
                                        ui.menu_button("…", |ui| {
                                            egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(240.0).show(ui, |ui| {
                                                for p in &files {
                                                    if crate::theme::btn_any(ui, p).clicked() {
                                                        m[k] = json!(p);
                                                        ch = true;
                                                        ui.close();
                                                    }
                                                }
                                            });
                                        });
                                    });
                                }
                                theme::row(ui, |ui| {
                                    crate::forge_ui::left_label(ui, "Content tags (comma)", 180.0, theme::ROW_H, theme::BONE2);
                                    let mut s = m["tags"]
                                        .as_array()
                                        .map(|a| a.iter().filter_map(|t| t.as_str()).collect::<Vec<_>>().join(", "))
                                        .unwrap_or_default();
                                    if ui
                                        .add(egui::TextEdit::singleline(&mut s).desired_width(300.0).hint_text("romance, explicit, ..."))
                                        .changed()
                                    {
                                        m["tags"] = json!(s.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>());
                                        ch = true;
                                    }
                                });
                                {
                                    let before = m.clone();
                                    super::data_editors::edit_fields(ui, m, super::data_editors::MOMENT_EXTRA, &files);
                                    if *m != before {
                                        ch = true;
                                    }
                                }
                                theme::section(ui, "Censor variants (build profiles with a censor mode use these)");
                                let mut vars: Vec<(String, String)> = m["variants"]
                                    .as_object()
                                    .map(|o| o.iter().map(|(k, v)| (k.clone(), show_val(v))).collect())
                                    .unwrap_or_default();
                                let mut rm: Option<usize> = None;
                                let mut vch = false;
                                for (i, (k, v)) in vars.iter_mut().enumerate() {
                                    theme::row(ui, |ui| {
                                        vch |= ui.add(egui::TextEdit::singleline(k).desired_width(90.0).hint_text("mosaic")).changed();
                                        vch |= ui.add(egui::TextEdit::singleline(v).desired_width(320.0)).changed();
                                        if theme::sbtn(ui, "x").clicked() {
                                            rm = Some(i);
                                        }
                                    });
                                }
                                if let Some(i) = rm {
                                    vars.remove(i);
                                    vch = true;
                                }
                                if theme::sbtn(ui, "+ Variant").clicked() {
                                    vars.push(("mosaic".into(), String::new()));
                                    vch = true;
                                }
                                if vch {
                                    let mut o = serde_json::Map::new();
                                    for (k, v) in vars {
                                        o.insert(k, json!(v));
                                    }
                                    m["variants"] = Value::Object(o);
                                    ch = true;
                                }
                                theme::row(ui, |ui| {
                                    if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER))
                                        .clicked()
                                    {
                                        del = true;
                                    }
                                    if sel > 0 && crate::theme::btn(ui, "Move up").clicked() {
                                        up = true;
                                    }
                                    if sel + 1 < n && crate::theme::btn(ui, "Move down").clicked() {
                                        down = true;
                                    }
                                });
                                if ch {
                                    hs.dirty = true;
                                }
                            });
                        }
                        if del && sel < hs.moments.len() {
                            hs.moments.remove(sel);
                            hs.dirty = true;
                        }
                        if up {
                            hs.moments.swap(sel, sel - 1);
                            hs.mom_sel = sel - 1;
                            hs.dirty = true;
                        }
                        if down {
                            hs.moments.swap(sel, sel + 1);
                            hs.mom_sel = sel + 1;
                            hs.dirty = true;
                        }
                    });
                }
                HTab::Ledger => {
                    if embedded {
                        if (hs.ledger.is_empty() || hs.ledger_rev != self.xf.x.watch_rev) && !hs.moments.is_empty() {
                            hs.ledger_rev = self.xf.x.watch_rev;
                            let (r, p) = build_ledger(&proj, &hs.moments);
                            hs.ledger = r;
                            hs.ledger_problems = p;
                        }
                        if let Some(i) = super::forge::wall(ui, &hs, &proj, &heat) {
                            hs.tab = HTab::Moments;
                            hs.mom_sel =
                                hs.moments.iter().position(|m| m["id"].as_str() == hs.ledger.get(i).map(|r| r.0.as_str())).unwrap_or(0);
                        }
                        ui.add_space(6.0);
                        egui::CollapsingHeader::new("The list and its problems").default_open(false).show(ui, |ui| {
                            ui.label(RichText::new(format!("{} problem(s)", hs.ledger_problems.len())).color(theme::BONE3));
                            for p in &hs.ledger_problems {
                                ui.label(RichText::new(format!("▲ {p}")).color(crate::theme::WARN).size(12.0));
                            }
                        });
                    } else {
                        let rev = self.xf.x.watch_rev;
                        theme::row(ui, |ui| {
                            if (hs.ledger.is_empty() || hs.ledger_rev != rev) && !hs.moments.is_empty() {
                                hs.ledger_rev = rev;
                                let (r, p) = build_ledger(&proj, &hs.moments);
                                hs.ledger = r;
                                hs.ledger_problems = p;
                            }
                            if theme::quiet_button(ui, "Write kiln/ledger.json", "Save the generated ledger").clicked() {
                                let arr: Vec<Value> = hs
                                    .ledger
                                    .iter()
                                    .map(|(id, t, tags, src)| json!({"id": id, "title": t, "tags": tags, "sources": src}))
                                    .collect();
                                if save_json(&proj.join("kiln").join("ledger.json"), &json!(arr)) {
                                    notify(Level::Success, "Wrote kiln/ledger.json");
                                }
                            }
                        });
                        if !hs.ledger_problems.is_empty() {
                            theme::section(
                                ui,
                                &format!("{} problem{}", hs.ledger_problems.len(), if hs.ledger_problems.len() == 1 { "" } else { "s" }),
                            );
                            for p in &hs.ledger_problems {
                                ui.label(RichText::new(format!("▲ {p}")).color(crate::theme::WARN).size(12.0));
                            }
                        }
                        theme::section(ui, "Moments");
                        egui::ScrollArea::vertical().id_salt("hub_ledger").max_height(300.0).show(ui, |ui| {
                            for (id, t, tags, src) in &hs.ledger {
                                theme::row(ui, |ui| {
                                    ui.add_sized(
                                        [140.0, theme::ROW_H],
                                        egui::Label::new(RichText::new(id).monospace().color(theme::EMBER_HI).size(12.0)),
                                    );
                                    ui.add_sized([150.0, theme::ROW_H], egui::Label::new(RichText::new(t).size(12.0)));
                                    ui.add_sized(
                                        [150.0, theme::ROW_H],
                                        egui::Label::new(RichText::new(tags.join(", ")).color(theme::BONE3).size(11.0)),
                                    );
                                    ui.label(
                                        RichText::new(if src.is_empty() { "never unlocked".to_string() } else { src.join(", ") })
                                            .color(if src.is_empty() { crate::theme::WARN } else { theme::BONE2 })
                                            .size(11.0),
                                    );
                                });
                            }
                        });
                    }
                }
                HTab::Fire => {
                    super::desk_export::ui(ui, &mut self.xf.desk, &proj, ctx);
                    if std::mem::take(&mut self.xf.desk.start_asked) {
                        self.save_changed_scripts();
                        if !self.compile_all() {
                            self.fix_errors_first();
                        } else if self.host.as_ref().is_some_and(|h| h.is_ready())
                            && self.scene.as_ref().is_some_and(|s| s.dirty && s.path.starts_with("res://"))
                        {
                            self.call("save", json!([]), Rk::SavedExport);
                        } else {
                            self.xf.desk.start(&proj, ctx);
                        }
                    }
                    if kit_state(&proj, "mods") != "Not installed" {
                        super::mod_tools::ui(ui, &proj);
                    }
                    if embedded {
                        self.budget_card(ui, &proj);
                    }
                    let presets = crate::tabs::projects::core::godot_presets(&proj);
                    let busy = hs.job.is_some();
                    let mut fire_idx: Option<usize> = None;
                    let tags_all: Vec<String> = {
                        let mut t: Vec<String> = hs
                            .moments
                            .iter()
                            .flat_map(|m| m["tags"].as_array().cloned().unwrap_or_default())
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect();
                        t.sort();
                        t.dedup();
                        t
                    };
                    let fold = ui.scope_id().with("fold_profiles");
                    let mut profiles_open: bool = ui.data_mut(|d| d.get_temp::<bool>(fold)).unwrap_or(false);
                    crate::forge_ui::slab_fold(ui, &mut profiles_open, "Advanced: release profiles", "", "export", |ui| {
                        theme::row(ui, |ui| {
                            ui.vertical(|ui| { ui.set_width(170.0); for (i, p) in hs.fire.clone().iter().enumerate() { if ui.selectable_label(hs.fire_sel == i, p["name"].as_str().unwrap_or("profile")).clicked() { hs.fire_sel = i; } } if crate::theme::btn(ui, "+ Profile").clicked() { hs.fire.push(json!({"name": format!("profile{}", hs.fire.len() + 1), "preset": "", "exclude_tags": [], "censor": "none", "languages": ["en"], "tier": ""})); hs.fire_sel = hs.fire.len() - 1; hs.dirty = true; } });
                            ui.separator();
                            let sel = hs.fire_sel.min(hs.fire.len().saturating_sub(1));
                            let mut del = false;
                            if let Some(p) = hs.fire.get_mut(sel) {
                                ui.vertical(|ui| {
                                    let mut ch = false;
                                    for (k, l) in [("name", "Profile name"), ("tier", "Patreon tier (info)")] {
                                        theme::row(ui, |ui| {
                                            crate::forge_ui::left_label(ui, l, 170.0, theme::ROW_H, theme::BONE2);
                                            let mut s = show_val(&p[k]);
                                            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(220.0)).changed() {
                                                p[k] = json!(s);
                                                ch = true;
                                            }
                                        });
                                    }
                                    theme::row(ui, |ui| {
                                        crate::forge_ui::left_label(ui, "Export preset", 170.0, theme::ROW_H, theme::BONE2);
                                        let cur = show_val(&p["preset"]);
                                        egui::ComboBox::from_id_salt("fire_preset")
                                            .selected_text(if cur.is_empty() { "choose".into() } else { cur.clone() })
                                            .show_ui(ui, |ui| {
                                                for pr in &presets {
                                                    if ui
                                                        .selectable_label(cur == pr.name, format!("{} ({})", pr.name, pr.platform))
                                                        .clicked()
                                                    {
                                                        p["preset"] = json!(pr.name);
                                                        ch = true;
                                                    }
                                                }
                                            });
                                    });
                                    theme::row(ui, |ui| {
                                        crate::forge_ui::left_label(ui, "Censor mode", 170.0, theme::ROW_H, theme::BONE2);
                                        let cur = show_val(&p["censor"]);
                                        egui::ComboBox::from_id_salt("fire_censor")
                                            .selected_text(if cur.is_empty() { "none".into() } else { cur.clone() })
                                            .show_ui(ui, |ui| {
                                                for k in ["none", "mosaic", "bars", "blur", "light"] {
                                                    if ui.selectable_label(cur == k, k).clicked() {
                                                        p["censor"] = json!(k);
                                                        ch = true;
                                                    }
                                                }
                                            });
                                    });
                                    theme::row(ui, |ui| {
                                        crate::forge_ui::left_label(ui, "Languages (comma)", 170.0, theme::ROW_H, theme::BONE2);
                                        let mut s = p["languages"]
                                            .as_array()
                                            .map(|a| a.iter().filter_map(|t| t.as_str()).collect::<Vec<_>>().join(", "))
                                            .unwrap_or_default();
                                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(220.0)).changed() {
                                            p["languages"] =
                                                json!(s.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>());
                                            ch = true;
                                        }
                                    });
                                    for (k, l) in [
                                        ("version", "Version"),
                                        ("patch_from", "Patch on top of profile"),
                                        ("itch", "itch.io target (user/game)"),
                                        ("steam_app", "Steam app id"),
                                        ("steam_depot", "Steam depot id"),
                                    ] {
                                        theme::row(ui, |ui| {
                                            crate::forge_ui::left_label(ui, l, 170.0, theme::ROW_H, theme::BONE2);
                                            let mut s = show_val(&p[k]);
                                            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(220.0)).changed() {
                                                p[k] = json!(s);
                                                ch = true;
                                            }
                                        });
                                    }
                                    theme::row(ui, |ui| {
                                        let mut dbg = p["debug"].as_bool().unwrap_or(false);
                                        if crate::forge_ui::toggle(
                                            ui,
                                            &mut dbg,
                                            "Debug build",
                                            "Keeps the debugger and error messages in the build",
                                        ) {
                                            p["debug"] = json!(dbg);
                                            ch = true;
                                        }
                                        let cur = p["pack"].as_str().unwrap_or("").to_string();
                                        egui::ComboBox::from_id_salt("fire_pack")
                                            .selected_text(match cur.as_str() {
                                                "pck" => "PCK only",
                                                "zip" => "ZIP only",
                                                _ => "Full build",
                                            })
                                            .show_ui(ui, |ui| {
                                                for (k, l) in [("", "Full build"), ("pck", "PCK only"), ("zip", "ZIP only")] {
                                                    if ui.selectable_label(cur == k, l).clicked() {
                                                        p["pack"] = json!(k);
                                                        ch = true;
                                                    }
                                                }
                                            });
                                    });
                                    theme::row(ui, |ui| {
                                        let mut z = p["zip"].as_bool().unwrap_or(false);
                                        if crate::forge_ui::toggle(ui, &mut z, "Zip the build", "") {
                                            p["zip"] = json!(z);
                                            ch = true;
                                        }
                                        let mut pl = p["per_language"].as_bool().unwrap_or(false);
                                        if crate::forge_ui::toggle(ui, &mut pl, "One build per language", "") {
                                            p["per_language"] = json!(pl);
                                            ch = true;
                                        }
                                    });
                                    ui.label(
                                        RichText::new("Changelog (goes into CHANGELOG.txt in the build):").color(theme::BONE2).size(12.0),
                                    );
                                    {
                                        let mut s = show_val(&p["notes"]);
                                        if ui.add(egui::TextEdit::multiline(&mut s).desired_rows(3).desired_width(380.0)).changed() {
                                            p["notes"] = json!(s);
                                            ch = true;
                                        }
                                    }
                                    theme::row(ui, |ui| {
                                        let (v, ok) = super::export::templates_ready();
                                        ui.label(
                                            RichText::new(match (&v, ok) {
                                                (Some(v), true) => format!("templates {v} ready"),
                                                (Some(v), false) => format!("templates for {v} missing"),
                                                _ => "export tool not found".into(),
                                            })
                                            .color(if ok { theme::BONE3 } else { crate::theme::WARN })
                                            .size(12.0),
                                        );
                                        let mut pick = None;
                                        let desktop = v.as_deref() == Some(super::export::KILN_TEMPLATES_VERSION);
                                        if desktop
                                            && !ok
                                            && !busy
                                            && crate::theme::btn(ui, "Download for Linux and Windows (138 MB)").clicked()
                                        {
                                            pick = Some(false);
                                        }
                                        let full = v.as_deref().is_some_and(super::export::has_all_templates);
                                        if v.is_some()
                                            && !full
                                            && !busy
                                            && crate::theme::btn(ui, "All templates, with web and Android (1 GB)").clicked()
                                        {
                                            pick = Some(true);
                                        }
                                        if let Some(all) = pick {
                                            let (tx, rx) = mpsc::channel();
                                            hs.job = Some(rx);
                                            hs.log.clear();
                                            let ctx2 = ctx.clone();
                                            std::thread::spawn(move || {
                                                let _working = crate::tabs::working("Building");
                                                let log = |l: String| {
                                                    let _ = tx.send(l);
                                                    ctx2.request_repaint();
                                                };
                                                let done = if all {
                                                    super::export::install_templates(&log)
                                                } else {
                                                    super::export::install_kiln_templates(&log, &|_| {})
                                                };
                                                match done {
                                                    Ok(m) => log(format!("DONE {m}")),
                                                    Err(e) => log(format!("FAILED {e}")),
                                                }
                                            });
                                        }
                                    });
                                    ui.collapsing("Store art and history", |ui| {
                                        super::store::checks_ui(ui, &proj, "Steam store art (in store/steam)", super::store::STEAM);
                                        super::store::checks_ui(ui, &proj, "itch.io page art (in store/itch)", super::store::ITCH);
                                        theme::section(ui, "Build history");
                                        super::store::history_ui(ui, &proj);
                                        let app = show_val(&p["steam_app"]);
                                        if !app.is_empty() {
                                            theme::row(ui, |ui| {
                                                let uid = ui.scope_id().with("steam_user");
                                                let mut user: String = ui.data_mut(|d| d.get_temp::<String>(uid)).unwrap_or_default();
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut user).hint_text("Steam account").desired_width(140.0),
                                                );
                                                ui.data_mut(|d| d.insert_temp(uid, user.clone()));
                                                if ui
                                                    .add_enabled(!busy, egui::Button::new("Upload to Steam"))
                                                    .on_disabled_hover_text("Wait until the current job is done")
                                                    .clicked()
                                                {
                                                    let (tx, rx) = mpsc::channel();
                                                    hs.job = Some(rx);
                                                    hs.log.clear();
                                                    let (p2, app2, ctx2) = (proj.clone(), app.clone(), ctx.clone());
                                                    std::thread::spawn(move || {
                                                        let _working = crate::tabs::working("Building");
                                                        let log = |l: String| {
                                                            let _ = tx.send(l);
                                                            ctx2.request_repaint();
                                                        };
                                                        match super::store::steam_upload(&p2, &app2, &user, &log) {
                                                            Ok(m) => log(format!("DONE {m}")),
                                                            Err(e) => log(format!("FAILED {e}")),
                                                        }
                                                    });
                                                }
                                            });
                                        }
                                    });
                                    ui.label(RichText::new("Leave out moments with these tags:").color(theme::BONE2).size(12.0));
                                    ui.horizontal_wrapped(|ui| {
                                        let mut ex: Vec<String> = p["exclude_tags"]
                                            .as_array()
                                            .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                                            .unwrap_or_default();
                                        for t in &tags_all {
                                            let mut on = ex.contains(t);
                                            if ui.checkbox(&mut on, t).changed() {
                                                if on {
                                                    ex.push(t.clone());
                                                } else {
                                                    ex.retain(|x| x != t);
                                                }
                                                p["exclude_tags"] = json!(ex);
                                                ch = true;
                                            }
                                        }
                                        if tags_all.is_empty() {
                                            ui.label(RichText::new("No tags yet: add them in Moments.").color(theme::BONE3).size(11.0));
                                        }
                                    });
                                    theme::row(ui, |ui| {
                                        crate::theme::enabled_group(
                                            ui,
                                            !busy && !show_val(&p["preset"]).is_empty(),
                                            "Pick a preset, and wait for any running build",
                                            |ui| {
                                                if theme::primary_button(
                                                    ui,
                                                    "",
                                                    "Build",
                                                    "Stage a copy of the project for this profile and export it with Godot",
                                                )
                                                .clicked()
                                                {
                                                    fire_idx = Some(sel);
                                                }
                                            },
                                        );
                                        if crate::theme::btn_any(
                                            ui,
                                            eframe::egui::RichText::new("Delete profile").color(crate::theme::DANGER),
                                        )
                                        .clicked()
                                        {
                                            del = true;
                                        }
                                    });
                                    if ch {
                                        hs.dirty = true;
                                    }
                                });
                            }
                            if hs.fire.is_empty() {
                                ui.vertical(|ui| {
                            ui.add_space(6.0);
                            ui.label(RichText::new("No build profile yet").size(16.0).color(theme::BONE));
                            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Add a profile, give it an export preset, then press Build.");
                            ui.add_space(6.0);
                            if theme::primary_button(ui, "", "Add a profile", "Make the first build profile").clicked() { hs.fire.push(json!({"name": "profile1", "preset": "", "exclude_tags": [], "censor": "none", "languages": ["en"], "tier": ""})); hs.fire_sel = 0; hs.dirty = true; }
                        });
                            }
                            if del && sel < hs.fire.len() {
                                hs.fire.remove(sel);
                                hs.dirty = true;
                            }
                        });
                    });
                    ui.data_mut(|d| d.insert_temp(fold, profiles_open));
                    {
                        let id = ui.scope_id().with("fold_web");
                        let mut open: bool = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                        crate::forge_ui::slab_fold(ui, &mut open, "Web hosting", "Page, website and hosting files", "globe", |ui| {
                            super::web::ui(ui, &mut self.xf.web, &proj, ctx);
                        });
                        ui.data_mut(|d| d.insert_temp(id, open));
                    }
                    {
                        let id = ui.scope_id().with("fold_presets");
                        let mut open: bool = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                        crate::forge_ui::slab_fold(ui, &mut open, "Export presets", "One for each platform you ship to", "export", |ui| {
                            if let Some((old, new)) = super::presets_ed::ui(ui, &proj) {
                                for p in hs.fire.iter_mut() {
                                    if p["preset"].as_str() == Some(old.as_str()) {
                                        p["preset"] = json!(new);
                                    }
                                }
                                hs.dirty = true;
                            }
                        });
                        ui.data_mut(|d| d.insert_temp(id, open));
                    }
                    if fire_idx.is_some() {
                        self.save_changed_scripts();
                    }
                    let fire_idx = if fire_idx.is_some() && !self.compile_all() {
                        self.fix_errors_first();
                        None
                    } else {
                        fire_idx
                    };
                    if let Some(i) = fire_idx {
                        self.save_hub_data(&proj, &hs);
                        let (tx, rx) = mpsc::channel();
                        hs.job = Some(rx);
                        hs.log.clear();
                        let profile = hs.fire[i].clone();
                        let moments = hs.moments.clone();
                        let proj2 = proj.clone();
                        let ctx2 = ctx.clone();
                        std::thread::spawn(move || {
                            let _working = crate::tabs::working("Building");
                            let log = |l: String| {
                                let _ = tx.send(l);
                                ctx2.request_repaint();
                            };
                            match fire_profile(&proj2, &profile, &moments, &log) {
                                Ok(out) => log(format!("DONE {}", out.display())),
                                Err(e) => log(format!("FAILED {e}")),
                            }
                        });
                    }
                    if hs.log.last().is_some_and(|l| l.starts_with("DONE") || l.starts_with("FAILED")) {
                        hs.job = None;
                    }
                    egui::ScrollArea::vertical().id_salt("hub_fire_log").max_height(160.0).stick_to_bottom(true).show(ui, |ui| {
                        for l in &hs.log {
                            ui.label(RichText::new(l).monospace().size(11.0).color(if l.starts_with("FAILED") {
                                crate::theme::DANGER
                            } else {
                                theme::BONE2
                            }));
                        }
                    });
                }
                HTab::Gacha => {
                    if !hs.st.loaded {
                        hs.st.load(&proj);
                    }
                    super::studio::gacha_ui(ui, &mut hs.st, &proj);
                }
                HTab::Online => {
                    if !hs.st.loaded {
                        hs.st.load(&proj);
                    }
                    super::studio::online_ui(ui, &mut hs.st, &proj, ctx);
                }
                HTab::Skins => hs.kit.skins_ui(ui, &proj),
                HTab::Templates => hs.templates.ui(ui, &proj),
                HTab::Cutscenes => {
                    let files = hs.files.clone();
                    hs.cutscenes.ui(ui, &proj, &files)
                }
                HTab::Data => {
                    let files = hs.files.clone();
                    hs.data.ui(ui, &proj, &files)
                }
                HTab::Regions => hs.kit.regions_ui(ui, &proj),
                HTab::Staging => {
                    egui::ScrollArea::vertical().id_salt("hub_staging").max_height(470.0).show(ui, |ui| hs.staging.ui(ui, &proj));
                }
                HTab::Text => {
                    if !hs.st.loaded {
                        hs.st.load(&proj);
                    }
                    if hs.st.source_rev != Some(self.xf.x.watch_rev) {
                        hs.st.source_rev = Some(self.xf.x.watch_rev);
                        hs.st.source = super::studio::extract_texts(&proj);
                    }
                    super::studio::text_ui(ui, &mut hs.st, &proj);
                }
                HTab::Goals => {
                    if !hs.st.loaded {
                        hs.st.load(&proj);
                    }
                    super::studio::goals_ui(ui, &mut hs.st, &proj);
                }
                HTab::Project => {
                    theme::row(ui, |ui| {
                        if crate::theme::btn(ui, "Upgrade project files").on_hover_text("Opens and saves every scene and resource with this engine version, so old formats and renamed properties are rewritten. Commit or back up first.").clicked() {
                            self.call("upgrade_project", json!([]), Rk::Toast);
                        }
                    });
                    super::projset::ui(ui, &mut hs.ps, &proj);
                }
                HTab::Events => {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Pick an event on the left, or make one.");
                    {
                        let have = installed_kits(&proj);
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique("kits_have"), have));
                    }
                    if embedded {
                        if self.xf.flow.as_ref().is_none_or(|f| f.2.elapsed() > Duration::from_secs(4)) {
                            let (n, e) = super::forge::build_flow(&proj);
                            self.xf.flow = Some((n, e, Instant::now()));
                        }
                        if let Some((n, e, _)) = self.xf.flow.clone() {
                            egui::CollapsingHeader::new("Story map").default_open(true).show(ui, |ui| {
                                egui::ScrollArea::both().id_salt("flow_scroll").max_height(280.0).show(ui, |ui| {
                                    super::forge::flow_ui(ui, &n, &e, &mut self.xf.flow_open, ui.scope_id().with("flow_hover"));
                                });
                            });
                            egui::CollapsingHeader::new("Story coverage").default_open(false).show(ui, |ui| {
                                super::forge::coverage_ui(ui, &proj);
                            });
                        }
                        if embedded {
                            {
                                let p2 = proj.clone();
                                if let Some((rows, probs)) = super::bg::cached(
                                    &format!("flags:{}", proj.display()),
                                    self.xf.x.watch_rev,
                                    Duration::from_secs(3),
                                    ctx,
                                    move || {
                                        let rows = super::flags::scan(&p2);
                                        let probs = super::flags::problems(&rows);
                                        (rows, probs)
                                    },
                                ) {
                                    if self.xf.flags.as_ref().is_none_or(|f| f.0 != rows) {
                                        self.xf.flags = Some((rows, probs, Instant::now()));
                                    }
                                }
                            }
                            if let Some((rows, probs, _)) = self.xf.flags.clone() {
                                egui::CollapsingHeader::new(format!(
                                    "Variables and search ({} names, {} problems)",
                                    rows.len(),
                                    probs.len()
                                ))
                                .default_open(false)
                                .show(ui, |ui| {
                                    super::flags::ui(ui, &rows, &probs, &mut self.xf.flag_q, &mut self.xf.flag_hits, &proj);
                                });
                            }
                        }
                        if let Some(f) = self.xf.flow_open.take()
                            && kept(&mut hs)
                        {
                            hs.ev = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
                            if hs.ev.get("pages").is_none() && hs.ev.get("commands").is_none() {
                                hs.ev = json!({"pages": [{"trigger": "action", "conditions": null, "commands": []}]});
                            }
                            hs.ev_sel = Some(f);
                            hs.page = 0;
                            hs.ev_dirty = false;
                        }
                    }
                    theme::row(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            egui::ScrollArea::vertical().id_salt("hub_events").min_scrolled_height(300.0).max_height(400.0).show(
                                ui,
                                |ui| {
                                    for f in hs.events.clone() {
                                        let name = res_path(&proj, &f).trim_start_matches("res://events/").to_string();
                                        if ui.selectable_label(hs.ev_sel.as_ref() == Some(&f), name).clicked() && kept(&mut hs) {
                                            hs.ev = std::fs::read_to_string(&f)
                                                .ok()
                                                .and_then(|t| serde_json::from_str(&t).ok())
                                                .unwrap_or(Value::Null);
                                            if hs.ev.get("pages").is_none() && hs.ev.get("commands").is_none() {
                                                hs.ev = json!({"pages": [{"trigger": "action", "conditions": null, "commands": []}]});
                                            }
                                            hs.ev_sel = Some(f.clone());
                                            hs.ev_dirty = false;
                                            hs.page = 0;
                                        }
                                    }
                                },
                            );
                            ui.add(egui::TextEdit::singleline(&mut hs.new_ev).hint_text("new event name").desired_width(170.0));
                            if crate::theme::btn(ui, "+ Event").clicked() && !hs.new_ev.trim().is_empty() {
                                let f = proj.join("events").join(format!("{}.json", hs.new_ev.trim().trim_end_matches(".json")));
                                if !f.exists()
                                    && kept(&mut hs)
                                    && save_json(&f, &json!({"pages": [{"trigger": "action", "conditions": null, "commands": []}]}))
                                {
                                    hs.events.push(f.clone());
                                    hs.events.sort();
                                    hs.ev_sel = Some(f.clone());
                                    hs.ev = json!({"pages": [{"trigger": "action", "conditions": null, "commands": []}]});
                                    hs.page = 0;
                                    hs.new_ev.clear();
                                }
                            }
                        });
                        ui.separator();
                        let files = hs.files.clone();
                        if hs.ev_sel.is_some() {
                            egui::ScrollArea::vertical()
                                .id_salt("hub_ev_edit")
                                .auto_shrink([false, false])
                                .min_scrolled_height(430.0)
                                .max_height(470.0)
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        hs.history.follow(hs.ev_sel.as_deref());
                                        if let Some((rows, _, _)) = &self.xf.flags {
                                            let known: Vec<(String, String)> =
                                                rows.iter().map(|r| (r.name.clone(), r.kind.to_string())).collect();
                                            ui.data_mut(|d| d.insert_temp(known_id(), known));
                                        }
                                        theme::row(ui, |ui| {
                                            if ui
                                                .button("Try it in the game")
                                                .on_hover_text("Saves, then plays a blank scene that runs this event")
                                                .clicked()
                                            {
                                                try_event = hs.ev_sel.clone();
                                                do_save = true;
                                            }
                                            let undo = ui
                                                .add_enabled(hs.history.can_undo(), egui::Button::new("Undo"))
                                                .on_disabled_hover_text("No change to this event yet");
                                            if undo.clicked() && hs.history.undo(&mut hs.ev) {
                                                hs.ev_dirty = true;
                                            }
                                            let redo = ui
                                                .add_enabled(hs.history.can_redo(), egui::Button::new("Redo"))
                                                .on_disabled_hover_text("Nothing was undone");
                                            if redo.clicked() && hs.history.redo(&mut hs.ev) {
                                                hs.ev_dirty = true;
                                            }
                                        });
                                        let is_pages = hs.ev.get("pages").is_some();
                                        let before = hs.ev.clone();
                                        if is_pages {
                                            let n = hs.ev["pages"].as_array().map(|a| a.len()).unwrap_or(0);
                                            theme::row(ui, |ui| {
                                                for i in 0..n {
                                                    if ui.selectable_label(hs.page == i, format!("Page {}", i + 1)).clicked() {
                                                        hs.page = i;
                                                    }
                                                }
                                                if theme::sbtn(ui, "+ Page").clicked() {
                                                    hs.ev["pages"]
                                                        .as_array_mut()
                                                        .map(|a| a.push(json!({"trigger": "action", "conditions": null, "commands": []})));
                                                    hs.page = n;
                                                }
                                                if n > 1 && theme::sbtn(ui, "Delete page").clicked() {
                                                    let p = hs.page;
                                                    hs.ev["pages"].as_array_mut().map(|a| a.remove(p.min(n - 1)));
                                                    hs.page = 0;
                                                }
                                            });
                                            let pi = hs.page.min(n.saturating_sub(1));
                                            let page = &mut hs.ev["pages"][pi];
                                            theme::row(ui, |ui| {
                                                ui.label(RichText::new("Starts when").color(theme::BONE2).size(12.0));
                                                let cur = show_val(&page["trigger"]);
                                                egui::ComboBox::from_id_salt("ev_trigger")
                                                    .selected_text(if cur.is_empty() { "action".into() } else { cur.clone() })
                                                    .show_ui(ui, |ui| {
                                                        for (k, l) in [
                                                            ("action", "the player presses Accept next to it"),
                                                            ("touch", "the player walks into it"),
                                                            ("auto", "the scene starts (once)"),
                                                            ("parallel", "always, while conditions hold"),
                                                        ] {
                                                            if ui.selectable_label(cur == k, format!("{k}: {l}")).clicked() {
                                                                page["trigger"] = json!(k);
                                                            }
                                                        }
                                                    });
                                            });
                                            theme::row(ui, |ui| {
                                                ui.label(RichText::new("Page applies when").color(theme::BONE2).size(12.0));
                                                cond_ui(ui, &mut page["conditions"]);
                                            });
                                            ui.separator();
                                            let mut cmds: Vec<Value> = page["commands"].as_array().cloned().unwrap_or_default();
                                            cmd_list(ui, &mut cmds, &files, 0);
                                            page["commands"] = json!(cmds);
                                        } else {
                                            let mut cmds: Vec<Value> = hs.ev["commands"].as_array().cloned().unwrap_or_default();
                                            crate::forge_ui::callout(
                                                ui,
                                                crate::forge_ui::Tone::Teal,
                                                "Common event: run it from another event with 'Run a common event'.",
                                            );
                                            cmd_list(ui, &mut cmds, &files, 0);
                                            hs.ev["commands"] = json!(cmds);
                                        }
                                        hs.history.note(&before, &hs.ev, std::time::Instant::now());
                                        if hs.ev != before {
                                            hs.ev_dirty = true;
                                        }
                                    });
                                });
                        } else {
                            crate::forge_ui::callout(
                                ui,
                                crate::forge_ui::Tone::Teal,
                                "Pick an event, or make a new one. Put the file on a KilnEvent node (Area2D) in a scene, or use it from other events.",
                            );
                        }
                    });
                }
            }
        };
        if let Some(u) = embed {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16))).show(u, |ui| {
                crate::wallpaper::draw_here(ui, ui.max_rect());
                egui::ScrollArea::vertical().id_salt("hub_page_scroll").auto_shrink([false, false]).show(ui, |ui| body(ui));
            });
        } else {
            egui::Window::new("Kits & Hub").open(&mut open).default_size([860.0, 600.0]).resizable(true).show(ctx, |ui| body(ui));
        }
        let _ = &heat;
        if let Some(h) = self.host.as_mut() {
            for (m, j) in hs.ps.g.out.drain(..) {
                hs.ps.g.rx = Some(h.api(m, &j));
            }
        } else {
            hs.ps.g.out.clear();
        }
        if std::mem::take(&mut hs.ps.g.restart) {
            self.crash = Crash::default();
            self.stop();
        }
        if do_save {
            self.hub = Some(hs);
            self.save_hub();
            hs = self.hub.take().unwrap_or_else(|| unreachable_hub());
        }
        if let Some(event) = try_event {
            match write_event_preview(&proj, &event) {
                Ok(scene) => self.play(Some(scene)),
                Err(why) => notify(Level::Error, format!("Could not set up the preview: {why}")),
            }
        }
        if open {
            self.hub = Some(hs);
        } else {
            self.hub = Some(hs);
            self.save_hub();
            self.hub = None;
        }
    }

    fn save_hub_data(&self, proj: &Path, hs: &HubState) {
        let kd = proj.join("kiln");
        save_json(&kd.join("cast.json"), &json!(hs.cast));
        save_json(&kd.join("moments.json"), &json!(hs.moments));
        save_json(&kd.join("fire.json"), &json!(hs.fire));
        if let Some(f) = &hs.ev_sel {
            if hs.ev_dirty {
                save_json(f, &hs.ev);
            }
        }
    }
}

pub(super) fn write_event_preview(project: &Path, event: &Path) -> Result<String, String> {
    let folder = project.join(".kiln_preview");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let resource = res_path(project, event);
    let script = format!(
        "extends Node\n\nfunc _ready() -> void:\n\tvar events := get_node_or_null(\"/root/KilnEvents\")\n\tif events == null:\n\t\tpush_error(\"Install the Events kit first\")\n\t\treturn\n\tawait events.run_file({})\n\tprint(\"Event preview finished\")\n",
        serde_json::to_string(&resource).map_err(|e| e.to_string())?
    );
    crate::util::files::save_file(folder.join("event.gd"), script.as_bytes()).map_err(|e| e.to_string())?;
    let scene = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://.kiln_preview/event.gd\" id=\"1\"]\n\n[node name=\"EventPreview\" type=\"Node\"]\nscript = ExtResource(\"1\")\n";
    crate::util::files::save_file(folder.join("event.tscn"), scene.as_bytes()).map_err(|e| e.to_string())?;
    Ok("res://.kiln_preview/event.tscn".to_string())
}

fn unreachable_hub() -> HubState {
    HubState {
        tab: HTab::Kits,
        sel_kits: HashSet::new(),
        cast: vec![],
        moments: vec![],
        fire: vec![],
        cast_sel: 0,
        mom_sel: 0,
        fire_sel: 0,
        dirty: false,
        events: vec![],
        ev_sel: None,
        ev: Value::Null,
        ev_dirty: false,
        history: Default::default(),
        kit: Default::default(),
        data: Default::default(),
        templates: Default::default(),
        cutscenes: Default::default(),
        ledger_rev: 0,
        staging: Default::default(),
        page: 0,
        new_ev: String::new(),
        ledger: vec![],
        ledger_problems: vec![],
        job: None,
        log: vec![],
        files: vec![],
        st: Default::default(),
        ps: Default::default(),
    }
}

fn copy_tree(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        if skip(&p) {
            continue;
        }
        let t = to.join(e.file_name());
        if p.is_dir() {
            copy_tree(&p, &t, skip)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

/// Stages a copy of the project for a profile (dropping files of left-out moments, writing kiln/build.json) and exports it with Godot.
pub(super) fn fire_profile(project: &Path, profile: &Value, moments: &[Value], log: &(dyn Fn(String) + Sync)) -> Result<PathBuf, String> {
    let name = profile["name"].as_str().unwrap_or("profile");
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let stage = crate::shell::data_dir(false).ok_or("No data folder")?.join("engine").join("stage").join(&slug);
    log(format!("Staging {name} in {}", stage.display()));
    let _ = std::fs::remove_dir_all(&stage);
    let root = project.to_path_buf();
    copy_tree(project, &stage, &|p| {
        let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        n == ".git" || (p.parent() == Some(root.as_path()) && n == "builds")
    })
    .map_err(|e| e.to_string())?;
    let exclude: Vec<String> =
        profile["exclude_tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
    let censor = profile["censor"].as_str().unwrap_or("none").to_string();
    let rel = |r: &str| r.trim_start_matches("res://").to_string();
    let mut removed = 0;
    let mut kept: Vec<Value> = vec![];
    for m in moments {
        let tags: Vec<String> =
            m["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
        let mut drop: Vec<String> = vec![];
        let hidden = tags.iter().any(|t| exclude.contains(t));
        if hidden {
            for k in ["path", "thumb"] {
                if let Some(s) = m[k].as_str().filter(|s| !s.is_empty()) {
                    drop.push(s.into());
                }
            }
            if let Some(v) = m["variants"].as_object() {
                for (_, p) in v {
                    if let Some(s) = p.as_str() {
                        drop.push(s.into());
                    }
                }
            }
            if let Some(a) = m["files"].as_array() {
                for f in a {
                    if let Some(s) = f.as_str() {
                        drop.push(s.into());
                    }
                }
            }
        } else if censor != "none" {
            if let Some(v) = m["variants"].as_object() {
                if v.contains_key(&censor) {
                    if let Some(s) = m["path"].as_str().filter(|s| !s.is_empty()) {
                        drop.push(s.into());
                    }
                    for (k, p) in v {
                        if *k != censor {
                            if let Some(s) = p.as_str() {
                                drop.push(s.into());
                            }
                        }
                    }
                }
            }
        }
        for d in drop {
            let f = stage.join(rel(&d));
            if f.is_file() {
                let _ = std::fs::remove_file(&f);
                removed += 1;
            }
        }
        if !hidden {
            kept.push(m.clone());
        }
    }
    log(format!("Removed {removed} file(s) of left-out content"));
    write_json(&stage.join("kiln").join("moments.json"), &json!(kept))?;
    write_json(
        &stage.join("kiln").join("build.json"),
        &json!({"profile": name, "exclude_tags": exclude, "censor": censor, "languages": profile["languages"], "tier": profile["tier"]}),
    )?;
    let preset_name = profile["preset"].as_str().unwrap_or("").to_string();
    let presets = crate::tabs::projects::core::godot_presets(&stage);
    let pr = presets
        .iter()
        .find(|p| p.name == preset_name)
        .cloned()
        .ok_or("That export preset is not in the project (Project settings > Export)")?;
    log(format!("Exporting preset {}…", pr.name));
    let l2 = |s: String| log(s);
    let langs: Vec<String> =
        profile["languages"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
    if profile["per_language"].as_bool().unwrap_or(false) && langs.len() > 1 {
        let mut last = PathBuf::new();
        for l in &langs {
            log(format!("— language {l}"));
            let mut bj = json!({"profile": name, "exclude_tags": exclude, "censor": censor, "languages": [l], "tier": profile["tier"]});
            bj["version"] = profile["version"].clone();
            write_json(&stage.join("kiln").join("build.json"), &bj)?;
            let out = super::export::build(&stage, &pr, profile, &l2)?;
            let mut p2 = profile.clone();
            p2["tag"] = json!(l);
            ship(project, &stage, &out, &p2, log)?;
            last = out;
        }
        return Ok(last);
    }
    let out = super::export::build(&stage, &pr, profile, &l2)?;
    ship(project, &stage, &out, profile, log)?;
    Ok(out)
}

fn dir_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            dir_files(root, &p, out);
        } else {
            out.push(p.strip_prefix(root).unwrap_or(&p).to_path_buf());
        }
    }
}

pub(super) fn patch_files(base: &Path, full: &Path) -> Vec<PathBuf> {
    let mut all = vec![];
    dir_files(full, full, &mut all);
    all.into_iter()
        .filter(|r| {
            let b = base.join(r);
            !b.is_file() || std::fs::read(&b).ok() != std::fs::read(full.join(r)).ok()
        })
        .collect()
}

pub(super) fn steam_vdf(app: &str, depot: &str, content: &Path, version: &str) -> (String, String) {
    let esc = |p: &Path| p.display().to_string().replace('\\', "/");
    (
        format!(
            "\"AppBuild\"\n{{\n\t\"AppID\" \"{app}\"\n\t\"Desc\" \"{version}\"\n\t\"ContentRoot\" \"{}\"\n\t\"BuildOutput\" \"output\"\n\t\"Depots\"\n\t{{\n\t\t\"{depot}\" \"depot_build_{depot}.vdf\"\n\t}}\n}}\n",
            esc(content)
        ),
        format!(
            "\"DepotBuild\"\n{{\n\t\"DepotID\" \"{depot}\"\n\t\"FileMapping\"\n\t{{\n\t\t\"LocalPath\" \"*\"\n\t\t\"DepotPath\" \".\"\n\t\t\"recursive\" \"1\"\n\t}}\n}}\n"
        ),
    )
}

pub(super) fn base_profile(project: &Path, name: &str) -> Result<Value, String> {
    let mut found = read_array(&project.join("kiln/fire.json"))
        .into_iter()
        .find(|p| p["name"].as_str() == Some(name))
        .ok_or_else(|| format!("There is no profile called \"{name}\" to make the patch from"))?;
    if let Some(fields) = found.as_object_mut() {
        fields.remove("patch_from");
    }
    Ok(found)
}

fn ship(project: &Path, stage: &Path, out: &Path, profile: &Value, log: &(dyn Fn(String) + Sync)) -> Result<(), String> {
    use crate::tabs::projects::release as rel;
    let name = profile["name"].as_str().unwrap_or("profile");
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let version = profile["version"].as_str().filter(|v| !v.is_empty()).unwrap_or("1.0").to_string();
    let tag = profile["tag"].as_str().map(|t| format!("-{t}")).unwrap_or_default();
    let notes = profile["notes"].as_str().unwrap_or("").trim().to_string();
    if !notes.is_empty() && out.is_dir() {
        let _ = std::fs::write(out.join("CHANGELOG.txt"), format!("{name} {version}\n\n{notes}\n"));
    }
    let parent = out.parent().unwrap_or(out).to_path_buf();
    let mut artifacts: Vec<String> = vec![];
    if profile["zip"].as_bool().unwrap_or(false) && out.is_dir() {
        let z = parent.join(format!("{slug}-{version}{tag}.zip"));
        let q = |_s: String| {};
        rel::package_zip(out, &z, &q)?;
        log(format!("Zipped {}", z.display()));
        artifacts.push(z.display().to_string());
    }
    if let Some(base) = profile["patch_from"].as_str().filter(|b| !b.is_empty()) {
        let bslug: String = base.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        let bstage = stage.parent().map(|p| p.join(&bslug)).unwrap_or_default();
        if !bstage.is_dir() {
            log(format!("Building {base} first: the patch is the difference from it"));
            let wanted = base_profile(project, base)?;
            fire_profile(project, &wanted, &read_array(&project.join("kiln/moments.json")), log)?;
        }
        let files = patch_files(&bstage, stage);
        let pd = parent.join(format!("{slug}-{version}{tag}-patch"));
        let _ = std::fs::remove_dir_all(&pd);
        for r in &files {
            let to = pd.join(r);
            if let Some(d) = to.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::copy(stage.join(r), &to);
        }
        let z = parent.join(format!("{slug}-{version}{tag}-patch.zip"));
        let q = |_s: String| {};
        rel::package_zip(&pd, &z, &q)?;
        log(format!("Patch of {} file(s) on top of {base}: {}", files.len(), z.display()));
        artifacts.push(z.display().to_string());
    }
    if let Some(app) = profile["steam_app"].as_str().filter(|a| !a.trim().is_empty()) {
        let depot = profile["steam_depot"]
            .as_str()
            .filter(|d| !d.trim().is_empty())
            .map(String::from)
            .unwrap_or_else(|| (app.trim().parse::<u64>().unwrap_or(0) + 1).to_string());
        let (a, d) = steam_vdf(app.trim(), &depot, out, &version);
        let sd = parent.join("steam");
        let _ = std::fs::create_dir_all(&sd);
        let _ = std::fs::write(sd.join(format!("app_build_{}.vdf", app.trim())), a);
        let _ = std::fs::write(sd.join(format!("depot_build_{depot}.vdf")), d);
        log(format!("Steam build files in {} (run steamcmd +run_app_build with them)", sd.display()));
        artifacts.push(sd.display().to_string());
    }
    if let Some(t) = profile["itch"].as_str().filter(|t| !t.trim().is_empty()) {
        let key = crate::tabs::projects::net::load().itch_key;
        let ch = profile["itch_channel"].as_str().filter(|c| !c.is_empty()).map(String::from).unwrap_or_else(|| format!("{slug}{tag}"));
        rel::itch_push(out, t.trim(), &ch, &key, &version, &|s| log(s))?;
        artifacts.push(format!("itch {t}:{ch}"));
    }
    let hist = project.join("kiln").join("builds.json");
    let mut h = read_array(&hist);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    h.push(json!({"time": now, "profile": name, "version": version, "tag": tag.trim_start_matches('-'), "out": out.display().to_string(), "artifacts": artifacts}));
    write_json(&hist, &json!(h))?;
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/hub/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/hub/save_report_tests.rs"]
mod save_report_tests;
