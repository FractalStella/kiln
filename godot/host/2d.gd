extends "project.gd"

# The outline of the solid pixels of a sprite: "points" in the sprite's own space, "pixels" on its picture. Empty when there are none.
func _sprite_outline(n: Sprite2D) -> Dictionary:
	var none := {"points": PackedVector2Array(), "pixels": PackedVector2Array()}
	var image: Image = n.texture.get_image()
	if image == null:
		return none
	if image.is_compressed():
		image.decompress()
	# One frame of the sheet, inside the region when only a part of the picture shows.
	var shown := Rect2(Vector2.ZERO, image.get_size())
	if n.region_enabled:
		shown = Rect2(n.region_rect).intersection(shown)
	shown.size /= Vector2(n.hframes, n.vframes)
	shown.position += shown.size * Vector2(n.frame_coords)
	if Vector2i(shown.size).x < 1 or Vector2i(shown.size).y < 1:
		return none
	image = image.get_region(Rect2i(shown))
	var bits := BitMap.new()
	bits.create_from_image_alpha(image, 0.1)
	var outlines: Array[PackedVector2Array] = bits.opaque_to_polygons(Rect2i(Vector2i.ZERO, image.get_size()), 2.0)
	if outlines.is_empty():
		return none
	var outline: PackedVector2Array = outlines[0]
	for o in outlines:
		if o.size() > outline.size():
			outline = o
	var rect: Rect2 = n.get_rect()
	var points := PackedVector2Array()
	var pixels := PackedVector2Array()
	for p in outline:
		var share: Vector2 = p / Vector2(image.get_size())
		if n.flip_h:
			share.x = 1.0 - share.x
		if n.flip_v:
			share.y = 1.0 - share.y
		points.append(rect.position + share * rect.size)
		pixels.append(shown.position + p)
	return {"points": points, "pixels": pixels}

func _api_sprite_collision(a):
	var n = _node(a[0])
	if not (n is Sprite2D) or n.texture == null:
		return _err("Pick a sprite with a picture first")
	if n == scene:
		return _err("The scene root has no parent to put a sibling in")
	var points: PackedVector2Array = _sprite_outline(n)["points"]
	if points.is_empty():
		return _err("The picture has no solid pixels")
	var poly := CollisionPolygon2D.new()
	poly.name = "CollisionPolygon2D"
	poly.polygon = points
	poly.transform = n.transform
	return _adopt(n.get_parent(), poly)

func _api_make_bones(a):
	var before := records_made
	var chosen := []
	for path in a[0]:
		var n = _node(path)
		if n != null and n != scene and n is Node2D and not (n is Bone2D) and not (n is Skeleton2D):
			chosen.append(n)
	if chosen.is_empty():
		return _err("Select one or more 2D nodes first, from the start of the limb to the end")
	var first: Node2D = chosen[0]
	var holder: Node = first.get_parent()
	var skeleton: Node = holder
	while skeleton != null and not (skeleton is Skeleton2D) and not (skeleton is Bone2D):
		skeleton = skeleton.get_parent()
	if skeleton == null:
		skeleton = Skeleton2D.new()
		skeleton.name = "Skeleton2D"
		holder.add_child(skeleton, true)
		skeleton.owner = scene
		_record({"k": "tree", "node": skeleton, "parent": holder, "idx": skeleton.get_index(), "present": true, "owned": []})
	else:
		skeleton = holder if holder is Bone2D or holder is Skeleton2D else skeleton
	var under: Node = skeleton
	var made := []
	for n in chosen:
		var bone := Bone2D.new()
		bone.name = str(n.name) + "Bone"
		under.add_child(bone, true)
		bone.owner = scene
		bone.global_position = n.global_position
		bone.rest = bone.transform
		_record({"k": "tree", "node": bone, "parent": under, "idx": bone.get_index(), "present": true, "owned": []})
		var keep: Transform2D = n.global_transform
		var removed := _rm(n)
		bone.add_child(n, true)
		_own_tree(n)
		n.global_transform = keep
		_record({"k": "reparent", "node": n, "old_parent": removed["parent"], "old_idx": removed["idx"], "new_parent": bone, "new_idx": n.get_index()})
		under = bone
		made.append(_path(bone))
	_one_step(before, "Make bones")
	return _ok({"paths": made})

