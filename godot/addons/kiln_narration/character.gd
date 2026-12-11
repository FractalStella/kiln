@tool
class_name KilnCharacter
extends Resource
## One character of the story: who is speaking and how they look in the text box. Listed in a KilnCharacters resource
## (res://kiln/cast.tres), which Kiln's Forge edits too (Hub > Cast). KilnNarration.cast reads it.

## Name the story uses (a dialogue's speaker, a gallery moment's cast).
@export var id := ""
@export var name := ""
## Colour of the name in the text box.
@export var color := Color(1.0, 0.48, 0.18)
## {expression: picture path}. A path can be a picture, or a scene (a rigged character from Kiln's Rig or Model) drawn
## live: its "idle" animation plays, "talk" while a line types. "default" is used when an expression is missing.
@export var portraits := {}
## Typing speed of this character's lines (1 = normal, 0.5 = slow).
@export var text_speed := 1.0
## A short sound played while this character's lines type (empty: the text box's own).
@export_file var blip := ""
## Pitch of that sound (1 = as recorded).
@export var blip_pitch := 1.0
## Lip-sync mouth pictures per expression: {expression: {"closed": path, "half": path, "open": path}}.
@export var mouths := {}
## Other portrait sets: {outfit name: {"unlock": a gallery moment id or "", "portraits": {expression: path}}}.
@export var outfits := {}
## Folder of this character's voice files.
@export_dir var voice_folder := ""
## Clips for a voice room (KilnMusicRoom with voices on): [{"id", "title", "path", "unlock"}].
@export var voice_clips: Array = []
@export_multiline var notes := ""


## A character from a mod's cast.json entry.
static func from_dict(d: Dictionary) -> KilnCharacter:
	var c := KilnCharacter.new()
	c.id = str(d.get("id", ""))
	c.name = str(d.get("name", c.id))
	if str(d.get("color", "")) != "":
		c.color = Color.html(str(d["color"]))
	c.portraits = d.get("portraits", {})
	c.text_speed = float(d.get("text_speed", 1.0))
	c.blip = str(d.get("blip", ""))
	c.blip_pitch = float(d.get("blip_pitch", 1.0))
	c.mouths = d.get("mouths", {})
	c.outfits = d.get("outfits", {})
	c.voice_folder = str(d.get("voice", ""))
	c.voice_clips = d.get("voice_clips", [])
	c.notes = str(d.get("notes", ""))
	return c
