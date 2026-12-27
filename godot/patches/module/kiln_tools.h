#pragma once

// Editor-only, like kiln_gltf.h: the host runs in the editor build, so exported games do not carry KilnTools.
#ifdef TOOLS_ENABLED

#include "core/config/engine.h"
#include "core/config/project_settings.h"
#include "core/io/file_access.h"
#include "core/io/resource_loader.h"
#include "core/io/resource_saver.h"
#include "core/io/resource_uid.h"
#include "core/object/class_db.h"
#include "core/object/object.h"
#include "core/object/script_language.h"
#include "modules/modules_enabled.gen.h"
#include "core/math/random_pcg.h"
#include "core/templates/hash_map.h"
#include "core/templates/hash_set.h"
#include "core/templates/pair.h"
#include "core/math/triangle_mesh.h"
#include "scene/main/canvas_item.h"
#include "scene/main/canvas_layer.h"
#include "scene/main/node.h"
#include "scene/resources/mesh.h"
#ifndef _3D_DISABLED
#include "scene/3d/audio_stream_player_3d.h"
#include "scene/3d/camera_3d.h"
#include "scene/3d/cpu_particles_3d.h"
#include "scene/3d/decal.h"
#include "scene/3d/fog_volume.h"
#include "scene/3d/gpu_particles_3d.h"
#include "scene/3d/light_3d.h"
#include "scene/3d/lightmap_gi.h"
#include "scene/3d/marker_3d.h"
#include "scene/3d/mesh_instance_3d.h"
#include "scene/3d/multimesh_instance_3d.h"
#include "scene/3d/navigation/navigation_region_3d.h"
#include "scene/3d/occluder_instance_3d.h"
#include "scene/3d/path_3d.h"
#include "scene/3d/physics/collision_shape_3d.h"
#include "scene/3d/physics/joints/joint_3d.h"
#include "scene/3d/physics/ray_cast_3d.h"
#include "scene/3d/reflection_probe.h"
#include "scene/3d/skeleton_3d.h"
#include "scene/3d/visible_on_screen_notifier_3d.h"
#include "scene/3d/voxel_gi.h"
#include "scene/3d/world_environment.h"
#include "scene/resources/environment.h"
#include "scene/resources/particle_process_material.h"
#endif
#ifdef MODULE_VISUAL_SHADER_ENABLED
#include "modules/visual_shader/visual_shader.h"
#endif

// Engine internals the host script needs but GDScript cannot reach. Kept in Kiln's own class
// (not added to Godot's classes) so a new Godot version needs no patch for them.
class KilnTools : public Object {
	GDCLASS(KilnTools, Object);

	static ResourceUID::ID resource_id_for_path(const String &p_path, bool p_generate) {
		if (!p_path.is_resource_file() || p_path.begins_with(ProjectSettings::get_singleton()->get_project_data_path())) {
			return ResourceUID::INVALID_ID;
		}
		ResourceUID::ID id = FileAccess::exists(p_path) ? ResourceLoader::get_resource_uid(p_path) : ResourceUID::INVALID_ID;
		if (id != ResourceUID::INVALID_ID) {
			return id;
		}
		if (p_generate) {
			return ResourceUID::get_singleton()->create_id_for_path(p_path);
		}
		return ResourceUID::INVALID_ID;
	}

protected:
	static void _bind_methods() {
		ClassDB::bind_method(D_METHOD("set_scripting", "enabled"), &KilnTools::set_scripting);
		ClassDB::bind_method(D_METHOD("set_editor_hint", "enabled"), &KilnTools::set_editor_hint);
		ClassDB::bind_method(D_METHOD("load_uid_cache"), &KilnTools::load_uid_cache);
		ClassDB::bind_method(D_METHOD("keep_missing_classes"), &KilnTools::keep_missing_classes);
		ClassDB::bind_method(D_METHOD("configuration_warnings", "node"), &KilnTools::configuration_warnings);
		ClassDB::bind_method(D_METHOD("put_name", "node", "name"), &KilnTools::put_name);
		ClassDB::bind_method(D_METHOD("shader_node_info", "node"), &KilnTools::shader_node_info);
		ClassDB::bind_method(D_METHOD("bake_lightmap", "lightmap", "from", "path"), &KilnTools::bake_lightmap);
		ClassDB::bind_method(D_METHOD("bake_occluder", "occluder", "from", "path"), &KilnTools::bake_occluder);
		ClassDB::bind_method(D_METHOD("tree", "scene"), &KilnTools::tree);
		ClassDB::bind_method(D_METHOD("surface_points", "mesh", "into", "count"), &KilnTools::surface_points);
		ClassDB::bind_method(D_METHOD("surface_hit", "scene", "from", "dir", "moving"), &KilnTools::surface_hit);
		ClassDB::bind_method(D_METHOD("forget_surfaces"), &KilnTools::forget_surfaces);
		ClassDB::bind_method(D_METHOD("scene_lines", "scene", "selected", "colours"), &KilnTools::scene_lines);
	}

public:
	// Instancing a scene to edit it must not run its scripts.
	void set_scripting(bool p_on) {
		ScriptServer::set_scripting_enabled(p_on);
	}