var tile_old = null

func _api_tile_info(a):
	var n = _node(a[0])
	if n == null or not (n is TileMapLayer):
		return _ok({"kind": ""})
	var ts: TileSet = n.tile_set
	if ts == null:
		return _ok({"kind": "tilemap", "has_set": false})
	var wanted: int = int(a[1]) if a.size() > 1 else -1
	var sources := []
	var chosen: TileSetAtlasSource = null
	var chosen_id := -1
	for i in ts.get_source_count():
		var id: int = ts.get_source_id(i)
		var found = ts.get_source(id)
		if found is TileSetAtlasSource and found.texture != null:
			sources.append({"id": id, "kind": "atlas", "name": found.texture.resource_path.get_file()})
			if chosen == null or id == wanted:
				chosen = found
				chosen_id = id
		elif found is TileSetScenesCollectionSource:
			var scenes := []
			for j in found.get_scene_tiles_count():
				var tile_id: int = found.get_scene_tile_id(j)
				var packed = found.get_scene_tile_scene(tile_id)
				scenes.append({"id": tile_id, "path": packed.resource_path if packed != null else ""})
			sources.append({"id": id, "kind": "scenes", "name": "Scenes " + str(id), "scenes": scenes})
	var sets := []
	for t in ts.get_terrain_sets_count():
		var terrains := []
		for k in ts.get_terrains_count(t):
			var color: Color = ts.get_terrain_color(t, k)
			terrains.append({"name": ts.get_terrain_name(t, k), "color": [color.r, color.g, color.b]})
		sets.append({"mode": ts.get_terrain_set_mode(t), "terrains": terrains})
	var base := {"kind": "tilemap", "has_set": chosen != null or sources.size() > 0, "sources": sources, "source": chosen_id, "tile": [ts.tile_size.x, ts.tile_size.y], "cells": n.get_used_cells().size(), "physics": ts.get_physics_layers_count(), "navigation": ts.get_navigation_layers_count(), "occlusion": ts.get_occlusion_layers_count(), "terrain_sets": sets, "patterns": ts.get_patterns_count(), "texture": "", "grid": [1, 1]}
	if chosen != null:
		var sz := chosen.get_atlas_grid_size()
		base["texture"] = chosen.texture.resource_path
		base["grid"] = [sz.x, sz.y]
		if a.size() > 2 and a[2] is Array:
			var coords := Vector2i(int(a[2][0]), int(a[2][1]))
			if chosen.has_tile(coords):
				base["data"] = _tile_data_info(ts, chosen.get_tile_data(coords, 0), coords)
	return _ok(base)

const PEERING := [11, 12, 15, 8, -1, 0, 7, 4, 3]

func _tile_data_info(ts: TileSet, data: TileData, coords: Vector2i) -> Dictionary:
	var shapes := []
	for layer in ts.get_physics_layers_count():
		for i in data.get_collision_polygons_count(layer):
			var points := []
			for p in data.get_collision_polygon_points(layer, i):
				points.append([p.x, p.y])
			shapes.append({"layer": layer, "points": points})
	var nav := []
	for layer in ts.get_navigation_layers_count():
		nav.append(data.get_navigation_polygon(layer) != null)
	var occ := []
	for layer in ts.get_occlusion_layers_count():
		occ.append(data.get_occluder_polygons_count(layer) > 0)
	var bits := []
	for neighbour in PEERING:
		if neighbour < 0:
			bits.append(data.terrain)
		elif data.terrain_set >= 0 and data.is_valid_terrain_peering_bit(neighbour):
			bits.append(data.get_terrain_peering_bit(neighbour))
		else:
			bits.append(-2)
	return {"coords": [coords.x, coords.y], "shapes": shapes, "navigation": nav, "occlusion": occ, "terrain_set": data.terrain_set, "terrain": data.terrain, "bits": bits, "probability": data.probability}

