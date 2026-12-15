# KILN Dialogue addon

Plays branching dialogue written in Kiln's Story module.

## Install
1. Copy this folder to `res://addons/kiln_dialogue/` and the Narration package to `res://addons/kiln_narration/` (the KILN export already did both).
2. *Project > Project Settings > Plugins* > enable **KILN Dialogue** (it imports `.kdlg` files as `KilnDialogueResource`).
3. Put the exported `dialogue/` folder (the `.kdlg` file and its `portraits/`) anywhere in your project.

## Play it: KilnDialogueBox
Add a **KilnDialogueBox** node (Add Node), set *Dialogue File* (and optionally *Graph Name*) in the inspector, run the scene.
It shows the lines through **KilnNarration** (package `kiln_narration`): the same text box, choices, backlog, Auto/Skip and player settings as the rest of the game. When KilnNarration is not an autoload, the box makes its own.
Inspector: *Autostart*, *Hide When Finished*, *Share Variables* (off by default: when on, the dialogue's variables are read from and written to KilnSave's variables).

```gdscript
await $KilnDialogueBox.play("res://dialogue/story.kdlg", "Intro")   # returns when the conversation ends
$KilnDialogueBox.finished.connect(func(): door.open())
$KilnDialogueBox.choice_made.connect(func(index): ...)
$KilnDialogueBox.dialogue.register_function("give_item", func(item): inventory.add(item))
```
From KilnEvents: `{"c": "dialogue", "file": "res://dialogue/story.kdlg", "graph": "Intro"}` does the same.

## Your own display: KilnDialogue
To draw the dialogue yourself, use the runner directly:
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
| `node_entered(graph_id, node_id)` | every node the runner enters. |

## Variables, expressions, saving
Variables come from the file's defaults: `set_variable()`, `get_variable()`, `variables`.
Conditions and Set/Call values use Godot's `Expression` syntax with the variables available by name
(`gold >= 5 and not has_pass`). `evaluate("...")` is public. Note: integer / integer is an integer division in Godot.
`save_state()` / `load_state(dict)` store variables and the current node (restarts the current line/choice).

## Format
`.kdlg` is JSON whose first keys are `"kiln": "story/dialogue"` and `"format": 1`. Portraits are PNGs referenced relative to the file (`portraits/<character>_<expression>.png`).

## Writing a .kdlg without Kiln
A `.kdlg` file is JSON. Kiln's Story module writes it, but you can write or generate it yourself:

```json
{
  "kiln": "story/dialogue", "format": 1, "name": "gate",
  "characters": [{"id": "guard", "name": "Guard", "color": "#e0a040", "portraits": {"neutral": "portraits/guard_neutral.png"}}],
  "variables": [{"name": "gold", "type": "int", "default": 0}],
  "functions": [{"name": "give_item", "args": ["item"], "description": "Adds an item"}],
  "graphs": [{"id": "g1", "name": "The Gatekeeper", "start": "s", "nodes": {
    "s":  {"id": "s",  "type": "start", "next": "l1"},
    "l1": {"id": "l1", "type": "line", "speaker": "guard", "expression": "neutral", "text": "Halt! {gold} gold to pass.", "side": "left", "tags": "", "next": "c1"},
    "c1": {"id": "c1", "type": "choice", "options": [
      {"text": "Pay", "cond": "gold >= 10", "next": "p", "once": false},
      {"text": "Leave", "cond": "", "next": "e", "once": false}]},
    "p":  {"id": "p",  "type": "set", "variable": "gold", "op": "-=", "value": "10", "next": "e"},
    "e":  {"id": "e",  "type": "end"}
  }}]
}
```

Node types (`type`), each with its `id`:
- `start`: `next`.
- `line`: `speaker` (a character id), `expression` (a portrait name), `text`, `side`, `tags`, `next`. `{variable}` in the text shows a variable's value.
- `choice`: `options`, each `{text, cond, next, once}`; `cond` empty means always shown, `once` hides it after it was picked.
- `condition`: `expr` (a Godot expression over the variables, e.g. `gold >= 10 and met_guard`), `t` (next when true), `f` (next when false).
- `set`: `variable`, `op` (`=`, `+=`, `-=`), `value`, `next`.
- `call`: `fn` (a function registered with `register_function`), `args`, `next`.
- `jump`: `graph` (a graph id), `node` (a node id, empty for its start).
- `random`: `outs`, each `{weight, next}`.
- `wait`: `seconds`, `next`.
- `end`: ends the conversation (any unknown type ends it too).

Variable `type` is `int`, `float`, `bool` or `string`. Portraits are paths relative to the `.kdlg` file.
