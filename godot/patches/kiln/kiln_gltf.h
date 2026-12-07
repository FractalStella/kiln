#pragma once

// Importing Rig 2D characters (.glb): what godot/export/kiln_rig_import.gd did per file, now built in.
// Editor-only, so it adds nothing to exported games.
#ifdef TOOLS_ENABLED

#include "core/object/class_db.h"
#include "editor/import/3d/resource_importer_scene.h"
#include "modules/gltf/extensions/gltf_document_extension.h"
#include "modules/gltf/gltf_document.h"
#include "scene/3d/camera_3d.h"
#include "scene/3d/mesh_instance_3d.h"
#include "scene/animation/animation_player.h"
#include "scene/resources/material.h"

// Marks a scene that came from a Rig 2D .glb (asset extras {"kiln": "rig2d"}), so KilnRigImport only touches those.
class KilnGltfMark : public GLTFDocumentExtension {
	GDCLASS(KilnGltfMark, GLTFDocumentExtension);

public:
	Error import_post(Ref<GLTFState> p_state, Node *p_root) override {
		Dictionary asset = p_state->get_json().get("asset", Dictionary());
		Dictionary extras = asset.get("extras", Dictionary());
		if (p_root && String(extras.get("kiln", "")) == "rig2d") {
			p_root->set_meta("kiln_rig2d", true);
		}
		return OK;
	}
};

// Runs last in the import, where an import script would. Fixes what glTF cannot say and two Godot importer bugs.
class KilnRigImport : public EditorScenePostImportPlugin {
	GDCLASS(KilnRigImport, EditorScenePostImportPlugin);

	struct ByDepth {
		bool operator()(const MeshInstance3D *p_a, const MeshInstance3D *p_b) const {
			return p_a->get_mesh()->get_aabb().get_center().z < p_b->get_mesh()->get_aabb().get_center().z;
		}
	};

	static void collect(Node *p_node, Vector<MeshInstance3D *> &r_meshes) {
		MeshInstance3D *mesh = Object::cast_to<MeshInstance3D>(p_node);
		if (mesh && mesh->get_mesh().is_valid()) {
			r_meshes.push_back(mesh);
		}
		for (int i = 0; i < p_node->get_child_count(); i++) {
			collect(p_node->get_child(i), r_meshes);
		}
	}

	// Blend modes travel in the material's glTF extras {"kiln_blend": "mul" | "add" | "sub"}
	// (older exports: a "__kiln_<mode>" suffix on the material name).
	static void blend(const Ref<BaseMaterial3D> &p_material) {
		String mode;
		if (p_material->has_meta("extras")) {
			Dictionary extras = p_material->get_meta("extras");
			mode = extras.get("kiln_blend", "");
		}
		String name = p_material->get_name();
		for (const char *old : { "mul", "add", "sub" }) {
			const String suffix = String("__kiln_") + old;
			if (name.ends_with(suffix)) {
				mode = old;
				p_material->set_name(name.trim_suffix(suffix));
			}
		}
		if (mode == "mul") {
			p_material->set_blend_mode(BaseMaterial3D::BLEND_MODE_MUL);
		} else if (mode == "add") {
			p_material->set_blend_mode(BaseMaterial3D::BLEND_MODE_ADD);
		} else if (mode == "sub") {
			p_material->set_blend_mode(BaseMaterial3D::BLEND_MODE_SUB);
		}
	}

	// Kiln's visibility switches are scale-0 keys; resampling at the import fps turns a switch into a shrink over one
	// sample, so the old scale is held until just before the switch.
	static void hold_switches(const Ref<Animation> &p_animation, int p_track) {
		Vector<Pair<double, Vector3>> adds;
		for (int k = 1; k < p_animation->track_get_key_count(p_track); k++) {
			const Vector3 p = p_animation->track_get_key_value(p_track, k - 1);
			const Vector3 q = p_animation->track_get_key_value(p_track, k);
			if ((Vector2(p.x, p.y).length() < 1e-6) != (Vector2(q.x, q.y).length() < 1e-6)) {
				const double at = p_animation->track_get_key_time(p_track, k);
				adds.push_back(Pair<double, Vector3>(MAX(at - 0.0005, (p_animation->track_get_key_time(p_track, k - 1) + at) * 0.5), p));
			}
		}
		for (const Pair<double, Vector3> &add : adds) {
			p_animation->scale_track_insert_key(p_track, add.first, add.second);
		}
	}