func _api_tileset_edit(a):
	var n = _node(a[0])
	if not (n is TileMapLayer) or n.tile_set == null:
		return _err("Pick a tile layer with a tile set")
	var before: TileSet = n.tile_set
	var own: bool = before.resource_path == "" or before.resource_path.contains("::")
	var ts: TileSet = before.duplicate(true) if own else before
	var kept: TileSet = null if own else before.duplicate(true)
	var action: String = a[1]
	var source_id: int = int(a[2])
	var source = ts.get_source(source_id) if ts.has_source(source_id) else null
	var coords := Vector2i(int(a[3][0]), int(a[3][1]))
	var data: TileData = null
	if source is TileSetAtlasSource and source.has_tile(coords):
		data = source.get_tile_data(coords, 0)
	var value = a[4]
	match action:
		"add_physics":
			ts.add_physics_layer()
		"add_navigation":
			ts.add_navigation_layer()
		"add_occlusion":
			ts.add_occlusion_layer()
		"add_terrain_set":
			ts.add_terrain_set()
			ts.add_terrain(ts.get_terrain_sets_count() - 1)
			ts.set_terrain_name(ts.get_terrain_sets_count() - 1, 0, "Ground")
		"add_terrain":
			ts.add_terrain(int(value))
			ts.set_terrain_name(int(value), ts.get_terrains_count(int(value)) - 1, "Terrain " + str(ts.get_terrains_count(int(value))))
		"terrain_name":
			ts.set_terrain_name(int(value[0]), int(value[1]), str(value[2]))
		"terrain_color":
			ts.set_terrain_color(int(value[0]), int(value[1]), Color(value[2], value[3], value[4]))
		"terrain_mode":
			ts.set_terrain_set_mode(int(value[0]), int(value[1]))
		"add_atlas":
			var texture = load(str(value))
			if not (texture is Texture2D):
				return _err("Could not load that picture")
			var atlas := TileSetAtlasSource.new()
			atlas.texture = texture
			atlas.texture_region_size = ts.tile_size
			ts.add_source(atlas)
			var grid: Vector2i = atlas.get_atlas_grid_size()
			for y in grid.y:
				for x in grid.x:
					atlas.create_tile(Vector2i(x, y))
		"add_scene":
			var packed = load(str(value))
			if not (packed is PackedScene):
				return _err("Pick a scene")
			var collection: TileSetScenesCollectionSource = null
			for i in ts.get_source_count():
				if ts.get_source(ts.get_source_id(i)) is TileSetScenesCollectionSource:
					collection = ts.get_source(ts.get_source_id(i))
			if collection == null:
				collection = TileSetScenesCollectionSource.new()
				ts.add_source(collection)
			collection.create_scene_tile(packed)
		"remove_source":
			if ts.has_source(source_id):
				ts.remove_source(source_id)
		_:
			if data == null:
				return _err("Pick a tile first")
			match action:
				"collision":
					var layer: int = int(value[0])
					var points := PackedVector2Array()
					if str(value[1]) == "full":
						points = _square(ts)
					elif str(value[1]) == "half":
						var half: Vector2 = Vector2(ts.tile_size) * 0.5
						points = PackedVector2Array([Vector2(-half.x, 0), Vector2(half.x, 0), Vector2(half.x, half.y), Vector2(-half.x, half.y)])
					elif str(value[1]) == "slope":
						var corner: Vector2 = Vector2(ts.tile_size) * 0.5
						points = PackedVector2Array([Vector2(-corner.x, corner.y), Vector2(corner.x, -corner.y), Vector2(corner.x, corner.y)])
					elif str(value[1]) == "points":
						for p in value[2]:
							points.append(Vector2(p[0], p[1]))
					data.set_collision_polygons_count(layer, 1 if points.size() > 2 else 0)
					if points.size() > 2:
						data.set_collision_polygon_points(layer, 0, points)
				"navigation":
					var polygon: NavigationPolygon = null
					if bool(value[1]):
						polygon = NavigationPolygon.new()
						polygon.vertices = _square(ts)
						polygon.add_polygon(PackedInt32Array([0, 1, 2, 3]))
					data.set_navigation_polygon(int(value[0]), polygon)
				"occlusion":
					data.set_occluder_polygons_count(int(value[0]), 1 if bool(value[1]) else 0)
					if bool(value[1]):
						var occluder := OccluderPolygon2D.new()
						occluder.polygon = _square(ts)
						data.set_occluder_polygon(int(value[0]), 0, occluder)
				"terrain":
					data.terrain_set = int(value[0])
					if int(value[0]) >= 0:
						data.terrain = int(value[1])
				"bit":
					var neighbour: int = PEERING[int(value[0])]
					if neighbour < 0:
						data.terrain = int(value[1])
					elif data.terrain_set >= 0 and data.is_valid_terrain_peering_bit(neighbour):
						data.set_terrain_peering_bit(neighbour, int(value[1]))
				"probability":
					data.probability = float(value)
				_:
					return _err("Unknown tile set change")
	if own:
		n.tile_set = ts
		_record_prop(n, "tile_set", before, ts, true)
	else:
		ResourceSaver.save(ts, ts.resource_path)
		_record_call("tile set", self, "_tileset_restore", [ts, kept], "_tileset_restore", [ts, ts.duplicate(true)])
	return _ok()

