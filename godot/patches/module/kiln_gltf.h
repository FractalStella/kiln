#pragma once

// Importing Kiln .glb files: the Rig 2D fixes (was godot/export/kiln_rig_import.gd) and the sounds placed on clips
// (was played at runtime by godot/export/kiln_fx.gd). Editor-only, so it adds nothing to exported games.
#ifdef TOOLS_ENABLED

#include "core/templates/local_vector.h"
#include "core/io/resource_loader.h"
#include "core/math/math_funcs.h"
#include "core/object/class_db.h"
#include "editor/import/3d/resource_importer_scene.h"
#include "modules/gltf/extensions/gltf_document_extension.h"
#include "modules/gltf/gltf_document.h"
#include "scene/3d/camera_3d.h"
#include "scene/3d/mesh_instance_3d.h"
#include "scene/audio/audio_stream_player.h"
#include "scene/animation/animation_player.h"
#include "scene/resources/material.h"
#include "scene/resources/audio/audio_stream.h"
#include "scene/resources/audio/audio_stream_randomizer.h"

// Marks scenes from Kiln .glb files: kiln_rig2d for Rig 2D characters (asset extras {"kiln": "rig2d"}), so KilnRigImport
// only touches those, and kiln_base_path (the .glb's folder) so KilnSounds can find the sound files.
class KilnGltfMark : public GLTFDocumentExtension {
	GDCLASS(KilnGltfMark, GLTFDocumentExtension);

public:
	Error import_post(Ref<GLTFState> p_state, Node *p_root) override {
		Dictionary asset = p_state->get_json().get("asset", Dictionary());
		if (p_root == nullptr || String(asset.get("generator", "")) != "Kiln") {
			return OK;
		}
		p_root->set_meta("kiln_base_path", p_state->get_base_path());
		Dictionary extras = asset.get("extras", Dictionary());
		if (String(extras.get("kiln", "")) == "rig2d") {
			p_root->set_meta("kiln_rig2d", true);
		}
		return OK;
	}
};

// Sounds placed on clips in Rig 2D or Model travel in a "Kiln_SFX" node's extras
// ({"kiln_sfx": {"folder": ..., "clips": {clip: [{"file", "t", "vol", "pitch", "rand"}]}}}). They become Godot audio tracks
// on the clips, played by one AudioStreamPlayer per volume and pitch; random pitch uses AudioStreamRandomizer.
// Runs before KilnRigImport, which renames "-once" clips.
class KilnSounds : public EditorScenePostImportPlugin {
	GDCLASS(KilnSounds, EditorScenePostImportPlugin);

