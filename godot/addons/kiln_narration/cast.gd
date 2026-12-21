class_name KilnCast
extends Node
## Kiln Kit: the game's characters at run time: names, portraits (pictures or live animated scenes), outfits, voice
## clips. KilnNarration makes one as its child: use it as KilnNarration.cast. Characters: res://kiln/cast.tres
## (a KilnCharacters resource, edited in the inspector or in Forge's Hub > Cast); mods add theirs from cast.json.
## The outfits worn are KilnNarration's state, saved with it.

const FILE := "res://kiln/cast.tres"

## {id: KilnCharacter}
var characters := {}
## The outfit each character wears now, {id: outfit name}.
var worn := {}


func _ready() -> void:
	add_to_group("kiln_mod_readers")
	load_all()


## Reads the characters again (mods merged in). Called on start; call it after changing the file.
func load_all() -> void:
	characters = {}
	if ResourceLoader.exists(FILE):
		var book: Variant = load(FILE)
		if book is KilnCharacters:
			for c in book.characters:
				if c != null:
					characters[c.id] = c
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		for layer in mods.layers("cast"):
			if layer.get("resource") is KilnCharacters:
				for c in layer["resource"].characters:
					if c != null:
						characters[c.id] = c
			elif layer.get("data") is Array:
				for e in layer["data"]:
					if e is Dictionary:
						var c := KilnCharacter.from_dict(e)
						characters[c.id] = c


## The character with this id, or null.
func character(id: String) -> KilnCharacter:
	return characters.get(id)


## The translated display name of a character (its id when it has none).
func character_name(id: String) -> String:
	var c := character(id)
	return tr(c.name if c != null and c.name != "" else id)


## The portrait of a character for an expression ("default" when the expression is missing), or null.
func portrait(id: String, expression: String = "default") -> Texture2D:
	var c := character(id)
	if c == null:
		return _made.get(id)
	return portrait_of(c, expression)


## The portrait of a character resource (one listed in cast.tres or one of your own) for an expression.
func portrait_of(c: KilnCharacter, expression: String = "default") -> Texture2D:
	var id := c.id
	if _made.has(id):
		return _made[id]
	var ports: Dictionary = c.portraits
	var dress: Dictionary = c.outfits.get(outfit(id), {})
	if not (dress.get("portraits", {}) as Dictionary).is_empty():
		ports = dress["portraits"]
	var path := str(ports.get(expression, ports.get("default", "")))
	if path != "" and (path.ends_with(".tscn") or path.ends_with(".scn")) and ResourceLoader.exists(path):
		return animated_portrait(path, expression)
	if path != "" and ResourceLoader.exists(path):
		return load(path) as Texture2D
	return null


# ---- animated and player-made portraits ------------------------------------------
const STAGE := Vector2i(512, 512)

var _stages := {}
## Portraits made while the game runs, {id: Texture2D} (see KilnCharacterCreator).
var _made := {}


## A portrait drawn live from a scene (a rigged character from Kiln's Rig or Model). Its "idle" animation plays, "talk" while a line types, and an animation named after the expression wins over idle.
func animated_portrait(path: String, expression: String = "default") -> Texture2D:
	var stage: SubViewport = _stages.get(path)
	if stage == null:
		var scene := load(path) as PackedScene
		if scene == null:
			return null
		stage = SubViewport.new()
		stage.size = STAGE
		stage.transparent_bg = true
		stage.own_world_3d = true
		stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		add_child(stage)
		var actor := scene.instantiate()
		stage.add_child(actor)
		_frame_actor(stage, actor)
		_stages[path] = stage
	stage.set_meta("mood", expression)
	_play_on(stage, false)
	return stage.get_texture()