	// Editor mode: @tool scripts run, game scripts do not.
	void set_editor_hint(bool p_on) {
		Engine::get_singleton()->set_editor_hint(p_on);
	}

	// Keeps uid:// links stable: saved resources reuse their existing id instead of getting a new one.
	int load_uid_cache() {
		ResourceSaver::set_get_resource_id_for_path(resource_id_for_path);
		return (int)ResourceUID::get_singleton()->load_from_cache(false);
	}

	// A scene using a class this build lacks still opens, and the unknown node is kept on save.
	void keep_missing_classes() {
		ResourceLoader::set_create_missing_resources_if_class_unavailable(true);
	}

	PackedStringArray configuration_warnings(Node *p_node) {
		return p_node ? p_node->get_configuration_warnings() : PackedStringArray();
	}

	// Gives a node back a name it had. A scene file can hold one that set_name changes, such as "100%".
	void put_name(Node *p_node, const String &p_name) {
		ERR_FAIL_NULL(p_node);
		p_node->set_name(p_name);
		const StringName made = p_node->data.name;
		Node *parent = p_node->data.parent;
		// Nothing to put back, or a sibling has that name now.
		if (p_name == p_name.validate_node_name() || (parent && parent->data.children.has(p_name))) {
			return;
		}
		const bool unique = p_node->data.unique_name_in_owner && p_node->data.owner;
		if (unique) {
			p_node->_release_unique_name_in_owner();
		}
		p_node->_set_name_nocheck(p_name);
		if (parent) {
			parent->data.children.replace_key(made, p_name);
		}
		if (unique) {
			p_node->_acquire_unique_name_in_owner();
		}
	}

	// Ports and editable settings of a visual shader node, for Forge's shader graph.
	Dictionary shader_node_info(Object *p_node) {
		Dictionary result;
#ifdef MODULE_VISUAL_SHADER_ENABLED
		VisualShaderNode *node = Object::cast_to<VisualShaderNode>(p_node);
		ERR_FAIL_NULL_V(node, result);
		result["caption"] = node->get_caption();
		Array inputs;
		for (int i = 0; i < node->get_input_port_count(); i++) {
			Dictionary port;
			port["name"] = node->get_input_port_name(i);
			port["type"] = int(node->get_input_port_type(i));
			inputs.push_back(port);
		}
		Array outputs;
		for (int i = 0; i < node->get_output_port_count(); i++) {
			Dictionary port;
			port["name"] = node->get_output_port_name(i);
			port["type"] = int(node->get_output_port_type(i));
			outputs.push_back(port);
		}
		Array editable;
		for (const StringName &name : node->get_editable_properties()) {
			editable.push_back(String(name));
		}
		result["inputs"] = inputs;
		result["outputs"] = outputs;
		result["props"] = editable;
#endif
		return result;
	}

	// The bake functions are editor-only in Godot's API; these call them directly. -1: not a 3D build.
	int bake_lightmap(Node *p_lightmap, Node *p_from, const String &p_path) {
#ifndef _3D_DISABLED
		LightmapGI *lightmap = Object::cast_to<LightmapGI>(p_lightmap);
		ERR_FAIL_NULL_V(lightmap, -1);
		ERR_FAIL_NULL_V(p_from, -1);
		return int(lightmap->bake(p_from, p_path));
#else
		return -1;
#endif
	}

	int bake_occluder(Node *p_occluder, Node *p_from, const String &p_path) {
#ifndef _3D_DISABLED
		OccluderInstance3D *occluder = Object::cast_to<OccluderInstance3D>(p_occluder);
		ERR_FAIL_NULL_V(occluder, -1);
		ERR_FAIL_NULL_V(p_from, -1);
		return int(occluder->bake_scene(p_from, p_path));
#else
		return -1;
#endif
	}
	// Forge's scene tree: one dictionary per node, children under "k". Short keys keep the reply small.
	Dictionary tree(Node *p_scene) {
		ERR_FAIL_NULL_V(p_scene, Dictionary());
		return _tree(p_scene, p_scene);
	}

