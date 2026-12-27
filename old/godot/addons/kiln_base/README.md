# Kiln Base

What several Kiln packages share. It installs with the packages that need it, and yours can use it too (`"requires": ["base"]`).

## KilnWindow: a window over the game
A dimmed screen, a panel in the middle, a title, and Close, which Esc and the gamepad's back button press too.
```gdscript
var window := KilnWindow.new("Journal", Vector2(620, 460), KilnWindow.look())   # without a look: your theme's panel
window.column.add_child(tabs)
window.add_scroll(list, 300)
window.add_close()                 # last, so it stands under the rest
window.closed.connect(close)       # you take the window away
add_child(window)
```

With `add_scroll(list, 0, true)` the window is as tall as the list, and scrolls only when the game's window is too low for it.

## KilnSign: small signs that every game can show
`KilnSign.picture("tick", 16)` is a white picture of a sign (triangle, down, right, square, diamond, star, cross, tick, heart, disc, club); `modulate` colours it. A letter such as ✔ is missing in Godot's own font, so on the web it would be an empty box.

## KilnKept: data of the player or of the save slot
For a node with `get_state()` and `set_state(data)`. Project Settings > `kiln/<id>/scope` says where the data goes: `player` (default) is `user://<id>.json`, whatever save slot is played; `save` is each save slot, through the Save package (without it the data lasts until the game closes).
```gdscript
var _kept := KilnKept.new(self, "achievements")
func _ready() -> void: _kept.start()
func _changed() -> void: _kept.write()
```

## KilnHandler: a script the game sets in the project
`KilnHandler.from_setting("kiln/quests/rewards", KilnQuestRewards)` gives the script or resource at the path in that setting, or a new `KilnQuestRewards` when the setting is empty or names something else.
