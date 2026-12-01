extends RefCounted
class_name KilnPath
## Kiln Kit: grid pathfinding (A*) for top-down maps. Build it from a TileMapLayer, or by hand with set_blocked().

var grid := AStarGrid2D.new()
var cell := Vector2i(16, 16)
var origin := Vector2.ZERO


## Sets the grid size in cells and the cell size in pixels.
func setup(size: Vector2i, cell_size: Vector2i = Vector2i(16, 16), top_left: Vector2 = Vector2.ZERO, diagonal := false) -> KilnPath:
	cell = cell_size
	origin = top_left
	grid.region = Rect2i(Vector2i.ZERO, size)
	grid.cell_size = Vector2(cell_size)
	grid.offset = Vector2(cell_size) * 0.5
	grid.diagonal_mode = AStarGrid2D.DIAGONAL_MODE_ALWAYS if diagonal else AStarGrid2D.DIAGONAL_MODE_NEVER
	grid.update()
	return self


## Marks every used cell of `layer` that has a tile with physics (a collision polygon) as blocked.
func block_from_layer(layer: TileMapLayer) -> void:
	for c in layer.get_used_cells():
		var td := layer.get_cell_tile_data(c)
		if td != null and td.get_collision_polygons_count(0) > 0 and grid.region.has_point(c):
			grid.set_point_solid(c, true)


## Blocks or frees one cell.
func set_blocked(c: Vector2i, blocked := true) -> void:
	if grid.region.has_point(c):
		grid.set_point_solid(c, blocked)


## The cell under a point in map pixels.
func to_cell(p: Vector2) -> Vector2i:
	var l := p - origin
	return Vector2i(int(floor(l.x / cell.x)), int(floor(l.y / cell.y)))


## The centre of a cell in map pixels.
func to_point(c: Vector2i) -> Vector2:
	return origin + Vector2(c) * Vector2(cell) + Vector2(cell) * 0.5


## Returns the points to walk through (cell centres), empty when there is no way.
func find(from: Vector2, to: Vector2) -> Array[Vector2]:
	var a := to_cell(from)
	var b := to_cell(to)
	var out: Array[Vector2] = []
	if not grid.region.has_point(a) or not grid.region.has_point(b) or grid.is_point_solid(b):
		return out
	for c in grid.get_id_path(a, b):
		out.append(to_point(c))
	return out


## Casts a ray in a 2D world from [param from] to [param to]. Returns {"hit": bool, "position", "normal", "collider"}.
static func ray_2d(world: World2D, from: Vector2, to: Vector2, mask: int = 0xFFFFFFFF, exclude: Array[RID] = []) -> Dictionary:
	var query := PhysicsRayQueryParameters2D.create(from, to, mask, exclude)
	var found := world.direct_space_state.intersect_ray(query)
	if found.is_empty():
		return {"hit": false, "position": to, "normal": Vector2.ZERO, "collider": null}
	return {"hit": true, "position": found["position"], "normal": found["normal"], "collider": found["collider"]}


## Casts a ray in a 3D world. Returns {"hit": bool, "position", "normal", "collider"}.
static func ray_3d(world: World3D, from: Vector3, to: Vector3, mask: int = 0xFFFFFFFF, exclude: Array[RID] = []) -> Dictionary:
	var query := PhysicsRayQueryParameters3D.create(from, to, mask, exclude)
	var found := world.direct_space_state.intersect_ray(query)
	if found.is_empty():
		return {"hit": false, "position": to, "normal": Vector3.ZERO, "collider": null}
	return {"hit": true, "position": found["position"], "normal": found["normal"], "collider": found["collider"]}


## Every collider whose shape overlaps a circle at [param centre] in a 2D world (up to [param most]).
static func overlap_circle_2d(world: World2D, centre: Vector2, radius: float, mask: int = 0xFFFFFFFF, most: int = 32) -> Array[Object]:
	var shape := CircleShape2D.new()
	shape.radius = radius
	var query := PhysicsShapeQueryParameters2D.new()
	query.shape = shape
	query.transform = Transform2D(0.0, centre)
	query.collision_mask = mask
	var out: Array[Object] = []
	for hit in world.direct_space_state.intersect_shape(query, most):
		out.append(hit["collider"])
	return out


## True when nothing blocks the straight line between two points (line of sight) in a 2D world.
static func can_see_2d(world: World2D, from: Vector2, to: Vector2, mask: int = 1) -> bool:
	return not ray_2d(world, from, to, mask)["hit"]
