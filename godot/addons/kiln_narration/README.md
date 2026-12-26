# Narration (KilnNarration)

How the story plays on screen: the text box (typewriter, name, portrait, BBCode, ruby text), choices, a full-screen NVL page, the backlog, Auto and Skip, the player's settings screen and the save/load screen, plus fades, screen shake and toasts.

## Install
Copy this folder to `res://addons/kiln_narration/` (Kiln's exports and Forge's Packages panel do it) and add `narration.gd` as an autoload named **KilnNarration** (*Project > Project Settings > Globals*). `KilnDialogueBox` (package kiln_dialogue) makes its own when the autoload is missing.

Optional packages it uses when they are there:
- **Saves and settings** (`KilnSave`): player settings (text speed, auto wait, volumes, skip unread text, autosave, look) and the save/load screen; the read lines (`seen`, which Skip stops at) are saved with each slot. Without it the defaults are used and the slot buttons are off; a game with its own save system keeps `get_state()` / `set_state()`.
- Translations are Godot's own (`tr()`, the `.po` files Kiln's Forge writes in `res://kiln/i18n/`): the screens' fixed labels follow a language switch, and the settings screen lists the loaded languages.
- **Kiln Base** comes along: its window and signs draw the screens.
- **Visual novel** (`KilnVN`): Auto waits for the voice line; the backlog replays voices.

## Use
Everything that waits is a coroutine:
```gdscript
await KilnNarration.say("Mira", "Hello [b]you[/b].", {"portrait": tex, "id": "intro_1"})
await KilnNarration.say(mira, "Hello.", {"face": "smile"})   # a KilnCharacter: its name, colour, portrait, speed
await KilnNarration.say_as("mira", "smile", "Hello.")        # the same from a character id
var pick: int = await KilnNarration.choose(["Stay", "Leave"], "What now?", 5.0)   # 5 s timer, then the first one
await KilnNarration.fade(Color.BLACK, 0.5)
KilnNarration.toast("Saved")
KilnNarration.open_settings()
KilnNarration.open_slots("save")
```
`say` options: `portrait`, `color` (name colour), `voice`, `speed` (times the player's text speed), `blip`, `blip_pitch`, `id` (keeps the line's read state across languages; give a stable one), `retranslate` (a callable returning `[name, text]` after a language switch), `teller`.

A line or choice ends when the scene that shows it is gone, also when it goes away in the middle of a sentence: the box, its buttons and the log close. Code that lives longer than a scene (an autoload) gives itself as `teller` and its story goes on in the next scene. A new game and a loaded one start with an empty log.

The text box is on canvas layer 50; the settings, save slots, log and toasts are on 80. Give the CanvasLayer of your own pause menu a number in between, such as 70.

Player controls: click, Enter or Space goes on; holding Ctrl skips read lines (define an input action `kiln_skip` to use another key); the mouse wheel up opens the backlog; Auto, Skip and Log buttons sit at the top right.

## Characters
Characters are a **KilnCharacters** resource, `res://kiln/cast.tres`, holding one **KilnCharacter** each: id, name, name colour, portraits per expression (a picture, or a Rig / Model scene drawn live with its idle and talk animations), typing speed, lip-sync mouths, outfits, voice folder and voice-room clips. Edit it in the inspector or in Forge (Hub > Cast). At run time they are `KilnNarration.cast` (a **KilnCast**):
```gdscript
KilnNarration.cast.character_name("mira")
KilnNarration.cast.portrait("mira", "smile")
KilnNarration.cast.set_outfit("mira", "coat")   # outfits locked by a gallery moment open with KilnGallery
```
A dialogue line (.inkjson) whose speaker id matches a character uses that character's name, colour and portraits. The outfits worn are saved with Narration's state.

## Looks
Text box looks are Godot resources: a **KilnNarrationLooks** saved as `res://kiln/narration_looks.tres`, holding **KilnNarrationSkin** looks (colours, box edges, picture, font, typing sound) and the name of the active one. Edit it in the inspector or in Kiln's Forge (Systems > Text boxes). Players can pick a look in the settings screen when there are several; `KilnNarration.apply_skin(name_or_look)` switches in code, and KilnEvents' `{"c": "skin", "name": "Night"}` from an event.

## In a game
A short scene with a choice, then a fade to the next map:
```gdscript
# intro.gd
@export var mira: KilnCharacter   # drag the character in from res://kiln/cast.tres

func _ready() -> void:
	await KilnNarration.say(mira, "You're finally awake.", {"face": "smile"})
	var pick: int = await KilnNarration.choose(["Where am I?", "Who are you?"])
	if pick == 0:
		await KilnNarration.say(mira, "The old lighthouse.")
	else:
		await KilnNarration.say(mira, "A friend. For now.", {"face": "sly"})
	await KilnNarration.fade(Color.BLACK, 0.5)
	get_tree().change_scene_to_file("res://maps/lighthouse.tscn")
	KilnNarration.fade_in(0.5)
```
For longer branching scenes, write them in Story and play them with a KilnDialogueBox (Dialogue package).