func _frame_actor(stage: SubViewport, actor: Node) -> void:
	if actor is Node3D:
		var box := AABB()
		var first := true
		for mesh in actor.find_children("*", "MeshInstance3D", true, false):
			var part: AABB = (actor as Node3D).global_transform.affine_inverse() * mesh.global_transform * mesh.get_aabb()
			box = part if first else box.merge(part)
			first = false
		if first:
			box = AABB(Vector3(-0.5, 0.0, -0.5), Vector3(1.0, 1.7, 1.0))
		var camera := Camera3D.new()
		camera.projection = Camera3D.PROJECTION_ORTHOGONAL
		camera.size = maxf(box.size.y, box.size.x) * 1.08
		stage.add_child(camera)
		camera.position = box.get_center() + Vector3(0.0, 0.0, box.size.length() * 2.0)
		camera.look_at(box.get_center())
		var light := DirectionalLight3D.new()
		light.rotation_degrees = Vector3(-35.0, 30.0, 0.0)
		stage.add_child(light)
		return
	var area := Rect2()
	var empty := true
	for item in [actor] + actor.find_children("*", "CanvasItem", true, false):
		var local := Rect2()
		if item is Sprite2D and item.texture != null:
			local = item.get_rect()
		elif item is Polygon2D and not item.polygon.is_empty():
			local = Rect2(item.polygon[0], Vector2.ZERO)
			for point in item.polygon:
				local = local.expand(point)
		else:
			continue
		var placed: Rect2 = item.get_global_transform() * local
		area = placed if empty else area.merge(placed)
		empty = false
	if not empty and actor is Node2D:
		var fit := minf(STAGE.x / maxf(area.size.x, 1.0), STAGE.y / maxf(area.size.y, 1.0))
		stage.canvas_transform = Transform2D(0.0, Vector2(fit, fit), 0.0, Vector2(STAGE) * 0.5 - area.get_center() * fit)


func _play_on(stage: SubViewport, talking: bool) -> void:
	var players := stage.find_children("*", "AnimationPlayer", true, false)
	if players.is_empty():
		return
	var player: AnimationPlayer = players[0]
	var mood := str(stage.get_meta("mood", "default"))
	var wanted: Array = ["talk_" + mood, "talk"] if talking else [mood, "idle"]
	for name in wanted:
		if player.has_animation(name):
			if player.current_animation != name:
				player.play(name)
			return
	if player.has_animation("idle"):
		player.play("idle")


## Starts or stops the talking animation of an animated portrait. The text box calls this while a line types.
func portrait_talking(picture: Texture2D, talking: bool) -> void:
	for stage in _stages.values():
		if stage.get_texture() == picture:
			_play_on(stage, talking)
			for mouth in stage.find_children("*", "Node", true, false):
				if mouth.has_method("start_text"):
					if talking:
						mouth.start_text("la la la la la la la la la la la la la la la la")
					else:
						mouth.stop_text()


## Gives a character a picture made while the game runs (see KilnCharacterCreator). Pass null to go back to its portraits.
func set_custom_portrait(id: String, picture: Texture2D) -> void:
	if picture == null:
		_made.erase(id)
	else:
		_made[id] = picture


# ---- wardrobe and voice clips ----------------------------------------------------
## A character's outfits: {"name": {"unlock": "moment id or empty", "portraits": {...}}}.
func outfits(id: String) -> Dictionary:
	var c := character(id)
	return c.outfits if c != null else {}


## True when the outfit is free or has been unlocked.
func is_outfit_unlocked(id: String, outfit_name: String) -> bool:
	if not outfits(id).has(outfit_name):
		return false
	return _open_by(str(outfits(id)[outfit_name].get("unlock", "")))


## The outfit the character wears now.
func outfit(id: String) -> String:
	return str(worn.get(id, ""))


## Dresses a character. An empty name goes back to the usual portraits.
func set_outfit(id: String, outfit_name: String) -> bool:
	if outfit_name != "" and not is_outfit_unlocked(id, outfit_name):
		return false
	if outfit_name == "":
		worn.erase(id)
	else:
		worn[id] = outfit_name
	return true


## Every voice clip of the cast as "character/clip".
func voice_ids() -> Array:
	var out := []
	for who in characters:
		for clip in characters[who].voice_clips:
			out.append("%s/%s" % [who, str(clip.get("id", ""))])
	return out


## A voice clip by its key (who/clip id), with the character's name as artist.
func voice_clip(key: String) -> Dictionary:
	var parts := key.split("/", true, 1)
	var c := character(parts[0]) if parts.size() == 2 else null
	if c == null:
		return {}
	for clip in c.voice_clips:
		if str(clip.get("id", "")) == parts[1]:
			var found: Dictionary = (clip as Dictionary).duplicate()
			found["artist"] = c.name if c.name != "" else c.id
			return found
	return {}


## True when the voice clip may be played in the voice room.
func is_voice_unlocked(key: String) -> bool:
	return not voice_clip(key).is_empty() and _open_by(str(voice_clip(key).get("unlock", "")))


# Outfits and voice clips open with the gallery's unlocks (KilnGallery); without it only free ones are open.
func _open_by(rule: String) -> bool:
	if rule == "" or rule == "always":
		return true
	var gallery := get_node_or_null("/root/KilnGallery")
	return gallery != null and gallery.is_open(rule)


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	load_all()