func _tileset_restore(ts: TileSet, snapshot: TileSet):
	var copy: TileSet = snapshot.duplicate(true)
	var path := ts.resource_path
	ts.reset_state()
	for property in copy.get_property_list():
		var name: String = property["name"]
		if int(property["usage"]) & PROPERTY_USAGE_STORAGE and not ["script", "resource_path", "resource_name", "resource_local_to_scene"].has(name):
			ts.set(name, copy.get(name))
	ResourceSaver.save(ts, path)
	ts.emit_changed()

func _line_cells(from: Vector2i, to: Vector2i) -> Array:
	var out := []
	var steps: int = maxi(absi(to.x - from.x), absi(to.y - from.y))
	for i in steps + 1:
		var t: float = 0.0 if steps == 0 else float(i) / float(steps)
		out.append(Vector2i(roundi(lerpf(from.x, to.x, t)), roundi(lerpf(from.y, to.y, t))))
	return out

func _flood_cells(n: TileMapLayer, start: Vector2i) -> Array:
	var wanted := [n.get_cell_source_id(start), n.get_cell_atlas_coords(start)]
	var bounds: Rect2i = n.get_used_rect().grow(1)
	if not bounds.has_point(start):
		bounds = bounds.expand(start).grow(1)
	var seen := {start: true}
	var open := [start]
	var out := []
	while not open.is_empty() and out.size() < 20000:
		var cell: Vector2i = open.pop_back()
		out.append(cell)
		for step in [Vector2i(1, 0), Vector2i(-1, 0), Vector2i(0, 1), Vector2i(0, -1)]:
			var next: Vector2i = cell + step
			if not seen.has(next) and bounds.has_point(next) and n.get_cell_source_id(next) == wanted[0] and n.get_cell_atlas_coords(next) == wanted[1]:
				seen[next] = true
				open.append(next)
	return out

