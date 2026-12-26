# Gallery (KilnGallery)

CGs, scene replays and picture pages the player unlocks while playing, a gallery screen with silhouettes, and a music room.

## Set up
- Add `gallery.gd` as an autoload named **KilnGallery** (Kiln's Forge does it when you install the package).
- List the moments in `res://kiln/moments.json` and the music in `res://kiln/music.json` (Forge: Hub > Moments, Data > Music).
- Show them: put a **KilnGalleryView** or a **KilnMusicRoom** in any scene. Both fill themselves.

## Use
```gdscript
KilnGallery.unlock("beach_cg")          # signals unlocked(id) the first time
KilnGallery.unlock_track("title")       # signals track_unlocked(id)
KilnGallery.is_unlocked("beach_cg")
KilnGallery.completion()                # 0.0 to 1.0
KilnGallery.replay_starting.connect(func(id, option): ...)   # the version the player picked
```
A moment is `{"id", "title", "kind": "scene" | "events" | "dialogue" | "image", "path", "thumb", "tags", "cast", "variants", "options", "pages", "free_look"}`. Tags and cast make the gallery's filters.

## Where unlocks are kept
Project Settings > `kiln/gallery/scope`:
- `player` (default): kept for the player in `user://gallery.json`, whatever save slot is played, as most galleries do.
- `save`: kept in each save slot. With KilnSave in the game this is automatic; with your own save system call `get_state()` / `set_state(data)`.

## Censored versions
A moment's `"variants": {"mosaic": "res://...", "bars": "..."}` are played instead of `path` when the censor mode is set: the build's (`res://kiln/build.json`, written by Forge's Build profiles) or the player's own (KilnSave setting `censor`).

## In a game
Unlock a CG at the end of a scene, and open the gallery from the title screen:
```gdscript
# beach_scene.gd
func _on_scene_finished() -> void:
	KilnGallery.unlock("beach_cg")

# title.gd
func _on_extras_pressed() -> void:
	var view := KilnGalleryView.new()
	view.closed.connect(view.queue_free)
	add_child(view)
```
When a replay starts, set the state that version needs:
```gdscript
KilnGallery.replay_starting.connect(func(id: String, option: Dictionary) -> void:
	if id == "beach_cg":
		var swimsuit: bool = option.get("label", "") == "Swimsuit"
		KilnNarration.cast.set_outfit("mira", "swimsuit" if swimsuit else ""))
```
