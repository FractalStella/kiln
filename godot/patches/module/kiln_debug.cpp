#include "kiln_debug.h"

#include "core/config/project_settings.h"
#include "core/object/class_db.h"
#include "core/os/os.h"
#include "scene/main/scene_tree.h"
#include "scene/main/window.h"
#include "servers/rendering/rendering_server.h"
#ifndef _3D_DISABLED
#include "scene/3d/mesh_instance_3d.h"
#include "scene/resources/immediate_mesh.h"
#include "scene/resources/material.h"
#endif

static KilnDebug *kiln_debug_singleton = nullptr;

KilnDebug *KilnDebug::get_singleton() {
	if (kiln_debug_singleton == nullptr) {
		kiln_debug_singleton = memnew(KilnDebug);
	}
	return kiln_debug_singleton;
}

void KilnDebug::free_singleton() {
	if (kiln_debug_singleton != nullptr) {
		memdelete(kiln_debug_singleton);
		kiln_debug_singleton = nullptr;
	}
}

void KilnDebug::_bind_methods() {
	ClassDB::bind_method(D_METHOD("line", "from", "to", "color", "seconds"), &KilnDebug::line, DEFVAL(Color(1, 0.85, 0.35)), DEFVAL(0.0));
	ClassDB::bind_method(D_METHOD("line_2d", "from", "to", "color", "seconds"), &KilnDebug::line_2d, DEFVAL(Color(1, 0.85, 0.35)), DEFVAL(0.0));
	ClassDB::bind_method(D_METHOD("clear"), &KilnDebug::clear);
	ClassDB::bind_method(D_METHOD("set_enabled", "enabled"), &KilnDebug::set_enabled);
	ClassDB::bind_method(D_METHOD("is_enabled"), &KilnDebug::is_enabled);
	ADD_PROPERTY(PropertyInfo(Variant::BOOL, "enabled"), "set_enabled", "is_enabled");
}

bool KilnDebug::is_enabled() const {
	return bool(GLOBAL_GET(SETTING));
}

void KilnDebug::add(const Vector3 &p_from, const Vector3 &p_to, const Color &p_color, double p_seconds, bool p_flat) {
#ifdef DEBUG_ENABLED
	if (!is_enabled()) {
		return;
	}
	Line l;
	l.from = p_from;
	l.to = p_to;
	l.color = p_color;
	l.flat = p_flat;
	l.until_msec = OS::get_singleton()->get_ticks_msec() + uint64_t(MAX(p_seconds, 0.0) * 1000.0);
	MutexLock guard(lock);
	lines.push_back(l);
	KilnDebugDraw *draw = Object::cast_to<KilnDebugDraw>(ObjectDB::get_instance(drawer));
	SceneTree *tree = SceneTree::get_singleton();
	if (draw == nullptr && tree != nullptr && tree->get_root() != nullptr) {
		draw = memnew(KilnDebugDraw);
		draw->set_name("KilnDebugDraw");
		drawer = draw->get_instance_id();
		// Called from game code, maybe while the root is busy adding children: add it after this frame's calls.
		tree->get_root()->call_deferred("add_child", draw, false, Node::INTERNAL_MODE_BACK);
	}
#endif
}

void KilnDebug::line(const Vector3 &p_from, const Vector3 &p_to, const Color &p_color, double p_seconds) {
	add(p_from, p_to, p_color, p_seconds, false);
}

void KilnDebug::line_2d(const Vector2 &p_from, const Vector2 &p_to, const Color &p_color, double p_seconds) {
	add(Vector3(p_from.x, p_from.y, 0), Vector3(p_to.x, p_to.y, 0), p_color, p_seconds, true);
}

void KilnDebug::clear() {
	MutexLock guard(lock);
	lines.clear();
}

LocalVector<KilnDebug::Line> KilnDebug::get_lines() {
	MutexLock guard(lock);
	return LocalVector<Line>(lines);
}

void KilnDebug::set_enabled(bool p_enabled) {
	ProjectSettings::get_singleton()->set_setting(SETTING, p_enabled);
	if (!p_enabled) {
		clear();
	}
}

void KilnDebug::frame_done() {
	uint64_t now = OS::get_singleton()->get_ticks_msec();
	MutexLock guard(lock);
	LocalVector<Line> kept;
	for (Line &l : lines) {
		// A line with no time left is still shown for the one frame it was drawn in.
		if (l.until_msec > now || !l.drawn) {
			l.drawn = true;
			kept.push_back(l);
		}
	}
	lines = kept;
}

KilnDebugDraw::KilnDebugDraw() {}

KilnDebugDraw::~KilnDebugDraw() {}

void KilnDebugDraw::_notification(int p_what) {
	KilnDebug *debug = KilnDebug::get_singleton();
	switch (p_what) {
		case NOTIFICATION_READY: {
			set_z_index(RSE::CANVAS_ITEM_Z_MAX);
			set_process_mode(PROCESS_MODE_ALWAYS);
			set_process_internal(true);
#ifndef _3D_DISABLED
			mesh.instantiate();
			material.instantiate();
			material->set_shading_mode(BaseMaterial3D::SHADING_MODE_UNSHADED);
			material->set_flag(BaseMaterial3D::FLAG_ALBEDO_FROM_VERTEX_COLOR, true);
			material->set_flag(BaseMaterial3D::FLAG_DISABLE_DEPTH_TEST, true);
			material->set_transparency(BaseMaterial3D::TRANSPARENCY_ALPHA);
			shape = memnew(MeshInstance3D);
			shape->set_mesh(mesh);
			shape->set_cast_shadows_setting(GeometryInstance3D::SHADOW_CASTING_SETTING_OFF);
			shape->set_extra_cull_margin(16384.0);
			add_child(shape, false, INTERNAL_MODE_BACK);
#endif
		} break;
		case NOTIFICATION_INTERNAL_PROCESS: {
			bool on = debug->is_enabled();
			set_visible(on);
			if (!on) {
				// Forge turns the setting off at Stop: lines from that run must not come back on the next Play.
				debug->clear();
			}
#ifndef _3D_DISABLED
			mesh->clear_surfaces();
			shape->set_visible(on);
			bool any = false;
			LocalVector<KilnDebug::Line> shown = debug->get_lines();
			for (const KilnDebug::Line &l : shown) {
				if (l.flat) {
					continue;
				}
				if (!any) {
					mesh->surface_begin(Mesh::PRIMITIVE_LINES, material);
					any = true;
				}
				mesh->surface_set_color(l.color);
				mesh->surface_add_vertex(l.from);
				mesh->surface_set_color(l.color);
				mesh->surface_add_vertex(l.to);
			}
			if (any) {
				mesh->surface_end();
			}
#endif
			queue_redraw();
			debug->frame_done();
		} break;
		case NOTIFICATION_DRAW: {
			LocalVector<KilnDebug::Line> shown = KilnDebug::get_singleton()->get_lines();
			for (const KilnDebug::Line &l : shown) {
				if (l.flat) {
					draw_line(Vector2(l.from.x, l.from.y), Vector2(l.to.x, l.to.y), l.color, -1.0);
				}
			}
		} break;
	}
}