func _api_tile_shape(a):
	var n = _node(a[0])
	if not (n is TileMapLayer) or n.tile_set == null:
		return _err("No tile set")
	var tool: String = a[1]
	var from := _cell_at(n, float(a[2]), float(a[3]))
	var to := _cell_at(n, float(a[4]), float(a[5]))
	var atlas := Vector2i(int(a[6]), int(a[7]))
	var erase: bool = a[8]
	var source: int = int(a[9]) if int(a[9]) >= 0 else n.tile_set.get_source_id(0)
	var scene_tile: int = int(a[10])
	if tool == "pick":
		var found_source: int = n.get_cell_source_id(to)
		if found_source < 0:
			return _ok({"empty": true})
		var coords: Vector2i = n.get_cell_atlas_coords(to)
		return _ok({"source": found_source, "atlas": [coords.x, coords.y], "scene_tile": n.get_cell_alternative_tile(to)})
	var before: PackedByteArray = n.tile_map_data
	var low := Vector2i(mini(from.x, to.x), mini(from.y, to.y))
	var high := Vector2i(maxi(from.x, to.x), maxi(from.y, to.y))
	if tool == "copy":
		var cells: Array[Vector2i] = []
		for y in range(low.y, high.y + 1):
			for x in range(low.x, high.x + 1):
				cells.append(Vector2i(x, y))
		var pattern: TileMapPattern = n.get_pattern(cells)
		if pattern.is_empty():
			return _err("There are no tiles in that box")
		n.tile_set.add_pattern(pattern)
		dirty = true
		return _ok({"pattern": n.tile_set.get_patterns_count() - 1})
	if tool == "stamp":
		var index: int = int(a[11])
		if index < 0 or index >= n.tile_set.get_patterns_count():
			return _err("Pick a pattern")
		n.set_pattern(to, n.tile_set.get_pattern(index))
	else:
		var list := []
		if tool == "line":
			list = _line_cells(from, to)
		elif tool == "rect":
			for y in range(low.y, high.y + 1):
				for x in range(low.x, high.x + 1):
					list.append(Vector2i(x, y))
		elif tool == "fill":
			list = _flood_cells(n, to)
		elif tool == "terrain":
			list = _line_cells(from, to)
		if tool == "terrain":
			var typed: Array[Vector2i] = []
			typed.assign(list)
			n.set_cells_terrain_connect(typed, int(a[11]) >> 8, -1 if erase else int(a[11]) & 255)
		else:
			for cell in list:
				if erase:
					n.erase_cell(cell)
				elif scene_tile >= 0:
					n.set_cell(cell, source, Vector2i.ZERO, scene_tile)
				else:
					n.set_cell(cell, source, atlas, 0)
	if n.tile_map_data != before:
		_record_prop(n, "tile_map_data", before, n.tile_map_data, true)
	return _ok()

func _api_tileset_make(a):
	var n = _node(a[0])
	if n == null or not (n is TileMapLayer):
		return _err("Pick a TileMapLayer node")
	var tex = load(a[1])
	if tex == null or not (tex is Texture2D):
		return _err("Could not load the picture")
	var tw := int(a[2])
	var th := int(a[3])
	if tw < 1 or th < 1:
		return _err("Tile size must be at least 1")
	var ts := TileSet.new()
	ts.tile_size = Vector2i(tw, th)
	var src := TileSetAtlasSource.new()
	src.texture = tex
	src.texture_region_size = Vector2i(tw, th)
	var gx: int = int(tex.get_width()) / tw
	var gy: int = int(tex.get_height()) / th
	for y in gy:
		for x in gx:
			src.create_tile(Vector2i(x, y))
	ts.add_source(src)
	var old = n.tile_set
	n.tile_set = ts
	_record_prop(n, "tile_set", old, ts)
	return _ok({"grid": [gx, gy]})

func _cell_at(n: TileMapLayer, sx: float, sy: float) -> Vector2i:
	var p: Vector2 = view.canvas_transform.affine_inverse() * Vector2(sx, sy)
	return n.local_to_map(n.to_local(p))

func _api_tile_begin(a):
	var n = _node(a[0])
	tile_old = n.tile_map_data if n is TileMapLayer else null
	return _ok()

func _api_tile_paint(a):
	var n = _node(a[0])
	if not (n is TileMapLayer) or n.tile_set == null:
		return _err("No tile set")
	var c := _cell_at(n, float(a[1]), float(a[2]))
	var auto: bool = a.size() > 6 and bool(a[6])
	var src: int = int(a[7]) if a.size() > 7 and int(a[7]) >= 0 else n.tile_set.get_source_id(0)
	if bool(a[5]):
		n.erase_cell(c)
	else:
		n.set_cell(c, src, Vector2i(int(a[3]), int(a[4])), 0)
	if auto:
		for off in [Vector2i(0, 0), Vector2i(0, -1), Vector2i(1, 0), Vector2i(0, 1), Vector2i(-1, 0)]:
			_auto_refresh(n, c + off, int(a[4]))
	return _ok({"cell": [c.x, c.y]})

func _api_tile_end(a):
	var n = _node(a[0])
	if n is TileMapLayer and tile_old != null and n.tile_map_data != tile_old:
		_record_prop(n, "tile_map_data", tile_old, n.tile_map_data, true)
	tile_old = null
	return _ok()

