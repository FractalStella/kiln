# KILN Dialogue addon

Plays branching dialogue written in Kiln's Story module.

## Install
1. Copy this folder to `res://addons/kiln_dialogue/` and the Narration package to `res://addons/kiln_narration/` (the KILN export already did both).
2. Put the exported `dialogue/` folder (the `.inkjson` file and its `portraits/`) anywhere in your project.

The stories are [Ink](https://www.inklestudios.com/ink/). They are played by `KilnInk`, which is part of Kiln's engine and export templates: a plain Godot does not have it.

## Play it: KilnDialogueBox
Add a **KilnDialogueBox** node (Add Node), set *Dialogue File* (and optionally *Graph Name*) in the inspector, run the scene.
It shows the lines through **KilnNarration** (package `kiln_narration`): the same text box, choices, backlog, Auto/Skip and player settings as the rest of the game. When KilnNarration is not an autoload, the box makes its own.
Inspector: *Autostart*, *Hide When Finished*, *Share Variables* (off by default: when on, the dialogue's variables are read from and written to KilnSave's variables).

```gdscript
await $KilnDialogueBox.play("res://dialogue/story.inkjson", "Intro")   # returns when the conversation ends
$KilnDialogueBox.finished.connect(func(): door.open())
$KilnDialogueBox.choice_made.connect(func(index): ...)
$KilnDialogueBox.dialogue.register_function("give_item", func(item): inventory.add(item))
```
To go on in the middle of a conversation, keep `dialogue.save_state()` in your save and give it back: `play(file, graph, place)`. The scene around it (who stands where, the background) is the game's own to keep.
A conversation that a loaded save cuts off never finishes: `play()` does not return and `finished` is not emitted, so what waited for it can't go on in the loaded game. `stopped` is emitted in both cases. A conversation started over another one on the same box ends both.

From KilnEvents: `{"c": "dialogue", "file": "res://dialogue/story.inkjson", "graph": "Intro"}` does the same.

## Your own display: KilnDialogue
To draw the dialogue yourself, use the runner directly:
```gdscript
var dlg := KilnDialogue.new()
add_child(dlg)
dlg.load_dialogue("res://dialogue/story.inkjson")   # or set `dialogue_file` in the inspector
dlg.register_function("give_item", func(item): inventory.add(item))
dlg.line_shown.connect(func(speaker, text, expression, portrait, tags): ...)
dlg.choices_shown.connect(func(options): ...)       # each option: {text, index}
dlg.dialogue_finished.connect(func(): ...)
dlg.start("Sample: The Gatekeeper")
# advance on click:   dlg.advance()
# answer a choice:    dlg.choose(position in the options list)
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
| `node_entered(graph_id, node_id)` | every line, choice and wait the conversation comes to. |

## Variables, expressions, saving
Variables come from the story's own defaults: `set_variable()`, `get_variable()`.
Conditions and values in the story are Ink's. `evaluate("...")` works out a Godot expression over the story's variables.
`save_state()` / `load_state(dict)` store the variables, the place in the story and which options were taken; loading shows the current line again; a choice comes back with the line that led to it, and `advance()` then shows its options. A save still loads after the story changed: it goes on from the last choice, or from the start of its conversation when that choice is gone. When the conversation itself is gone or was renamed, only the variables come back and no conversation is open. Saves from before Ink load too, at the start of their conversation.

A story that goes in circles without a line or a choice stops with an error instead of hanging the game.

## Coming from .kdlg
Before December 2026 stories were `.kdlg` files with their own importer. Save the story again in Kiln, which writes the `.inkjson`; paths to a `.kdlg` in scenes and events then find it. In your own scripts:
- Set `dialogue_file` or call `load_dialogue(path)`: the `dialogue` resource and its class are gone.
- Use `set_variable()`: `variables` is a copy now.
- `start()` takes only the conversation, and `rng` is gone: Ink rolls for itself.

## Format
`.inkjson` is Ink's compiled JSON (`inkVersion`, `root`, `listDefs`), so any Ink player can read it. Kiln adds `"kiln": "story/ink"`, `"format": 1` and `"story"`: what Ink has no place for (characters with their colours and portraits, the conversations and their nodes, the functions). Portraits are PNGs with paths relative to the file (`portraits/<character>_<expression>.png`).

## A story written without Kiln
Any Ink file compiled to JSON plays here, without the `"story"` part: its knots are the conversations. Open the `.ink` file in Kiln's Story to get the rest, or write the lines like this:

```ink
VAR gold = 0
EXTERNAL give_item(item)

=== gate ===
Guard: Halt! {gold} gold to pass. # expression: angry # side: left
+ {gold >= 10} [Pay]
    ~ gold = gold - 10
    ~ give_item("pass")
    Go on, then. # wait: 0.5
    -> END
+ [Leave] -> END
```

- `Name: text` gives the line its speaker; the name shows as written.
- Tags on a line: `expression`, `side` and `wait` (seconds before the line); every other tag is in `tags` of `line_shown`.
- A function needs `register_function` in the game; `function_called` is sent for each call.