	// Points spread evenly over a mesh's faces (by area), for particles that start on a surface. Seeded, so the same mesh gives the same points.
	PackedVector3Array surface_points(const Ref<Mesh> &p_mesh, const Transform3D &p_into, int p_count) {
		PackedVector3Array out;
		ERR_FAIL_COND_V(p_mesh.is_null(), out);
		Vector<Face3> faces = p_mesh->get_faces();
		Vector<real_t> totals;
		totals.resize(faces.size());
		real_t total = 0.0;
		for (int i = 0; i < faces.size(); i++) {
			total += faces[i].get_area();
			totals.write[i] = total;
		}
		if (total <= 0.0) {
			return out;
		}
		RandomPCG random(1);
		int count = CLAMP(p_count, 1, 65536);
		out.resize(count);
		for (int i = 0; i < count; i++) {
			real_t pick = random.randf() * total;
			int low = 0;
			int high = totals.size() - 1;
			while (low < high) {
				int mid = (low + high) / 2;
				if (totals[mid] < pick) {
					low = mid + 1;
				} else {
					high = mid;
				}
			}
			const Face3 &face = faces[low];
			real_t u = Math::sqrt(random.randf());
			real_t v = random.randf();
			out.set(i, p_into.xform(face.vertex[0] * (1.0 - u) + face.vertex[1] * (u * (1.0 - v)) + face.vertex[2] * (u * v)));
		}
		return out;
	}

	// Surface snap: the nearest point a ray hits on any visible mesh, skipping the nodes being dragged (and what is under them). null: no hit.
	Variant surface_hit(Node *p_scene, const Vector3 &p_from, const Vector3 &p_dir, const Array &p_moving) {
#ifndef _3D_DISABLED
		if (!p_scene) {
			return Variant();
		}
		Vector<Node *> moving;
		for (const Variant &m : p_moving) {
			Node *n = Object::cast_to<Node>(m);
			if (n) {
				moving.push_back(n);
			}
		}
		Vector<Node *> all;
		_all(p_scene, all);
		bool found = false;
		Vector3 best;
		real_t nearest = 1e20;
		for (Node *node : all) {
			Node3D *n = Object::cast_to<Node3D>(node);
			if (!n || !n->is_visible_in_tree()) {
				continue;
			}
			bool part_of_drag = false;
			for (Node *m : moving) {
				if (m == n || m->is_ancestor_of(n)) {
					part_of_drag = true;
					break;
				}
			}
			if (part_of_drag) {
				continue;
			}
			Vector<Pair<Transform3D, Ref<Mesh>>> parts;
			_surface_meshes(n, parts);
			for (const Pair<Transform3D, Ref<Mesh>> &part : parts) {
				Transform3D place = n->get_global_transform() * part.first;
				Transform3D inv = place.affine_inverse();
				Vector3 local_from = inv.xform(p_from);
				Vector3 local_dir = inv.basis.xform(p_dir);
				if (!part.second->get_aabb().intersects_ray(local_from, local_dir)) {
					continue;
				}
				uint64_t id = part.second->get_instance_id();
				if (!surface_faces.has(id)) {
					surface_faces[id] = part.second->generate_triangle_mesh();
				}
				Ref<TriangleMesh> faces = surface_faces[id];
				Vector3 point;
				Vector3 normal;
				if (faces.is_null() || !faces->intersect_ray(local_from, local_dir, point, normal)) {
					continue;
				}
				Vector3 world = place.xform(point);
				real_t away = p_from.distance_to(world);
				if (away < nearest) {
					nearest = away;
					best = world;
					found = true;
				}
			}
		}
		return found ? Variant(best) : Variant();
#else
		return Variant();
#endif
	}

	// Called when a drag starts, so meshes edited since the last drag are hit where they are now.
	void forget_surfaces() {
		surface_faces.clear();
	}