func _api_frames_info(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D):
		return _ok({"kind": ""})
	var sf: SpriteFrames = n.sprite_frames
	if sf == null:
		return _ok({"kind": "frames", "has": false})
	var anims := []
	for an in sf.get_animation_names():
		var cells := []
		for i in mini(sf.get_frame_count(an), 120):
			cells.append(_frame_cell(sf.get_frame_texture(an, i)))
		anims.append({"n": str(an), "frames": sf.get_frame_count(an), "fps": sf.get_animation_speed(an), "loop": sf.get_animation_loop(an), "cells": cells})
	return _ok({"kind": "frames", "has": true, "anims": anims, "current": str(n.animation)})

func _frame_cell(tex) -> Array:
	if tex is AtlasTexture and tex.atlas != null:
		var whole: Vector2 = tex.atlas.get_size()
		return [tex.atlas.resource_path, whole.x, whole.y, tex.region.position.x, tex.region.position.y, tex.region.size.x, tex.region.size.y]
	if tex is Texture2D:
		var size: Vector2 = tex.get_size()
		return [tex.resource_path, size.x, size.y, 0.0, 0.0, size.x, size.y]
	return []

func _api_frames_make(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D):
		return _err("Pick an AnimatedSprite2D node")
	var tex = load(a[1])
	if tex == null or not (tex is Texture2D):
		return _err("Could not load the picture")
	var cols := maxi(1, int(a[2]))
	var rows := maxi(1, int(a[3]))
	var name := str(a[4])
	var sf: SpriteFrames = n.sprite_frames
	var old = sf
	if sf == null:
		sf = SpriteFrames.new()
		if sf.has_animation("default"):
			sf.remove_animation("default")
	if sf.has_animation(name):
		sf.remove_animation(name)
	sf.add_animation(name)
	sf.set_animation_speed(name, float(a[5]))
	sf.set_animation_loop(name, true)
	var fw: int = int(tex.get_width()) / cols
	var fh: int = int(tex.get_height()) / rows
	for y in rows:
		for x in cols:
			var at := AtlasTexture.new()
			at.atlas = tex
			at.region = Rect2(x * fw, y * fh, fw, fh)
			sf.add_frame(name, at)
	n.sprite_frames = sf
	n.animation = name
	_record_prop(n, "sprite_frames", old, sf)
	return _ok({"frames": cols * rows})

func _frames_from(paths) -> Array:
	var out := []
	for path in paths:
		var picture = load(str(path)) if ResourceLoader.exists(str(path)) else null
		if picture is Texture2D:
			out.append(picture)
	return out

func _api_frames_from_pictures(a):
	var n = _node(a[0])
	if not (n is AnimatedSprite2D):
		return _err("Pick a Frames node")
	var pictures := _frames_from(a[1])
	if pictures.is_empty():
		return _err("None of those pictures could be read. Pick pictures inside the project")
	var name := str(a[2])
	var old = n.sprite_frames
	var sf: SpriteFrames = old.duplicate() if old != null else SpriteFrames.new()
	if old == null and sf.has_animation("default"):
		sf.remove_animation("default")
	if sf.has_animation(name):
		sf.remove_animation(name)
	sf.add_animation(name)
	sf.set_animation_speed(name, float(a[3]))
	sf.set_animation_loop(name, true)
	for picture in pictures:
		sf.add_frame(name, picture)
	n.sprite_frames = sf
	n.animation = name
	_record_prop(n, "sprite_frames", old, sf, true)
	return _ok({"frames": pictures.size()})