	static void fix_tracks(Node *p_scene) {
		const TypedArray<Node> players = p_scene->find_children("*", "AnimationPlayer", true, false);
		for (int i = 0; i < players.size(); i++) {
			AnimationPlayer *player = Object::cast_to<AnimationPlayer>((Object *)players[i]);
			Node *base = player ? player->get_node_or_null(player->get_root_node()) : nullptr;
			if (base == nullptr) {
				continue;
			}
			List<StringName> libraries;
			player->get_animation_library_list(&libraries);
			for (const StringName &library_name : libraries) {
				Ref<AnimationLibrary> library = player->get_animation_library(library_name);
				List<StringName> names;
				library->get_animation_list(&names);
				Vector<StringName> once;
				for (const StringName &name : names) {
					Ref<Animation> animation = library->get_animation(name);
					if (String(name).ends_with("-once")) {
						once.push_back(name);
					}
					for (int t = 0; t < animation->get_track_count(); t++) {
						String path = animation->track_get_path(t);
						const String node_part = path.get_slice(":", 0);
						// Godot names opacity tracks (KHR_animation_pointer) by the node's name only, which fails for
						// layers under the skeleton: point them at the real node. (Godot importer bug.)
						if (!base->has_node(NodePath(node_part))) {
							Node *found = base->find_child(node_part.get_file(), true, false);
							if (found == nullptr) {
								continue;
							}
							path = String(base->get_path_to(found)) + path.substr(node_part.length());
							animation->track_set_path(t, NodePath(path));
						}
						if (animation->track_get_type(t) == Animation::TYPE_SCALE_3D) {
							hold_switches(animation, t);
						}
						// The camera zoom (glTF ymag) arrives as Camera3D.size unscaled; size is the full height, so x2.
						// (Godot importer bug: remove this when Godot fixes it.)
						Node *target = base->get_node_or_null(NodePath(path.get_slice(":", 0)));
						if (Object::cast_to<Camera3D>(target) && path.ends_with(":size") && animation->track_get_type(t) == Animation::TYPE_VALUE) {
							for (int k = 0; k < animation->track_get_key_count(t); k++) {
								animation->track_set_key_value(t, k, float(animation->track_get_key_value(t, k)) * 2.0f);
							}
						}
					}
				}
				// Clips Kiln exports as "<name>-once" do not loop (glTF has no loop flag and Godot imports no animation extras).
				for (const StringName &name : once) {
					library->get_animation(name)->set_loop_mode(Animation::LOOP_NONE);
					const String plain = String(name).trim_suffix("-once");
					if (!library->has_animation(plain)) {
						library->rename_animation(name, plain);
					}
				}
			}
		}
	}

public:
	void post_process(Node *p_scene, const HashMap<StringName, Variant> &p_options) override {
		if (p_scene == nullptr || !p_scene->has_meta("kiln_rig2d")) {
			return;
		}
		p_scene->remove_meta("kiln_rig2d");
		Vector<MeshInstance3D *> meshes;
		collect(p_scene, meshes);
		// Kiln's layer order is the meshes' depth: draw them in that order.
		meshes.sort_custom<ByDepth>();
		for (int i = 0; i < meshes.size(); i++) {
			Ref<Mesh> mesh = meshes[i]->get_mesh();
			for (int s = 0; s < mesh->get_surface_count(); s++) {
				Ref<BaseMaterial3D> material = mesh->surface_get_material(s);
				if (material.is_null()) {
					continue;
				}
				// Godot imports the layers with depth pre-pass, which hides parts of deformed layers.
				if (material->get_transparency() == BaseMaterial3D::TRANSPARENCY_ALPHA_DEPTH_PRE_PASS) {
					material->set_transparency(BaseMaterial3D::TRANSPARENCY_ALPHA);
					if (meshes.size() <= 256) {
						material->set_render_priority(i - 128);
					}
				}
				blend(material);
			}
		}
		fix_tracks(p_scene);
	}

};

inline void kiln_register_gltf() {
	ClassDB::register_class<KilnGltfMark>();
	ClassDB::register_class<KilnRigImport>();
	GLTFDocument::register_gltf_document_extension(Ref<GLTFDocumentExtension>(memnew(KilnGltfMark)));
	ResourceImporterScene::add_post_importer_plugin(Ref<EditorScenePostImportPlugin>(memnew(KilnRigImport)));
}

#else

inline void kiln_register_gltf() {}

#endif
