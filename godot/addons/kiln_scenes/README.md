# Kiln scenes

Click-through scenes (visual-novel style) for Godot, usable without Kiln.

1. Make a `KilnSceneBook` resource (New Resource > KilnSceneBook): title, look, labels, and its `scenes`.
2. Each `KilnScene`: background, character (a SpriteFrames), where it stands, music, and its `steps`.
3. Each `KilnSceneStep`: the clip the character plays, the speaker and line, a background or picture change, and its `sounds` (`KilnSceneSound`).
4. Put a `KilnSceneMenu` (title screen, one button per scene) or a `KilnScenePlayer` (one scene) in a scene and set its `book`.

`KilnScenePlayer` signals `left` (the user asked for the menu, or the last scene ended) and `step_changed(scene_index, step_index)`. Keys: Right, Enter or Space next, Left back, Esc menu; a click also goes on.

Kiln's Scenes module fills the book for you: its export writes the book (`scenes.tres`), the pictures, sounds and characters, and a `menu.tscn` that plays it.