func _api_frames_set(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D) or n.sprite_frames == null:
		return _err("No frames")
	var sf: SpriteFrames = n.sprite_frames
	var name := str(a[1])
	if not sf.has_animation(name):
		return _err("No such animation")
	if str(a[2]) == "frame_move" or str(a[2]) == "add_pictures":
		var next: SpriteFrames = sf.duplicate()
		if str(a[2]) == "add_pictures":
			var pictures := _frames_from(a[3])
			if pictures.is_empty():
				return _err("None of those pictures could be read")
			for picture in pictures:
				next.add_frame(name, picture)
		else:
			var from: int = int(a[3][0])
			var to: int = clampi(int(a[3][1]), 0, sf.get_frame_count(name) - 1)
			if from < 0 or from >= sf.get_frame_count(name) or from == to:
				return _ok()
			var texture = sf.get_frame_texture(name, from)
			var length: float = sf.get_frame_duration(name, from)
			next.remove_frame(name, from)
			next.add_frame(name, texture, length, to)
		n.sprite_frames = next
		_record_prop(n, "sprite_frames", sf, next, true)
		return _ok()
	if str(a[2]) == "frame_dup" or str(a[2]) == "frame_del":
		var at: int = int(a[3])
		if at < 0 or at >= sf.get_frame_count(name):
			return _err("No such frame")
		var next: SpriteFrames = sf.duplicate()
		if str(a[2]) == "frame_dup":
			next.add_frame(name, sf.get_frame_texture(name, at), sf.get_frame_duration(name, at), at + 1)
		else:
			next.remove_frame(name, at)
		n.sprite_frames = next
		_record_prop(n, "sprite_frames", sf, next, true)
		return _ok()
	match str(a[2]):
		"fps":
			sf.set_animation_speed(name, float(a[3]))
		"loop":
			sf.set_animation_loop(name, bool(a[3]))
		"delete":
			sf.remove_animation(name)
		"use":
			n.animation = name
		"play":
			n.play(name)
		"stop":
			n.stop()
	dirty = true
	return _ok()

func _auto_mask(n: TileMapLayer, c: Vector2i) -> int:
	var m: int = 0
	if n.get_cell_source_id(c + Vector2i(0, -1)) != -1:
		m |= 1
	if n.get_cell_source_id(c + Vector2i(1, 0)) != -1:
		m |= 2
	if n.get_cell_source_id(c + Vector2i(0, 1)) != -1:
		m |= 4
	if n.get_cell_source_id(c + Vector2i(-1, 0)) != -1:
		m |= 8
	return m

func _auto_refresh(n: TileMapLayer, c: Vector2i, row: int):
	var src: int = n.get_cell_source_id(c)
	if src == -1:
		return
	n.set_cell(c, src, Vector2i(_auto_mask(n, c), row), 0)

func _api_poly_get(a):
	var n = _node(a[0])
	# The curve handles of each point of a path: in x, in y, out x, out y, from the point.
	var bends: Array = []
	var pts: PackedVector2Array = PackedVector2Array()
	var kind: String = ""
	if n is Polygon2D or n is CollisionPolygon2D:
		pts = n.polygon
		kind = "polygon"
	elif n is LightOccluder2D:
		pts = n.occluder.polygon if n.occluder != null else pts
		kind = "polygon"
	elif n is NavigationObstacle2D:
		pts = n.vertices
		kind = "polygon"
	elif n is Line2D:
		pts = n.points
		kind = "line"
	elif n is Path2D:
		if n.curve != null:
			for i in n.curve.point_count:
				pts.append(n.curve.get_point_position(i))
				bends.append([n.curve.get_point_in(i).x, n.curve.get_point_in(i).y, n.curve.get_point_out(i).x, n.curve.get_point_out(i).y])
		kind = "line"
	if kind == "":
		return _ok({"kind": ""})
	var t: Transform2D = n.get_global_transform_with_canvas()
	var out: Array = []
	for p in pts:
		out.append([p.x, p.y])
	return _ok({"kind": kind, "pts": out, "bends": bends, "gt": [t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y]})

