# KILN Dialogue addon

Plays branching dialogue written in Kiln's Story module.

## Install
1. Copy this folder to `res://addons/kiln_dialogue/` (the KILN export already did).
2. *Project > Project Settings > Plugins* > enable **KILN Dialogue**.
3. Put the exported `dialogue/` folder (the `.kdlg` file and its `portraits/`) anywhere in your project; Godot imports `.kdlg` as a `KilnDialogueResource`.

## Use
```gdscript
var dlg := KilnDialogue.new()
add_child(dlg)
dlg.load_dialogue("res://dialogue/story.kdlg")      # or assign the `dialogue` resource in the inspector
dlg.register_function("give_item", func(item): inventory.add(item))
dlg.line_shown.connect(func(speaker, text, expression, portrait, tags): ...)
dlg.choices_shown.connect(func(options): ...)       # each option: {text, index}
dlg.dialogue_finished.connect(func(): ...)
dlg.start("Sample: The Gatekeeper")
# advance on click:   dlg.advance()
# answer a choice:    dlg.choose(index)
```

Open `addons/kiln_dialogue/example/dialogue_box.tscn`, set *Dialogue File*, run it.
The box fills the game window whatever it is placed under (Node2D, CanvasLayer, Control). If no file is set the scene tree shows a warning and the box says so in the game.

Know when it is over:
```gdscript
await $DialogueBox.play("res://dialogue/story.kdlg", "Intro")   # returns when the conversation ends
$DialogueBox.finished.connect(func(): door.open())                # or use the signal
$DialogueBox.choice_made.connect(func(index): ...)
```

## Signals
| signal | meaning |
|---|---|
| `line_shown(speaker, text, expression, portrait, tags)` | speaker is the character dictionary (`name`, `color`, `id`). `text` is BBCode for a RichTextLabel (`[b]`, `[color=red]`, `[shake]` ...). Unknown tags like `[mood=sad]` are removed from the text and returned in `tags` together with `side` and the node's own tags. `portrait` is the expression's Texture2D (nearest-neighbour friendly). |
| `choices_shown(options)` | visible options after conditions; call `choose(index)`. |
| `function_called(name, args)` | emitted for every Call node. If you also used `register_function` the callable runs too. |
| `variable_changed(name, value)` | any variable change. |
| `wait_started(seconds)` | Wait node (auto-continues unless `auto_advance_waits = false`). |
| `dialogue_started(graph)` / `dialogue_finished()` | |
| `node_entered(graph_id, node_id)` | every node the runner enters. |

## Variables, expressions, saving
Variables come from the file's defaults: `set_variable()`, `get_variable()`, `variables`.
Conditions and Set/Call values use Godot's `Expression` syntax with the variables available by name
(`gold >= 5 and not has_pass`). `evaluate("...")` is public. Note: integer / integer is an integer division in Godot.
`save_state()` / `load_state(dict)` store variables and the current node (restarts the current line/choice).

## Format
`.kdlg` is JSON (`format: "kiln_dialogue"`, `version: 1`). Portraits are PNGs referenced relative to the file (`portraits/<character>_<expression>.png`).
