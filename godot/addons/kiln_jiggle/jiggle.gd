class_name KilnJiggle
extends Node

# Secondary motion for things that should lag, bounce and settle: hair, tails, ears, soft bodies, hanging charms.
# Two tools in one file:
#   KilnJiggle        a node that makes its parent (a Node2D or Node3D) wobble when the thing it rides on moves.
#   KilnJiggle.chain  sets up Godot's own spring bones on a Skeleton3D from a start bone to an end bone.
# Presets: hair, tail, ear, chest, skirt, cloth, jelly. Pass your own numbers to override any of them.

const PRESETS := {
	"hair": {"stiffness": 0.35, "drag": 0.25, "gravity": 0.6, "radius": 0.02, "wobble": 60.0, "damping": 7.0, "strength": 0.8},
	"tail": {"stiffness": 0.5, "drag": 0.15, "gravity": 0.2, "radius": 0.03, "wobble": 90.0, "damping": 5.0, "strength": 1.0},
	"ear": {"stiffness": 0.8, "drag": 0.3, "gravity": 0.1, "radius": 0.01, "wobble": 140.0, "damping": 8.0, "strength": 0.6},
	"chest": {"stiffness": 0.7, "drag": 0.35, "gravity": 0.0, "radius": 0.05, "wobble": 110.0, "damping": 6.0, "strength": 0.5},
	"skirt": {"stiffness": 0.3, "drag": 0.3, "gravity": 0.8, "radius": 0.04, "wobble": 50.0, "damping": 6.0, "strength": 0.9},
	"cloth": {"stiffness": 0.2, "drag": 0.2, "gravity": 0.9, "radius": 0.02, "wobble": 40.0, "damping": 5.0, "strength": 1.0},
	"jelly": {"stiffness": 0.9, "drag": 0.4, "gravity": 0.0, "radius": 0.05, "wobble": 160.0, "damping": 4.0, "strength": 0.7},
}

@export var preset := "hair"
@export var wobble := -1.0
@export var damping := -1.0
@export var strength := -1.0
@export var limit := 24.0
@export var squash := 0.0
@export var follow_rotation := false

var offset := Vector3.ZERO
var velocity := Vector3.ZERO
var _target: Node = null
var _rest_position := Vector3.ZERO
var _rest_scale := Vector3.ONE
var _last_anchor := Vector3.ZERO
var _last_velocity := Vector3.ZERO
var _primed := false


## Returns a preset ("hair", "tail", "ear", "chest", "skirt", "cloth", "jelly") with your overrides applied.
static func settings(name: String, overrides: Dictionary = {}) -> Dictionary:
	var out: Dictionary = PRESETS.get(name, PRESETS["hair"]).duplicate()
	out.merge(overrides, true)
	return out


# One step of a damped spring that is pushed by `drive` (an acceleration): returns [offset, velocity].
## One step of a damped spring; returns [offset, velocity].
static func step(current: Vector3, speed: Vector3, drive: Vector3, stiff: float, damp: float, dt: float) -> Array:
	var accel := drive - current * stiff - speed * damp
	var new_speed := speed + accel * dt
	return [current + new_speed * dt, new_speed]


func _ready() -> void:
	_target = get_parent()
	if _target == null:
		return
	_rest_position = _position_of(_target)
	_rest_scale = _scale_of(_target)
	_last_anchor = _anchor()
	var base := settings(preset)
	if wobble < 0.0:
		wobble = float(base["wobble"])
	if damping < 0.0:
		damping = float(base["damping"])
	if strength < 0.0:
		strength = float(base["strength"])


func _position_of(node: Node) -> Vector3:
	if node is Node3D:
		return node.position
	if node is Node2D:
		return Vector3(node.position.x, node.position.y, 0.0)
	return Vector3.ZERO


func _scale_of(node: Node) -> Vector3:
	if node is Node3D:
		return node.scale
	if node is Node2D:
		return Vector3(node.scale.x, node.scale.y, 1.0)
	return Vector3.ONE


func _anchor() -> Vector3:
	var holder: Node = _target.get_parent() if _target != null else null
	if holder is Node3D:
		return holder.global_position
	if holder is Node2D:
		return Vector3(holder.global_position.x, holder.global_position.y, 0.0)
	return Vector3.ZERO


func _process(delta: float) -> void:
	if _target == null or delta <= 0.0:
		return
	var anchor := _anchor()
	if not _primed:
		_last_anchor = anchor
		_primed = true
	var anchor_speed := (anchor - _last_anchor) / delta
	var anchor_accel := (anchor_speed - _last_velocity) / delta
	_last_anchor = anchor
	_last_velocity = anchor_speed
	push(-anchor_accel * strength * 0.02, delta)


## Drives the wobble yourself with an acceleration for one frame.
func push(drive: Vector3, delta: float) -> void:
	var result := step(offset, velocity, drive, wobble, damping, delta)
	offset = result[0]
	velocity = result[1]
	if offset.length() > limit:
		offset = offset.normalized() * limit
	_apply()


## Kicks the part in a direction.
func impulse(direction: Vector3, amount: float = 1.0) -> void:
	velocity += direction.normalized() * amount * wobble * 0.1


