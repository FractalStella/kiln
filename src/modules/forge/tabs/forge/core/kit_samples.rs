use std::path::{Path, PathBuf};

pub(super) const FOLDER: &str = "kiln_samples";

fn demo(kit: &str) -> Option<(&'static str, &'static str)> {
    Some(match kit {
        "save" => (
            "KilnSave keeps switches, variables and save slots.",
            "var save := _plugin(\"KilnSave\")\nsave.set_switch(\"sample_pressed\", true)\n_say(\"Switch 'sample_pressed' is now \" + str(save.get_switch(\"sample_pressed\")))",
        ),
        "narration" => (
            "KilnNarration shows the story: text box, choices, backlog.",
            "var box := _plugin(\"KilnNarration\")\nawait box.say(\"Kiln\", \"This is the dialogue box. Click to go on.\")\nvar pick: int = await box.choose([\"Yes\", \"No\"], \"Do you like it?\")\nbox.hide_box()\n_say(\"You picked answer \" + str(pick + 1))",
        ),
        "events" => (
            "KilnEvents runs lists of commands. This one is saved in res://events/common/hello.json.\nTo play a Story conversation, use the command {\"c\": \"dialogue\", \"file\": \"res://dialogue/your_story.kdlg\"}.",
            "await _plugin(\"KilnEvents\").run_file(\"res://events/common/hello.json\")\nvar stories: Array = Array(DirAccess.get_files_at(\"res://dialogue\")).filter(func(f: String) -> bool: return f.ends_with(\".kdlg\"))\nif stories.is_empty():\n\t_say(\"Event finished. Save a Story in Kiln and press again to hear it here.\")\nelse:\n\tawait _plugin(\"KilnEvents\").run([{\"c\": \"dialogue\", \"file\": \"res://dialogue/\" + str(stories[0])}])\n\t_say(\"Played \" + str(stories[0]))",
        ),
        "inventory" => (
            "KilnInventory keeps the items the player carries, money and equipment. The items are in res://kiln/items.json.",
            "var inv := _plugin(\"KilnInventory\")\ninv.reload()\ninv.give(\"potion\", 2)\nawait inv.open_inventory()\n_say(\"Bag closed.\")",
        ),
        "shops" => (
            "KilnShops buys and sells the Inventory's items for money.",
            "var inv := _plugin(\"KilnInventory\")\ninv.reload()\ninv.add_gold(20)\n_plugin(\"KilnShops\").open_shop({\"title\": \"Sample shop\", \"stock\": [\"potion\"]})\n_say(\"You were given 20 gold. Esc closes the shop.\")",
        ),
        "crafting" => (
            "KilnCrafting makes items from ingredients (an item's craft recipe).",
            "var inv := _plugin(\"KilnInventory\")\ninv.reload()\ninv.give(\"herb\", 2)\nawait _plugin(\"KilnCrafting\").open_crafting()\n_say(\"Crafting closed.\")",
        ),
        "quests" => (
            "KilnQuests keeps quests and a journal. The quests are in res://kiln/quests.json.",
            "var quests := _plugin(\"KilnQuests\")\nquests.reload()\nquests.start(\"sample\")\nawait quests.open_journal()\n_say(\"Journal closed.\")",
        ),
        "time" => (
            "KilnTime is the clock and calendar.",
            "var clock := _plugin(\"KilnTime\")\nclock.advance(60)\n_say(\"One hour passed. It is now \" + str(clock.clock_text()))",
        ),
        "relations" => (
            "KilnRelations keeps relationship points. The people are in res://kiln/relations.tres (a KilnPeople).",
            "var people := _plugin(\"KilnRelations\")\npeople.reload()\npeople.add(\"sam\", 5)\n_say(\"Sam now has \" + str(people.points(\"sam\")) + \" points.\")",
        ),
        "achievements" => (
            "KilnAchievements unlocks goals. They are listed in res://kiln/achievements.tres.",
            "var goals := _plugin(\"KilnAchievements\")\ngoals.load_data()\ngoals.grant(\"sample\")\n_say(\"Done: \" + str(goals.done_ids()))",
        ),
        "match_three" => (
            "KilnMatchThree is a match-three minigame. Boards are in res://kiln/match_three.tres.",
            "var game := _plugin(\"KilnMatchThree\")\ngame.reload()\nvar result: String = await game.run(\"gems\")\n_say(\"Result: \" + result + \", best \" + str(game.best(\"gems\")))",
        ),
        "gacha" => (
            "KilnGacha keeps currencies, banners and a daily login. The setup is in res://kiln/gacha.tres.",
            "var shop := _plugin(\"KilnGacha\")\nshop.load_data()\nshop.add_currency(\"gems\", 100)\n_say(\"You now have \" + str(shop.balance(\"gems\")) + \" gems. Open banners: \" + str(shop.open_banners()))",
        ),
        "mods" => (
            "KilnMods loads .zip packs from the mods folder.",
            "var mods := _plugin(\"KilnMods\")\n_say(\"Mods are read from: \" + str(mods.folders()) + \". Found: \" + str(mods.scan().keys()))",
        ),
        "gallery" => (
            "KilnGallery keeps CGs, scene replays and music, and what the player has unlocked.",
            "var gallery := _plugin(\"KilnGallery\")\ngallery.load_all()\n_say(\"Unlocked: \" + str(gallery.unlocked_ids()) + \" of \" + str(gallery.moment_ids()))",
        ),
        "battle" => (
            "KilnBattle runs turn-based fights from data in res://kiln.",
            "var fight := _plugin(\"KilnBattle\")\nfight.reload()\n_say(\"Your party: \" + str(fight.party_ids()))",
        ),
        "vn" => (
            "KilnVN shows backgrounds and characters for visual novels.",
            "var stage := _plugin(\"KilnVN\")\nstage.clear_stage()\n_say(\"The stage is ready: \" + str(stage.state()))",
        ),
        "maps" => (
            "KilnMaps changes maps with a fade and places the player at spawn points.",
            "var maps := _plugin(\"KilnMaps\")\n_say(\"This scene covers \" + str(maps.map_rect(self)) + \". Call maps.go(\\\"res://your_map.tscn\\\", \\\"start\\\") to change map.\")",
        ),
        "cutscene" => (
            "KilnCutscene plays the cutscenes you make in Forge > Cutscenes.",
            "var scenes := _plugin(\"KilnCutscene\")\n_say(\"Play one with scenes.play(\\\"intro\\\"). Loaded now: \" + str(scenes.load_file(\"sample\")))",
        ),
        _ => return None,
    })
}

