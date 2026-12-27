extends Node
## Kiln Kit: map changes with fade, spawn points, camera limits.
## Autoload name: KilnMaps

signal map_changed(scene_path: String, spawn: String)

var current_spawn := ""
var busy := false
var current_map := ""
var show_quest_markers := true


func _ready() -> void:
	_hook_quests.call_deferred()


func _hook_quests() -> void:
	# Also when the game changes the scene itself, without `go`.
	get_tree().scene_changed.connect(refresh_quest_markers)
	var quests := get_node_or_null("/root/KilnQuests")
	if quests == null:
		return
	for name in ["started", "updated", "completed", "failed"]:
		quests.connect(name, func(_id: String) -> void: refresh_quest_markers())


## Changes to another scene with a fade, then puts the player at the named spawn point. Ignored while a change is running.
func go(scene_path: String, spawn: String = "start", fade_time: float = 0.3) -> void:
	if busy:
		return
	busy = true
	var ui := get_node_or_null("/root/KilnNarration")
	if ui != null:
		await ui.fade(Color.BLACK, fade_time)
	var tree := get_tree()
	var err := tree.change_scene_to_file(scene_path)
	if err != OK:
		push_error("KilnMaps: cannot load " + scene_path)
		busy = false
		if ui != null:
			await ui.fade_in(fade_time)
		return
	await tree.process_frame
	await tree.process_frame
	current_spawn = spawn
	current_map = scene_path
	place_player(spawn)
	if ui != null:
		await ui.fade_in(fade_time)
	busy = false
	map_changed.emit(scene_path, spawn)


## Moves the node in group "kiln_player" to the spawn point (group "kiln_spawn", matched by spawn_name or node name; the first one when none match).
func place_player(spawn: String) -> void:
	var tree := get_tree()
	var player := tree.get_first_node_in_group("kiln_player") as Node2D
	if player == null:
		return
	var spawns := tree.get_nodes_in_group("kiln_spawn")
	var chosen: Node2D = null
	for m in spawns:
		if str(m.get("spawn_name")) == spawn or m.name == spawn:
			chosen = m
			break
	if chosen == null and spawns.size() > 0:
		chosen = spawns[0]
	if chosen == null:
		return
	player.global_position = chosen.global_position
	if player.has_method("face") and chosen.get("facing") != null:
		player.face(str(chosen.get("facing")))
	if player.has_method("fit_camera"):
		player.fit_camera()


## Puts a "!" over each spawn point an active quest points at on this map (see KilnQuests.markers_for).
func refresh_quest_markers() -> void:
	var tree := get_tree()
	for old in tree.get_nodes_in_group("kiln_quest_marker"):
		old.queue_free()
	var quests := get_node_or_null("/root/KilnQuests")
	if quests == null or not show_quest_markers:
		return
	var map := tree.current_scene.scene_file_path if tree.current_scene != null else ""
	for entry in quests.markers_for(map):
		for spot in tree.get_nodes_in_group("kiln_spawn"):
			if str(spot.get("spawn_name")) != entry["spawn"] and spot.name != entry["spawn"]:
				continue
			var mark := Label.new()
			mark.name = "QuestMarker_" + str(entry["quest"])
			mark.text = "!"
			mark.tooltip_text = str(entry["text"])
			mark.add_theme_font_size_override("font_size", 28)
			mark.add_theme_color_override("font_color", Color(1.0, 0.8, 0.2))
			mark.add_theme_color_override("font_outline_color", Color.BLACK)
			mark.add_theme_constant_override("outline_size", 6)
			mark.position = Vector2(-6, -48)
			mark.z_index = 50
			mark.add_to_group("kiln_quest_marker")
			spot.add_child(mark)
			var bob := mark.create_tween().set_loops()
			bob.tween_property(mark, "position:y", -56.0, 0.5)
			bob.tween_property(mark, "position:y", -48.0, 0.5)


## Bounding rectangle (in global pixels) of every TileMapLayer under `root`.
func map_rect(root: Node) -> Rect2:
	var rect := Rect2()
	var first := true
	var stack: Array = [root]
	while stack.size() > 0:
		var n: Node = stack.pop_back()
		for c in n.get_children():
			stack.append(c)
		if n is TileMapLayer and n.tile_set != null:
			var used: Rect2i = n.get_used_rect()
			if used.size == Vector2i.ZERO:
				continue
			var ts: Vector2i = n.tile_set.tile_size
			var r := Rect2(n.global_position + Vector2(used.position * ts), Vector2(used.size * ts))
			rect = r if first else rect.merge(r)
			first = false
	return rect


## Sets up drawing order for a top-down map: the root and every TileMapLayer named like objects/walls/props sort by
## Y (things lower on screen draw in front), layers named ground/floor/below draw under, above/roof/top draw over.
## Returns how many layers were changed.
func setup_layers(root: Node = null) -> int:
	var scene := root if root != null else get_tree().current_scene
	if scene == null:
		return 0
	if scene is Node2D:
		scene.y_sort_enabled = true
	var changed := 0
	for layer in scene.find_children("*", "TileMapLayer", true, false):
		var n := String(layer.name).to_lower()
		if n.contains("ground") or n.contains("floor") or n.contains("below") or n.contains("base"):
			layer.z_index = -1
			layer.y_sort_enabled = false
		elif n.contains("above") or n.contains("roof") or n.contains("top") or n.contains("over"):
			layer.z_index = 1
			layer.y_sort_enabled = false
		else:
			layer.z_index = 0
			layer.y_sort_enabled = true
		changed += 1
	return changed


## Gives every tile whose custom data "solid" is true (or whose atlas id is in [param solid_ids]) a full-size
## collision square on physics layer 0 of the tile set, so painted walls block without drawing shapes by hand.
func make_solid_tiles(layer: TileMapLayer, solid_ids: Array = []) -> int:
	if layer == null or layer.tile_set == null:
		return 0
	var tiles := layer.tile_set
	if tiles.get_physics_layers_count() == 0:
		tiles.add_physics_layer()
	var has_flag := tiles.get_custom_data_layer_by_name("solid") >= 0
	var made := 0
	for source_index in tiles.get_source_count():
		var source := tiles.get_source(tiles.get_source_id(source_index)) as TileSetAtlasSource
		if source == null:
			continue
		var half := Vector2(tiles.tile_size) / 2.0
		for i in source.get_tiles_count():
			var coords := source.get_tile_id(i)
			var data := source.get_tile_data(coords, 0)
			var solid: bool = (has_flag and bool(data.get_custom_data("solid"))) or solid_ids.has(coords)
			if not solid or data.get_collision_polygons_count(0) > 0:
				continue
			data.add_collision_polygon(0)
			data.set_collision_polygon_points(0, 0, PackedVector2Array([-half, Vector2(half.x, -half.y), half, Vector2(-half.x, half.y)]))
			made += 1
	return made