	// Lines of Forge's 3D view: [outline points, outline colours, helper points, helper colours].
	// Outline: boxes around the selection and the bones of skeletons. Helpers: lights, cameras, shapes, paths...
	// p_colours (godot/host/lines.gd) gives each kind its colour; a kind it leaves out is not drawn.
	Array scene_lines(Node *p_scene, const Array &p_selected, const Dictionary &p_colours) {
		Array result;
		PackedVector3Array ov;
		PackedColorArray oc;
		PackedVector3Array hv;
		PackedColorArray hc;
#ifndef _3D_DISABLED
		if (p_scene) {
			HashSet<Node *> selected;
			for (const Variant &s : p_selected) {
				Node *n = Object::cast_to<Node>(s);
				if (n) {
					selected.insert(n);
				}
			}
			const LineInks inks(p_colours);
			for (Node *n : selected) {
				if (inks.selection.shown && n != p_scene && Object::cast_to<Node3D>(n)) {
					_outline(n, inks.selection.colour, ov, oc);
				}
			}
			if (inks.any_kind()) {
				Vector<Node *> all;
				_all(p_scene, all);
				for (Node *node : all) {
					Node3D *n = Object::cast_to<Node3D>(node);
					if (!n || !n->is_visible_in_tree()) {
						continue;
					}
					_gizmo(n, selected.has(n), inks, hv, hc);
					if (Skeleton3D *skeleton = Object::cast_to<Skeleton3D>(n)) {
						if (inks.bones.shown) {
							_bones(skeleton, inks.bones.colour, ov, oc);
						}
					} else if (selected.has(n)) {
						_volume(n, inks, hv, hc);
					}
				}
			}
		}
#endif
		result.push_back(ov);
		result.push_back(oc);
		result.push_back(hv);
		result.push_back(hc);
		return result;
	}

private:
	HashMap<uint64_t, Ref<TriangleMesh>> surface_faces;

#ifndef _3D_DISABLED
	// The colours of scene_lines, read from the dictionary once per call instead of once per node.
	struct Ink {
		bool shown = false;
		Color colour;
		Ink(const Dictionary &p_colours, const char *p_kind) {
			Variant given = p_colours.get(p_kind, Variant());
			if (given.get_type() == Variant::COLOR) {
				shown = true;
				colour = given;
			}
		}
	};

	struct LineInks {
		Ink selection, axis_x, axis_y, axis_z;
		Ink lights, cameras, shapes, sounds, paths, effects, bones;
		LineInks(const Dictionary &d) :
				selection(d, "selection"), axis_x(d, "axis_x"), axis_y(d, "axis_y"), axis_z(d, "axis_z"), lights(d, "lights"), cameras(d, "cameras"), shapes(d, "shapes"), sounds(d, "sounds"), paths(d, "paths"), effects(d, "effects"), bones(d, "bones") {}
		bool any_kind() const {
			return lights.shown || cameras.shown || shapes.shown || sounds.shown || paths.shown || effects.shown || bones.shown;
		}
	};
#endif

	// Like get_children() in scripts: internal children (Forge's own helpers) are left out.
	static void _all(Node *p_node, Vector<Node *> &r_out) {
		r_out.push_back(p_node);
		for (int i = 0; i < p_node->get_child_count(false); i++) {
			_all(p_node->get_child(i, false), r_out);
		}
	}

	static Dictionary _tree(Node *p_node, Node *p_scene) {
		Dictionary d;
		bool instanced = p_node != p_scene && !p_node->get_scene_file_path().is_empty();
		Ref<Script> script = p_node->get_script();
		d["n"] = String(p_node->get_name());
		d["c"] = p_node->get_class();
		d["p"] = String(p_scene->get_path_to(p_node));
		d["s"] = script.is_valid();
		d["sp"] = script.is_valid() ? script->get_path() : String();
		d["i"] = instanced;
		if (CanvasItem *item = Object::cast_to<CanvasItem>(p_node)) {
			d["v"] = item->is_visible();
		}
		if (CanvasLayer *layer = Object::cast_to<CanvasLayer>(p_node)) {
			d["v"] = layer->is_visible();
		}
#ifndef _3D_DISABLED
		if (Node3D *n3 = Object::cast_to<Node3D>(p_node)) {
			d["v"] = n3->is_visible();
		}
#endif
		if (p_node->has_meta("_edit_lock_")) {
			d["l"] = true;
		}
		if (p_node->has_meta("_edit_group_")) {
			d["g"] = true;
		}
		PackedStringArray wired;
		List<MethodInfo> signals;
		p_node->get_signal_list(&signals);
		for (const MethodInfo &sig : signals) {
			List<Object::Connection> links;
			p_node->get_signal_connection_list(sig.name, &links);
			for (const Object::Connection &link : links) {
				if ((link.flags & Object::CONNECT_PERSIST) && !wired.has(sig.name)) {
					wired.push_back(sig.name);
				}
			}
		}
		if (!wired.is_empty()) {
			d["sg"] = String(", ").join(wired);
		}
		PackedStringArray member;
		List<Node::GroupInfo> groups;
		p_node->get_groups(&groups);
		for (const Node::GroupInfo &group : groups) {
			if (!String(group.name).begins_with("_")) {
				member.push_back(group.name);
			}
		}
		if (!member.is_empty()) {
			d["gr"] = String(", ").join(member);
		}
		if (instanced) {
			if (p_node->get_scene_instance_load_placeholder()) {
				d["ph"] = true;
			}
			d["f"] = p_node->get_scene_file_path();
		}
		if (p_node->is_unique_name_in_owner()) {
			d["u"] = true;
		}
		Array notes = _renderer_notes(p_node);
		for (const String &warning : p_node->get_configuration_warnings()) {
			notes.push_back(warning);
		}
		if (!notes.is_empty()) {
			d["w"] = notes;
		}
		bool editable = instanced && p_scene->is_editable_instance(p_node);
		if (instanced) {
			d["e"] = editable;
		}
		Array kids;
		if (!instanced || editable) {
			for (int i = 0; i < p_node->get_child_count(false); i++) {
				Node *c = p_node->get_child(i, false);
				if (c->get_owner() == p_scene || (editable && c->get_owner() == p_node)) {
					kids.push_back(_tree(c, p_scene));
				}
			}
		}
		d["k"] = kids;
		return d;
	}