fn data(kit: &str) -> Option<(&'static str, &'static str)> {
    Some(match kit {
        "events" => (
            "events/common/hello.json",
            "{\"commands\": [\n  {\"c\": \"text\", \"who\": \"\", \"text\": \"Hello! This line comes from an event file.\"},\n  {\"c\": \"choice\", \"prompt\": \"Pick one\", \"options\": [\n    {\"text\": \"Left\", \"commands\": [{\"c\": \"text\", \"who\": \"\", \"text\": \"You went left.\"}]},\n    {\"text\": \"Right\", \"commands\": [{\"c\": \"text\", \"who\": \"\", \"text\": \"You went right.\"}]}\n  ]}\n]}\n",
        ),
        "inventory" | "shops" | "crafting" => (
            "kiln/items.json",
            "[{\"id\": \"potion\", \"name\": \"Potion\", \"desc\": \"A sample item\", \"price\": 5, \"craft\": {\"ingredients\": {\"herb\": 2}}}, {\"id\": \"herb\", \"name\": \"Herb\", \"price\": 1}]\n",
        ),
        "quests" => (
            "kiln/quests.json",
            "{\"sample\": {\"title\": \"Sample quest\", \"desc\": \"Shows how a quest looks\", \"steps\": [{\"id\": \"look\", \"text\": \"Look at the journal\"}]}}\n",
        ),
        "relations" => (
            "kiln/relations.tres",
            "[gd_resource type=\"Resource\" script_class=\"KilnPeople\" load_steps=4 format=3]\n\n[ext_resource type=\"Script\" path=\"res://addons/kiln_relations/person.gd\" id=\"e1\"]\n[ext_resource type=\"Script\" path=\"res://addons/kiln_relations/people.gd\" id=\"e2\"]\n\n[sub_resource type=\"Resource\" id=\"person_1\"]\nscript = ExtResource(\"e1\")\nid = \"sam\"\nname = \"Sam\"\nmax_points = 100\n\n[resource]\nscript = ExtResource(\"e2\")\npeople = Array[ExtResource(\"e1\")]([SubResource(\"person_1\")])\n",
        ),
        "achievements" => (
            "kiln/achievements.tres",
            "[gd_resource type=\"Resource\" script_class=\"KilnGoals\" load_steps=4 format=3]\n\n[ext_resource type=\"Script\" path=\"res://addons/kiln_achievements/goal.gd\" id=\"e1\"]\n[ext_resource type=\"Script\" path=\"res://addons/kiln_achievements/goals.gd\" id=\"e2\"]\n\n[sub_resource type=\"Resource\" id=\"goal_1\"]\nscript = ExtResource(\"e1\")\nid = \"sample\"\nname = \"First try\"\ndescription = \"Pressed the sample button\"\n\n[resource]\nscript = ExtResource(\"e2\")\ngoals = Array[ExtResource(\"e1\")]([SubResource(\"goal_1\")])\n",
        ),
        "match_three" => (
            "kiln/match_three.tres",
            "[gd_resource type=\"Resource\" script_class=\"KilnMatchThreeLevels\" load_steps=4 format=3]\n\n[ext_resource type=\"Script\" path=\"res://addons/kiln_match_three/level.gd\" id=\"e1\"]\n[ext_resource type=\"Script\" path=\"res://addons/kiln_match_three/levels.gd\" id=\"e2\"]\n\n[sub_resource type=\"Resource\" id=\"level_1\"]\nscript = ExtResource(\"e1\")\nid = \"gems\"\ntarget = 600\n\n[resource]\nscript = ExtResource(\"e2\")\nlevels = Array[ExtResource(\"e1\")]([SubResource(\"level_1\")])\n",
        ),
        _ => return None,
    })
}

