class_name KilnEntities
extends Node3D
## The hub of a level's Kiln entities (doors, triggers, pickups...), which are its children.
## Listen here for what happens: kiln_event.connect(func(name, source): print(name)).
## The player is the first node in the "player" group, or else the first CharacterBody3D in the scene.

signal kiln_event(name: String, source: Node)
signal picked_up(item: String, amount: float)

var _start: Variant = null
var _checkpoint: Variant = null


func _ready() -> void:
	add_to_group("kiln_entities")
	await get_tree().process_frame
	var p := player()
	if p != null:
		_start = p.global_position


## The hub an entity reports to: its nearest KilnEntities parent, or else the first one in the scene.
static func of(n: Node) -> KilnEntities:
	var at := n.get_parent()
	while at != null:
		if at is KilnEntities:
			return at
		at = at.get_parent()
	var any := n.get_tree().get_first_node_in_group("kiln_entities") if n.is_inside_tree() else null
	return any as KilnEntities


func player() -> Node3D:
	var g := get_tree().get_first_node_in_group("player")
	if g is Node3D:
		return g
	return _find_body(get_tree().current_scene)


func _find_body(n: Node) -> Node3D:
	if n == null:
		return null
	if n is CharacterBody3D:
		return n
	for c in n.get_children():
		var r := _find_body(c)
		if r != null:
			return r
	return null


static func is_player(b: Node) -> bool:
	return b.is_in_group("player") or b is CharacterBody3D


func set_checkpoint(at: Vector3, source: Node) -> void:
	_checkpoint = at
	kiln_event.emit("checkpoint", source)


## Sends the player back to the last checkpoint, or to where it started.
func respawn(b: Node3D) -> void:
	var at: Variant = _checkpoint if _checkpoint != null else _start
	if at != null:
		b.global_position = at
	if "velocity" in b:
		b.set("velocity", Vector3.ZERO)
	kiln_event.emit("died", b)


## Activates every target (a node with kiln_activate()); `from` resolves the paths.
func fire(targets: Array[NodePath], from: Node) -> void:
	for path in targets:
		var t := from.get_node_or_null(path)
		if t == null:
			push_warning("Kiln: %s has no target at %s" % [from.name, path])
		elif t.has_method("kiln_activate"):
			t.kiln_activate()
		else:
			kiln_event.emit("activate:" + String(t.name), t)