	// Effects a WorldEnvironment turns on that the project's renderer cannot show.
	static Array _renderer_notes(Node *p_node) {
		Array out;
#ifndef _3D_DISABLED
		WorldEnvironment *world = Object::cast_to<WorldEnvironment>(p_node);
		String method = GLOBAL_GET("rendering/renderer/rendering_method");
		if (!world || world->get_environment().is_null() || method == "forward_plus") {
			return out;
		}
		Ref<Environment> env = world->get_environment();
		const char *names[] = { "SSR", "SSIL", "SDFGI", "VOLUMETRIC FOG", "SSAO" };
		bool on[] = { env->is_ssr_enabled(), env->is_ssil_enabled(), env->is_sdfgi_enabled(), env->is_volumetric_fog_enabled(), method == "mobile" && env->is_ssao_enabled() };
		for (int i = 0; i < 5; i++) {
			if (on[i]) {
				out.push_back(String(names[i]) + " is not available with this project's renderer, so the game will not show it.");
			}
		}
#endif
		return out;
	}

#ifndef _3D_DISABLED
	static void _surface_meshes(Node3D *p_node, Vector<Pair<Transform3D, Ref<Mesh>>> &r_parts) {
		if (MeshInstance3D *mi = Object::cast_to<MeshInstance3D>(p_node)) {
			if (mi->get_mesh().is_valid()) {
				r_parts.push_back(Pair<Transform3D, Ref<Mesh>>(Transform3D(), mi->get_mesh()));
			}
			return;
		}
		if (MultiMeshInstance3D *mm = Object::cast_to<MultiMeshInstance3D>(p_node)) {
			Ref<MultiMesh> multi = mm->get_multimesh();
			if (multi.is_valid() && multi->get_mesh().is_valid()) {
				for (int i = 0; i < multi->get_instance_count(); i++) {
					r_parts.push_back(Pair<Transform3D, Ref<Mesh>>(multi->get_instance_transform(i), multi->get_mesh()));
				}
			}
			return;
		}
		// CSG and GridMap are modules: called by name so this file does not depend on them.
		bool csg_root = p_node->is_class("CSGShape3D") && bool(p_node->call("is_root_shape"));
		if (csg_root || p_node->is_class("GridMap")) {
			Array made = p_node->call("get_meshes");
			for (int i = 0; i + 1 < made.size(); i += 2) {
				Ref<Mesh> mesh = made[i + 1];
				if (mesh.is_valid()) {
					r_parts.push_back(Pair<Transform3D, Ref<Mesh>>(made[i], mesh));
				}
			}
		}
	}

	static void _line(PackedVector3Array &vs, PackedColorArray &cs, const Vector3 &a, const Vector3 &b, const Color &col) {
		vs.push_back(a);
		vs.push_back(b);
		cs.push_back(col);
		cs.push_back(col);
	}