	static Ref<Animation> clip_named(AnimationPlayer *p_player, const String &p_clip) {
		LocalVector<StringName> libraries;
		p_player->get_animation_library_list(&libraries);
		for (const StringName &library_name : libraries) {
			Ref<AnimationLibrary> library = p_player->get_animation_library(library_name);
			// Godot's importer drops a "-loop" suffix from the clip's name.
			for (const String &name : { p_clip, p_clip.trim_suffix("-loop").trim_suffix("_loop") }) {
				if (library->has_animation(name)) {
					return library->get_animation(name);
				}
			}
		}
		return Ref<Animation>();
	}

public:
	void post_process(Node *p_scene, const HashMap<StringName, Variant> &p_options) override {
		if (p_scene == nullptr || !p_scene->has_meta("kiln_base_path")) {
			return;
		}
		const String base = p_scene->get_meta("kiln_base_path");
		p_scene->remove_meta("kiln_base_path");
		Node *holder = p_scene->find_child("Kiln_SFX", true, false);
		if (holder == nullptr || !holder->has_meta("extras")) {
			return;
		}
		const Dictionary extras = holder->get_meta("extras");
		const Dictionary info = extras.get("kiln_sfx", Dictionary());
		const Dictionary clips = info.get("clips", Dictionary());
		const String folder = base.path_join(String(info.get("folder", "")));
		holder->get_parent()->remove_child(holder);
		memdelete(holder);
		const TypedArray<Node> players = p_scene->find_children("*", "AnimationPlayer", true, false);
		AnimationPlayer *player = players.is_empty() ? nullptr : Object::cast_to<AnimationPlayer>((Object *)players[0]);
		Node *root = player ? player->get_node_or_null(player->get_root_node()) : nullptr;
		if (root == nullptr) {
			return;
		}
		HashMap<String, AudioStreamPlayer *> voices;
		for (const Variant &clip : clips.keys()) {
			Ref<Animation> animation = clip_named(player, clip);
			if (animation.is_null()) {
				continue;
			}
			const Array entries = clips[clip];
			for (const Variant &entry_variant : entries) {
				const Dictionary entry = entry_variant;
				const String path = folder.path_join(String(entry.get("file", "")));
				Ref<AudioStream> stream = ResourceLoader::load(path);
				if (stream.is_null()) {
					WARN_PRINT("Kiln: sound file missing: " + path);
					continue;
				}
				const float volume = entry.get("vol", 1.0);
				const float pitch = entry.get("pitch", 0.0);
				const float random = entry.get("rand", 0.0);
				if (random > 0.0f) {
					Ref<AudioStreamRandomizer> randomizer;
					randomizer.instantiate();
					randomizer->add_stream(-1, stream);
					randomizer->set_random_pitch_semitones(random);
					stream = randomizer;
				}
				const String key = vformat("%f|%f", volume, pitch);
				if (!voices.has(key)) {
					AudioStreamPlayer *voice = memnew(AudioStreamPlayer);
					voice->set_name(vformat("KilnSound%d", voices.size() + 1));
					voice->set_volume_db(Math::linear_to_db(MAX(volume, 0.0001f)));
					voice->set_pitch_scale(Math::pow(2.0f, pitch / 12.0f));
					p_scene->add_child(voice);
					voice->set_owner(p_scene);
					voices.insert(key, voice);
				}
				const NodePath target = root->get_path_to(voices[key]);
				int track = animation->find_track(target, Animation::TYPE_AUDIO);
				if (track < 0) {
					track = animation->add_track(Animation::TYPE_AUDIO);
					animation->track_set_path(track, target);
				}
				animation->audio_track_insert_key(track, float(entry.get("t", 0.0)), stream);
			}
		}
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
			LocalVector<StringName> libraries;
			player->get_animation_library_list(&libraries);
			for (const StringName &library_name : libraries) {
				Ref<AnimationLibrary> library = player->get_animation_library(library_name);
				LocalVector<StringName> names;
				library->get_animation_list(&names);
				Vector<StringName> once;
				for (const StringName &name : names) {
					Ref<Animation> animation = library->get_animation(name);
					if (String(name).ends_with("-once")) {
						once.push_back(name);
					}
					for (int t = 0; t < animation->get_track_count(); t++) {
						String path = String(animation->track_get_path(t));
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

// The glTF extension is registered at the scene level: a headless --script run (Kiln's .dae and .fbx converter) has no
// editor, and an extension class registered at the editor level cannot be instantiated there, so GLTFDocument crashed.
inline void kiln_register_gltf_scene() {
	ClassDB::register_class<KilnGltfMark>();
	GLTFDocument::register_gltf_document_extension(Ref<GLTFDocumentExtension>(memnew(KilnGltfMark)));
}

// The import plugins need the editor's importer, so they stay at the editor level. Kept here so the module can take
// them out again: only EditorNode clears the importer's static plugin list, and runs without it (C# glue generation) never clear it, so they
// outlived ObjectDB and the process spun forever on exit (Godot 4.8, seen as the C# glue step never ending).
inline Ref<EditorScenePostImportPlugin> &kiln_sounds_plugin() {
	static Ref<EditorScenePostImportPlugin> plugin;
	return plugin;
}

inline Ref<EditorScenePostImportPlugin> &kiln_rig_import_plugin() {
	static Ref<EditorScenePostImportPlugin> plugin;
	return plugin;
}

inline void kiln_register_gltf_editor() {
	ClassDB::register_class<KilnRigImport>();
	ClassDB::register_class<KilnSounds>();
	kiln_sounds_plugin() = Ref<EditorScenePostImportPlugin>(memnew(KilnSounds));
	kiln_rig_import_plugin() = Ref<EditorScenePostImportPlugin>(memnew(KilnRigImport));
	// Sounds first: they look clips up by their exported names, before KilnRigImport renames "-once" clips.
	ResourceImporterScene::add_post_importer_plugin(kiln_sounds_plugin());
	ResourceImporterScene::add_post_importer_plugin(kiln_rig_import_plugin());
}

inline void kiln_unregister_gltf_editor() {
	for (Ref<EditorScenePostImportPlugin> *plugin : { &kiln_sounds_plugin(), &kiln_rig_import_plugin() }) {
		if (plugin->is_valid()) {
			ResourceImporterScene::remove_post_importer_plugin(*plugin);
			plugin->unref();
		}
	}
}

#else

inline void kiln_register_gltf_scene() {}
inline void kiln_register_gltf_editor() {}
inline void kiln_unregister_gltf_editor() {}

#endif