func _apply() -> void:
	if _target is Node3D:
		_target.position = _rest_position + offset * 0.01
	elif _target is Node2D:
		_target.position = Vector2(_rest_position.x + offset.x, _rest_position.y + offset.y)
		if squash > 0.0:
			var stretch := clampf(offset.length() * squash * 0.01, 0.0, 0.5)
			_target.scale = Vector2(_rest_scale.x * (1.0 + stretch), _rest_scale.y * (1.0 - stretch))


## True when it has stopped moving.
func is_settled(threshold: float = 0.01) -> bool:
	return offset.length() < threshold and velocity.length() < threshold


# ---- Godot's spring bones --------------------------------------------------------------
## True when this engine has spring bones.
static func available() -> bool:
	return ClassDB.class_exists("SpringBoneSimulator3D")


## Adds one chain of spring bones from `root_bone` to `end_bone` on the skeleton. Returns the simulator, or null if
## this engine has none or a bone name is wrong. Extra chains on the same skeleton share one simulator.
static func chain(skeleton: Skeleton3D, root_bone: String, end_bone: String, name: String = "hair", overrides: Dictionary = {}) -> Node:
	if not available() or skeleton == null:
		return null
	if skeleton.find_bone(root_bone) < 0 or skeleton.find_bone(end_bone) < 0:
		push_warning("KilnJiggle: bone %s or %s not found" % [root_bone, end_bone])
		return null
	var sim: Node = skeleton.get_node_or_null("KilnSpringBones")
	if sim == null:
		sim = ClassDB.instantiate("SpringBoneSimulator3D")
		sim.name = "KilnSpringBones"
		skeleton.add_child(sim)
	var config := settings(name, overrides)
	var index: int = sim.get_setting_count()
	sim.set_setting_count(index + 1)
	sim.set_root_bone_name(index, root_bone)
	sim.set_end_bone_name(index, end_bone)
	sim.set_stiffness(index, float(config["stiffness"]))
	sim.set_drag(index, float(config["drag"]))
	sim.set_gravity(index, float(config["gravity"]))
	sim.set_radius(index, float(config["radius"]))
	return sim


## Sets up several chains from a list: [{"root": "Hair1", "end": "Hair4", "preset": "hair", "stiffness": 0.5}]
static func apply(skeleton: Skeleton3D, chains: Array) -> int:
	var made := 0
	for entry in chains:
		if entry is Dictionary and chain(skeleton, str(entry.get("root", "")), str(entry.get("end", "")), str(entry.get("preset", "hair")), entry) != null:
			made += 1
	return made


## Adds a collision sphere around [param bone] that the skeleton's spring bones bounce off. Returns it, or null.
static func collider(skeleton: Skeleton3D, bone: String, radius: float, offset: Vector3 = Vector3.ZERO) -> Node:
	if not available() or skeleton == null or skeleton.find_bone(bone) < 0 or not ClassDB.class_exists("SpringBoneCollisionSphere3D"):
		return null
	var sim: Node = skeleton.get_node_or_null("KilnSpringBones")
	if sim == null:
		sim = ClassDB.instantiate("SpringBoneSimulator3D")
		sim.name = "KilnSpringBones"
		skeleton.add_child(sim)
	var sphere: Node = ClassDB.instantiate("SpringBoneCollisionSphere3D")
	sphere.name = "Collide_" + bone
	sphere.set("bone_name", bone)
	sphere.set("radius", radius)
	sphere.set("position_offset", offset)
	sim.add_child(sphere)
	return sphere


## Sets up the bones a Kiln character export has: hair chain, bust, and collision spheres on the head, chest and upper arms.
## Returns how many chains were made.
static func auto(skeleton: Skeleton3D, height: float = 1.7) -> int:
	if skeleton == null:
		return 0
	var made := 0
	if chain(skeleton, "Hair1", "Hair3", "hair") != null:
		made += 1
	for side in ["LeftBust", "RightBust"]:
		if skeleton.find_bone(side) >= 0 and chain(skeleton, side, side, "chest") != null:
			made += 1
	for entry in [["Head", 0.09], ["Chest", 0.15], ["LeftUpperArm", 0.07], ["RightUpperArm", 0.07]]:
		collider(skeleton, str(entry[0]), float(entry[1]) * height / 1.7)
	return made


## Turns a mesh (a skirt, a cape, a flag) into cloth: a SoftBody3D with the same mesh whose top part is pinned to
## [param holder] (the parent when empty). [param pin_above] is the share of the height that stays fixed (0.9 = top 10%).
static func cloth(mesh_node: MeshInstance3D, pin_above: float = 0.9, stiffness: float = 0.5, holder: NodePath = NodePath("")) -> Node:
	if mesh_node == null or mesh_node.mesh == null:
		return null
	var body := SoftBody3D.new()
	body.name = mesh_node.name + "Cloth"
	body.mesh = mesh_node.mesh
	body.transform = mesh_node.transform
	body.linear_stiffness = clampf(stiffness, 0.0, 1.0)
	body.simulation_precision = 8
	var parent := mesh_node.get_parent()
	parent.add_child(body)
	var anchor := holder if not holder.is_empty() else body.get_path_to(parent)
	var arrays := mesh_node.mesh.surface_get_arrays(0)
	var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var low := INF
	var high := -INF
	for p in points:
		low = minf(low, p.y)
		high = maxf(high, p.y)
	var cut := low + (high - low) * clampf(pin_above, 0.0, 1.0)
	for i in points.size():
		if points[i].y >= cut:
			body.set_point_pinned(i, true, anchor)
	mesh_node.visible = false
	return body