	static void _circle(PackedVector3Array &vs, PackedColorArray &cs, const Vector3 &c, const Vector3 &ax, const Vector3 &ay, real_t r, const Color &col, int seg) {
		Vector3 prev = c + ax * r;
		for (int i = 1; i <= seg; i++) {
			real_t ang = Math::TAU * i / seg;
			Vector3 p = c + (ax * Math::cos(ang) + ay * Math::sin(ang)) * r;
			_line(vs, cs, prev, p, col);
			prev = p;
		}
	}

	static void _sphere(PackedVector3Array &vs, PackedColorArray &cs, const Vector3 &c, const Vector3 &ax, const Vector3 &ay, const Vector3 &az, real_t r, const Color &col, int seg) {
		_circle(vs, cs, c, ax, ay, r, col, seg);
		_circle(vs, cs, c, ax, az, r, col, seg);
		_circle(vs, cs, c, ay, az, r, col, seg);
	}

	static void _box(PackedVector3Array &vs, PackedColorArray &cs, const Transform3D &xf, const AABB &bb, const Color &col) {
		Vector3 c[8];
		for (int i = 0; i < 8; i++) {
			c[i] = xf.xform(bb.position + Vector3(bb.size.x * (i & 1), bb.size.y * ((i >> 1) & 1), bb.size.z * ((i >> 2) & 1)));
		}
		const int edges[12][2] = { { 0, 1 }, { 2, 3 }, { 4, 5 }, { 6, 7 }, { 0, 2 }, { 1, 3 }, { 4, 6 }, { 5, 7 }, { 0, 4 }, { 1, 5 }, { 2, 6 }, { 3, 7 } };
		for (const auto &e : edges) {
			_line(vs, cs, c[e[0]], c[e[1]], col);
		}
	}

	static void _outline(Node *p_node, const Color &p_colour, PackedVector3Array &vs, PackedColorArray &cs) {
		VisualInstance3D *v = Object::cast_to<VisualInstance3D>(p_node);
		if (v && !Object::cast_to<Light3D>(v)) {
			_box(vs, cs, v->get_global_transform(), v->get_aabb(), p_colour);
		}
		for (int i = 0; i < p_node->get_child_count(false); i++) {
			_outline(p_node->get_child(i, false), p_colour, vs, cs);
		}
	}

	static void _light(Node3D *n, bool p_selected, const Color &light, PackedVector3Array &vs, PackedColorArray &cs) {
		Transform3D xf = n->get_global_transform();
		Vector3 pos = xf.origin;
		Vector3 fwd = -xf.basis.get_column(2).normalized();
		Vector3 right = xf.basis.get_column(0).normalized();
		Vector3 up = xf.basis.get_column(1).normalized();
		if (Object::cast_to<DirectionalLight3D>(n)) {
			_circle(vs, cs, pos, right, up, 0.5, light, 24);
			for (int i = 0; i < 4; i++) {
				real_t ang = Math::TAU * i / 4.0;
				Vector3 off = (right * Math::cos(ang) + up * Math::sin(ang)) * 0.5;
				_line(vs, cs, pos + off, pos + off + fwd * 2.5, light);
			}
			_line(vs, cs, pos, pos + fwd * 2.5, light);
		} else if (OmniLight3D *omni = Object::cast_to<OmniLight3D>(n)) {
			_sphere(vs, cs, pos, right, up, fwd, p_selected ? omni->get_param(Light3D::PARAM_RANGE) : 0.35, light, 32);
		} else if (SpotLight3D *spot = Object::cast_to<SpotLight3D>(n)) {
			real_t length = p_selected ? spot->get_param(Light3D::PARAM_RANGE) : 2.0;
			real_t rad = Math::tan(Math::deg_to_rad(spot->get_param(Light3D::PARAM_SPOT_ANGLE))) * length;
			Vector3 tip = pos + fwd * length;
			_circle(vs, cs, tip, right, up, rad, light, 32);
			for (int i = 0; i < 4; i++) {
				real_t ang = Math::TAU * i / 4.0;
				_line(vs, cs, pos, tip + (right * Math::cos(ang) + up * Math::sin(ang)) * rad, light);
			}
		}
	}