func _api_poly_set(a):
	var n = _node(a[0])
	var pts: PackedVector2Array = PackedVector2Array()
	for p in a[1]:
		pts.append(Vector2(float(p[0]), float(p[1])))
	if n is Path2D:
		var old_curve = n.curve
		var made: Curve2D = old_curve.duplicate() if old_curve != null else Curve2D.new()
		if a.size() > 2 and a[2].size() == pts.size():
			made.clear_points()
			for i in pts.size():
				made.add_point(pts[i], Vector2(a[2][i][0], a[2][i][1]), Vector2(a[2][i][2], a[2][i][3]))
		elif made.point_count == pts.size():
			for i in pts.size():
				made.set_point_position(i, pts[i])
		else:
			made.clear_points()
			for i in pts.size():
				var keep_in := Vector2.ZERO
				var keep_out := Vector2.ZERO
				if old_curve != null:
					for k in old_curve.point_count:
						if old_curve.get_point_position(k).is_equal_approx(pts[i]):
							keep_in = old_curve.get_point_in(k)
							keep_out = old_curve.get_point_out(k)
				made.add_point(pts[i], keep_in, keep_out)
		n.curve = made
		_record_prop(n, "curve", old_curve, made, true)
		return _ok()
	if n is LightOccluder2D:
		var cast: OccluderPolygon2D = n.occluder.duplicate() if n.occluder != null else OccluderPolygon2D.new()
		cast.polygon = pts
		_record_prop(n, "occluder", n.occluder, cast, true)
		n.occluder = cast
		return _ok()
	var prop: String = "polygon" if (n is Polygon2D or n is CollisionPolygon2D) else ("vertices" if n is NavigationObstacle2D else "points")
	if not (n is Polygon2D or n is CollisionPolygon2D or n is Line2D or n is NavigationObstacle2D):
		return _err("Pick a polygon or line")
	var old = n.get(prop)
	n.set(prop, pts)
	_record_prop(n, prop, old, pts, true)
	return _ok()

# How far a 2D lamp shines at texture_scale 1.
func _lamp_reach(n: PointLight2D) -> float:
	return n.texture.get_size().x * 0.5 if n.texture != null else 0.0

func _api_shape2d(a):
	var n = _node(a[0])
	if n is AudioStreamPlayer2D or (n is PointLight2D and _lamp_reach(n) > 0.0):
		var at: Transform2D = n.get_global_transform_with_canvas()
		var reach: float = n.max_distance if n is AudioStreamPlayer2D else _lamp_reach(n) * n.texture_scale
		return _ok({"kind": "circle", "range": true, "r": reach, "gt": [at.x.x, at.x.y, at.y.x, at.y.y, at.origin.x, at.origin.y]})
	if not (n is CollisionShape2D) or n.shape == null:
		return _ok({"kind": ""})
	var t: Transform2D = n.get_global_transform_with_canvas()
	var gt: Array = [t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y]
	var sh: Shape2D = n.shape
	if sh is RectangleShape2D:
		return _ok({"kind": "rect", "w": sh.size.x, "h": sh.size.y, "gt": gt})
	if sh is CircleShape2D:
		return _ok({"kind": "circle", "r": sh.radius, "gt": gt})
	if sh is CapsuleShape2D:
		return _ok({"kind": "capsule", "r": sh.radius, "h": sh.height, "gt": gt})
	return _ok({"kind": ""})

func _api_shape2d_set(a):
	var n = _node(a[0])
	if n is AudioStreamPlayer2D or (n is PointLight2D and _lamp_reach(n) > 0.0):
		var key: String = "max_distance" if n is AudioStreamPlayer2D else "texture_scale"
		var before: float = n.get(key)
		n.set(key, maxf(float(a[1]), 1.0) if n is AudioStreamPlayer2D else maxf(float(a[1]) / _lamp_reach(n), 0.01))
		_record_prop(n, key, before, n.get(key))
		return _ok()
	if not (n is CollisionShape2D) or n.shape == null:
		return _err("Pick a collision shape")
	var sh: Shape2D = n.shape
	if sh is RectangleShape2D:
		var old: Vector2 = sh.size
		sh.size = Vector2(maxf(float(a[1]), 1.0), maxf(float(a[2]), 1.0))
		_record_prop(sh, "size", old, sh.size)
	elif sh is CircleShape2D:
		var oldr: float = sh.radius
		sh.radius = maxf(float(a[1]), 1.0)
		_record_prop(sh, "radius", oldr, sh.radius)
	elif sh is CapsuleShape2D:
		var oldh: float = sh.height
		sh.radius = maxf(float(a[1]), 1.0)
		sh.height = maxf(float(a[2]), sh.radius * 2.0)
		_record_prop(sh, "height", oldh, sh.height)
	return _ok()