pub(super) fn unwrap_plugins(code: &str) -> String {
    let mut out = String::new();
    let mut rest = code;
    while let Some(at) = rest.find("_plugin(\"") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 9..];
        match after.find("\")") {
            Some(end) => {
                out.push_str(&after[..end]);
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(&rest[at..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn quoted(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn guide(readme: &str, name: &str) -> String {
    let mut inside = false;
    let mut out = String::new();
    for line in readme.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            inside = heading.contains(name);
            continue;
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().chars().take(1800).collect()
}

fn setup(kit: &str, autoload: Option<(&str, &str)>, readme: &str) -> String {
    let mut steps = vec![];
    match autoload {
        Some((name, file)) => {
            steps.push(format!("1. The plugin is the script {}.", super::hub::kit_res(kit, file)));
            steps.push(format!("2. Kiln added it as the autoload “{name}” (Project settings, Autoload), so every scene can use {name}."));
        }
        None => steps.push(format!("1. The plugin's scripts are in {}. Add its nodes to your own scene.", super::hub::kit_res(kit, ""))),
    }
    if let Some((file, _)) = data(kit) {
        steps.push(format!("{}. Its data is the file res://{file}, shown below. Edit it to make it yours.", steps.len() + 1));
    }
    if demo(kit).is_some() {
        steps.push(format!("{}. “Try it” runs the code shown below. Copy it into your own script.", steps.len() + 1));
    } else if let Some((name, _)) = autoload {
        let more = guide(readme, name);
        if !more.is_empty() {
            steps.push(more);
        }
    }
    steps.join("\n")
}

pub(super) fn script(title: &str, about: &str, kit: &str, autoload: Option<(&str, &str)>, readme: &str) -> String {
    let (how, body) = match demo(kit) {
        Some((how, body)) => (how.to_string(), Some(body)),
        None => (format!("{about}\n\nEach package's folder in res://addons/ has its own notes."), None),
    };
    let mut blocks = format!("\t_heading(box, \"How it is set up\")\n\t_add(box, \"{}\")\n", quoted(&setup(kit, autoload, readme)));
    if let Some((file, _)) = data(kit) {
        blocks += &format!("\t_heading(box, \"res://{file}\")\n\t_code(box, FileAccess.get_file_as_string(\"res://{file}\"))\n");
    }
    if let Some(code) = body {
        let shown = unwrap_plugins(code).replace("_say(", "print(");
        let shown = if autoload.is_some() { shown } else { code.to_string() };
        blocks += &format!("\t_heading(box, \"The code\")\n\t_code(box, \"{}\")\n", quoted(&shown));
    }
    let button = if body.is_some() {
        "\tvar button := Button.new()\n\tbutton.text = \"Try it\"\n\tbutton.pressed.connect(_try)\n\tbox.add_child(button)\n"
    } else {
        ""
    };
    let run = body.map_or(String::new(), |b| {
        let lines: String = b.lines().map(|l| format!("\t{l}\n")).collect();
        format!("\n\nfunc _try() -> void:\n{lines}")
    });
    let (title, how) = (quoted(title), quoted(&how));
    format!(
        r#"extends Control
## A sample made by Kiln. Change or delete it freely.

var _result: Label


func _ready() -> void:
	var scroll := ScrollContainer.new()
	scroll.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 24)
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	add_child(scroll)
	var box := VBoxContainer.new()
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(box)
	_heading(box, "{title}")
	_add(box, "{how}")
{button}	_result = _add(box, "")
{blocks}

func _add(box: VBoxContainer, text: String) -> Label:
	var label := Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	box.add_child(label)
	return label


func _heading(box: VBoxContainer, text: String) -> void:
	_add(box, text).modulate = Color(1.0, 0.7, 0.35)


func _code(box: VBoxContainer, text: String) -> void:
	_add(box, text).modulate = Color(0.65, 0.85, 1.0)


func _plugin(autoload: String) -> Node:
	return get_node("/root/" + autoload)


func _say(text: String) -> void:
	_result.text = text
{run}"#
    )
}

pub(super) fn scene(kit: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://{FOLDER}/{kit}/sample.gd\" id=\"1\"]\n\n[node name=\"Sample\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\nscript = ExtResource(\"1\")\n"
    )
}

pub(super) fn path(kit: &str) -> String {
    format!("{FOLDER}/{kit}/sample.tscn")
}

pub(super) fn write(
    project: &Path,
    kit: &str,
    title: &str,
    about: &str,
    autoload: Option<(&str, &str)>,
    readme: &str,
) -> anyhow::Result<PathBuf> {
    let mut files = vec![
        (format!("{FOLDER}/{kit}/sample.gd"), script(title, about, kit, autoload, readme)),
        (path(kit), scene(kit)),
        (
            format!("{FOLDER}/{kit}/WHAT_IS_THIS.txt"),
            format!(
                "{title}: a sample scene\n\n{about}\n\nOpen sample.tscn and press Play this scene. Delete this folder whenever you like: it is not part of your game, and Kiln does not push it to git.\n"
            ),
        ),
    ];
    if let Some((name, text)) = data(kit) {
        files.push((name.to_string(), text.to_string()));
    }
    for (name, text) in files {
        let file = project.join(&name);
        if file.exists() {
            continue;
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, text)?;
    }
    Ok(project.join(path(kit)))
}
