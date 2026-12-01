use std::path::{Path, PathBuf};

pub(super) const FOLDER: &str = "kiln_samples";

fn demo(kit: &str) -> Option<(&'static str, &'static str)> {
    Some(match kit {
        "save" => (
            "KilnSave keeps switches, variables and save slots.",
            "var save := _plugin(\"KilnSave\")\nsave.set_switch(\"sample_pressed\", true)\n_say(\"Switch 'sample_pressed' is now \" + str(save.get_switch(\"sample_pressed\")))",
        ),
        "ui" => (
            "KilnUI is the dialogue box.",
            "var box := _plugin(\"KilnUI\")\nawait box.say(\"Kiln\", \"This is the dialogue box. Click to go on.\")\nvar pick: int = await box.choose([\"Yes\", \"No\"], \"Do you like it?\")\nbox.hide_box()\n_say(\"You picked answer \" + str(pick + 1))",
        ),
        "events" => (
            "KilnEvents runs lists of commands. This one is saved in res://events/common/hello.json.\nTo play a Story conversation, use the command {\"c\": \"dialogue\", \"file\": \"res://dialogue/your_story.kdlg\"}.",
            "await _plugin(\"KilnEvents\").run_file(\"res://events/common/hello.json\")\nvar stories: Array = Array(DirAccess.get_files_at(\"res://dialogue\")).filter(func(f: String) -> bool: return f.ends_with(\".kdlg\"))\nif stories.is_empty():\n\t_say(\"Event finished. Save a Story in Kiln and press again to hear it here.\")\nelse:\n\tawait _plugin(\"KilnEvents\").run([{\"c\": \"dialogue\", \"file\": \"res://dialogue/\" + str(stories[0])}])\n\t_say(\"Played \" + str(stories[0]))",
        ),
        "items" => (
            "KilnItems handles items, money and shops. The items are in res://kiln/items.json.",
            "var items := _plugin(\"KilnItems\")\nitems.reload()\nitems.add_gold(20)\nitems.open_shop({\"title\": \"Sample shop\", \"stock\": [\"potion\"]})\n_say(\"You were given 20 gold. Esc closes the shop.\")",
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
            "KilnRelations keeps relationship points. The people are in res://kiln/relations.json.",
            "var people := _plugin(\"KilnRelations\")\npeople.reload()\npeople.add(\"sam\", 5)\n_say(\"Sam now has \" + str(people.points(\"sam\")) + \" points.\")",
        ),
        "achievements" => (
            "KilnAchievements unlocks goals. They are listed in res://kiln/achievements.json.",
            "var goals := _plugin(\"KilnAchievements\")\ngoals.load_data()\ngoals.grant(\"sample\")\n_say(\"Done: \" + str(goals.done_ids()))",
        ),
        "puzzle" => (
            "KilnPuzzle is a match-three board. Boards are in res://kiln/puzzles.json.",
            "var puzzle := _plugin(\"KilnPuzzle\")\npuzzle.reload()\nvar result: String = await puzzle.run(\"gems\")\n_say(\"Result: \" + result)",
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
        "items" => ("kiln/items.json", "[{\"id\": \"potion\", \"name\": \"Potion\", \"desc\": \"A sample item\", \"price\": 5}]\n"),
        "quests" => (
            "kiln/quests.json",
            "{\"sample\": {\"title\": \"Sample quest\", \"desc\": \"Shows how a quest looks\", \"steps\": [{\"id\": \"look\", \"text\": \"Look at the journal\"}]}}\n",
        ),
        "relations" => ("kiln/relations.json", "{\"sam\": {\"name\": \"Sam\", \"max\": 100}}\n"),
        "achievements" => ("kiln/achievements.json", "[{\"id\": \"sample\", \"name\": \"First try\", \"desc\": \"Pressed the sample button\"}]\n"),
        "puzzle" => ("kiln/puzzles.json", "{\"gems\": {\"width\": 8, \"height\": 8, \"colors\": 5, \"moves\": 20, \"target\": 600}}\n"),
        _ => return None,
    })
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
            steps.push(format!("1. The plugin is the script res://addons/kiln_kit/{file}."));
            steps.push(format!(
                "2. Kiln added it as the autoload “{name}” (Project settings, Autoload), so every scene can use {name}."
            ));
        }
        None => steps.push("1. The plugin's scripts are in res://addons/kiln_kit/. Add its nodes to your own scene.".to_string()),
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
        None => (format!("{about}\n\nThe full guide is in res://addons/kiln_kit/README.md."), None),
    };
    let mut blocks = format!("\t_heading(box, \"How it is set up\")\n\t_add(box, \"{}\")\n", quoted(&setup(kit, autoload, readme)));
    if let Some((file, _)) = data(kit) {
        blocks += &format!(
            "\t_heading(box, \"res://{file}\")\n\t_code(box, FileAccess.get_file_as_string(\"res://{file}\"))\n"
        );
    }
    if let Some(code) = body {
        let shown = code.replace("_plugin(\"", "").replace("\")", "").replace("_say(", "print(");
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


func _plugin(name: String) -> Node:
	return get_node("/root/" + name)


func _say(text: String) -> void:
	_result.text = text
{run}"#
    )
}

pub(super) fn scene(kit: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://{FOLDER}/{kit}_sample.gd\" id=\"1\"]\n\n[node name=\"Sample\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\nscript = ExtResource(\"1\")\n"
    )
}

pub(super) fn path(kit: &str) -> String {
    format!("{FOLDER}/{kit}_sample.tscn")
}

pub(super) fn write(
    project: &Path,
    kit: &str,
    title: &str,
    about: &str,
    autoload: Option<(&str, &str)>,
    readme: &str,
) -> Result<PathBuf, String> {
    let mut files = vec![(format!("{FOLDER}/{kit}_sample.gd"), script(title, about, kit, autoload, readme)), (path(kit), scene(kit))];
    if let Some((name, text)) = data(kit) {
        files.push((name.to_string(), text.to_string()));
    }
    for (name, text) in files {
        let file = project.join(&name);
        if file.exists() {
            continue;
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        std::fs::write(file, text).map_err(|e| e.to_string())?;
    }
    Ok(project.join(path(kit)))
}
