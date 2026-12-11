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
#include "scene/main/node.h"
#ifndef _3D_DISABLED
#include "scene/3d/lightmap_gi.h"
#include "scene/3d/occluder_instance_3d.h"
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
		ClassDB::bind_method(D_METHOD("shader_node_info", "node"), &KilnTools::shader_node_info);
		ClassDB::bind_method(D_METHOD("bake_lightmap", "lightmap", "from", "path"), &KilnTools::bake_lightmap);
		ClassDB::bind_method(D_METHOD("bake_occluder", "occluder", "from", "path"), &KilnTools::bake_occluder);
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
};

inline void kiln_register_tools() {
	ClassDB::register_class<KilnTools>();
}

#else

inline void kiln_register_tools() {}

#endif