	static void _gizmo(Node3D *n, bool p_selected, const LineInks &p_inks, PackedVector3Array &vs, PackedColorArray &cs) {
		Transform3D xf = n->get_global_transform();
		Vector3 pos = xf.origin;
		Vector3 fwd = -xf.basis.get_column(2).normalized();
		Vector3 right = xf.basis.get_column(0).normalized();
		Vector3 up = xf.basis.get_column(1).normalized();
		if (Object::cast_to<Light3D>(n)) {
			if (p_inks.lights.shown) {
				_light(n, p_selected, p_inks.lights.colour, vs, cs);
			}
		} else if (Camera3D *cam = Object::cast_to<Camera3D>(n)) {
			if (!p_inks.cameras.shown) {
				return;
			}
			const Color &col = p_inks.cameras.colour;
			real_t length = 1.6;
			real_t h = Math::tan(Math::deg_to_rad(cam->get_fov()) * 0.5) * length;
			real_t w = h * 16.0 / 9.0;
			Vector3 corners[4];
			int k = 0;
			for (real_t sx : { -1.0, 1.0 }) {
				for (real_t sy : { -1.0, 1.0 }) {
					corners[k++] = pos + fwd * length + right * w * sx + up * h * sy;
				}
			}
			for (const Vector3 &c : corners) {
				_line(vs, cs, pos, c, col);
			}
			_line(vs, cs, corners[0], corners[1], col);
			_line(vs, cs, corners[1], corners[3], col);
			_line(vs, cs, corners[3], corners[2], col);
			_line(vs, cs, corners[2], corners[0], col);
		} else if (CollisionShape3D *shape = Object::cast_to<CollisionShape3D>(n)) {
			if (p_inks.shapes.shown && shape->get_shape().is_valid()) {
				// get_debug_mesh() is cached by Godot; get_debug_mesh_lines() would rebuild every frame.
				Ref<ArrayMesh> debug = shape->get_shape()->get_debug_mesh();
				PackedVector3Array pts;
				if (debug.is_valid() && debug->get_surface_count() > 0) {
					pts = debug->surface_get_arrays(0)[Mesh::ARRAY_VERTEX];
				}
				for (int i = 0; i + 1 < pts.size(); i += 2) {
					_line(vs, cs, xf.xform(pts[i]), xf.xform(pts[i + 1]), p_inks.shapes.colour);
				}
			}
		} else if (Object::cast_to<AudioStreamPlayer3D>(n)) {
			if (p_inks.sounds.shown) {
				_sphere(vs, cs, pos, right, up, fwd, 0.4, p_inks.sounds.colour, 20);
			}
		} else if (Object::cast_to<Marker3D>(n)) {
			if (p_inks.paths.shown) {
				_line(vs, cs, pos, pos + right * 0.5, p_inks.axis_x.colour);
				_line(vs, cs, pos, pos + up * 0.5, p_inks.axis_y.colour);
				_line(vs, cs, pos, pos + fwd * 0.5, p_inks.axis_z.colour);
			}
		} else if (Path3D *path = Object::cast_to<Path3D>(n)) {
			if (p_inks.paths.shown && path->get_curve().is_valid()) {
				PackedVector3Array pts = path->get_curve()->get_baked_points();
				for (int i = 1; i < pts.size(); i++) {
					_line(vs, cs, xf.xform(pts[i - 1]), xf.xform(pts[i]), p_inks.paths.colour);
				}
			}
		} else if (RayCast3D *ray = Object::cast_to<RayCast3D>(n)) {
			if (p_inks.shapes.shown) {
				_line(vs, cs, pos, xf.xform(ray->get_target_position()), p_inks.shapes.colour);
			}
		} else if (Joint3D *joint = Object::cast_to<Joint3D>(n)) {
			if (!p_inks.shapes.shown) {
				return;
			}
			const Color &col = p_inks.shapes.colour;
			for (const NodePath &side : { joint->get_node_a(), joint->get_node_b() }) {
				Node3D *body = side.is_empty() ? nullptr : Object::cast_to<Node3D>(joint->get_node_or_null(side));
				if (body) {
					_line(vs, cs, pos, body->get_global_position(), col);
				}
			}
			_circle(vs, cs, pos, right, up, 0.12, col, 12);
		} else if (NavigationRegion3D *region = Object::cast_to<NavigationRegion3D>(n)) {
			Ref<NavigationMesh> mesh = region->get_navigation_mesh();
			if (p_inks.paths.shown && mesh.is_valid()) {
				Vector<Vector3> points = mesh->get_vertices();
				for (int i = 0; i < mesh->get_polygon_count(); i++) {
					Vector<int> poly = mesh->get_polygon(i);
					for (int k = 0; k < poly.size(); k++) {
						int a = poly[k];
						int b = poly[(k + 1) % poly.size()];
						// A script-built mesh can point past its vertices; operator[] would crash the host.
						if (a < 0 || b < 0 || a >= points.size() || b >= points.size()) {
							continue;
						}
						_line(vs, cs, xf.xform(points[a]), xf.xform(points[b]), p_inks.paths.colour);
					}
				}
			}
		}
	}

