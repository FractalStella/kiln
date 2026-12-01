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
