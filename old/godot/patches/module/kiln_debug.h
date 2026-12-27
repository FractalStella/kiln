#pragma once

#include "core/object/object.h"
#include "core/os/mutex.h"
#include "core/templates/local_vector.h"
#include "scene/2d/node_2d.h"

class MeshInstance3D;
class ImmediateMesh;
class StandardMaterial3D;

// Debug lines drawn from game code: KilnDebug.line(from, to, color, seconds). Shown only while
// enabled (the debug/kiln/debug_draw project setting, which Forge's Visible debug lines switch sets); does
// nothing in release exports, so the calls can stay in the code.
class KilnDebug : public Object {
	GDCLASS(KilnDebug, Object);

public:
	struct Line {
		Vector3 from;
		Vector3 to;
		Color color;
		uint64_t until_msec = 0;
		bool flat = false;
		bool drawn = false;
	};

private:
	LocalVector<Line> lines;
	// Game code may draw from the physics thread too.
	Mutex lock;
	ObjectID drawer;

	void add(const Vector3 &p_from, const Vector3 &p_to, const Color &p_color, double p_seconds, bool p_flat);

protected:
	static void _bind_methods();

public:
	static KilnDebug *get_singleton();
	static void free_singleton();

	static constexpr const char *SETTING = "debug/kiln/debug_draw";

	void line(const Vector3 &p_from, const Vector3 &p_to, const Color &p_color = Color(1, 0.85, 0.35), double p_seconds = 0.0);
	void line_2d(const Vector2 &p_from, const Vector2 &p_to, const Color &p_color = Color(1, 0.85, 0.35), double p_seconds = 0.0);
	void clear();
	void set_enabled(bool p_enabled);
	bool is_enabled() const;

	// Used by the drawing node once per frame: drops the lines whose time is over.
	void frame_done();
	LocalVector<Line> get_lines();
};

// The node that draws KilnDebug's lines in the running game: 2D lines on the root canvas, 3D lines
// in a mesh of the root viewport's world. Added under the root as an internal child.
class KilnDebugDraw : public Node2D {
	GDCLASS(KilnDebugDraw, Node2D);

#ifndef _3D_DISABLED
	MeshInstance3D *shape = nullptr;
	Ref<ImmediateMesh> mesh;
	Ref<StandardMaterial3D> material;
#endif

protected:
	void _notification(int p_what);

public:
	// Defined in kiln_debug.cpp, where ImmediateMesh and StandardMaterial3D are complete types.
	KilnDebugDraw();
	~KilnDebugDraw();
};