	static void _bones(Skeleton3D *n, const Color &col, PackedVector3Array &vs, PackedColorArray &cs) {
		Transform3D base = n->get_global_transform();
		for (int i = 0; i < n->get_bone_count(); i++) {
			int parent = n->get_bone_parent(i);
			if (parent < 0) {
				continue;
			}
			Vector3 tail = base.xform(n->get_bone_global_pose(i).origin);
			Vector3 head = base.xform(n->get_bone_global_pose(parent).origin);
			Vector3 along = tail - head;
			real_t length = along.length();
			if (length < 0.0001) {
				continue;
			}
			Vector3 side = along.cross(Math::abs(along.normalized().y) < 0.9 ? Vector3(0, 1, 0) : Vector3(1, 0, 0)).normalized() * length * 0.08;
			Vector3 other = along.cross(side).normalized() * length * 0.08;
			Vector3 waist = head + along * 0.18;
			for (const Vector3 &edge : { side, -side, other, -other }) {
				_line(vs, cs, head, waist + edge, col);
				_line(vs, cs, waist + edge, tail, col);
			}
		}
	}

	// Box-shaped volumes, particle bounds and emission shapes: only for the selection, they would crowd the view.
	static void _volume(Node3D *n, const LineInks &p_inks, PackedVector3Array &vs, PackedColorArray &cs) {
		Transform3D xf = n->get_global_transform();
		if (VisibleOnScreenNotifier3D *notifier = Object::cast_to<VisibleOnScreenNotifier3D>(n)) {
			if (p_inks.shapes.shown) {
				_box(vs, cs, xf, notifier->get_aabb(), p_inks.shapes.colour);
			}
			return;
		}
		if (!p_inks.effects.shown) {
			return;
		}
		const Color &col = p_inks.effects.colour;
		if (Object::cast_to<ReflectionProbe>(n) || Object::cast_to<VoxelGI>(n) || Object::cast_to<Decal>(n) || Object::cast_to<FogVolume>(n)) {
			Vector3 extent = n->get("size");
			_box(vs, cs, xf, AABB(-extent * 0.5, extent), col);
		} else if (GPUParticles3D *gpu = Object::cast_to<GPUParticles3D>(n)) {
			_box(vs, cs, xf, gpu->get_visibility_aabb(), col);
			_emission(gpu->get_process_material().ptr(), xf, col, vs, cs);
		} else if (CPUParticles3D *cpu = Object::cast_to<CPUParticles3D>(n)) {
			_box(vs, cs, xf, cpu->get_aabb(), col);
			_emission(cpu, xf, col, vs, cs);
		}
	}

	// ParticleProcessMaterial and CPUParticles3D name these the same and number their shapes the same.
	static void _emission(Object *p_source, const Transform3D &xf, const Color &col, PackedVector3Array &vs, PackedColorArray &cs) {
		if (!Object::cast_to<ParticleProcessMaterial>(p_source) && !Object::cast_to<CPUParticles3D>(p_source)) {
			return;
		}
		int shape = p_source->get("emission_shape");
		Vector3 x = xf.basis.get_column(0).normalized();
		Vector3 y = xf.basis.get_column(1).normalized();
		Vector3 z = xf.basis.get_column(2).normalized();
		if (shape == ParticleProcessMaterial::EMISSION_SHAPE_BOX) {
			Vector3 extents = p_source->get("emission_box_extents");
			_box(vs, cs, xf, AABB(-extents, extents * 2.0), col);
		} else if (shape == ParticleProcessMaterial::EMISSION_SHAPE_SPHERE || shape == ParticleProcessMaterial::EMISSION_SHAPE_SPHERE_SURFACE) {
			_sphere(vs, cs, xf.origin, x, y, z, p_source->get("emission_sphere_radius"), col, 32);
		} else if (shape == ParticleProcessMaterial::EMISSION_SHAPE_RING) {
			_circle(vs, cs, xf.origin, x, z, p_source->get("emission_ring_radius"), col, 32);
			_circle(vs, cs, xf.origin, x, z, p_source->get("emission_ring_inner_radius"), col, 32);
		}
	}
#endif

};

inline void kiln_register_tools() {
	ClassDB::register_class<KilnTools>();
}

#else

inline void kiln_register_tools() {}

#endif
