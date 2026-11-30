# Kiln 3D and Blender: gaps, wins and one workflow (2026-11-30)

A proposal. Nothing in it is built or decided. Kiln facts come from the code and module notes. Blender facts come from general knowledge. Related: [[ModelQA]], [[Aim]].

## Short answer
- **Kiln wins on getting 3D into a game. Blender wins on depth.**
- **Rebuilding all of Blender is not realistic.** The goal that is: she never has to leave Kiln for game assets, and everything else is one button away.
- **Five 3D modules can become two:** **Model** (make things) and **Level** (place things).
- **Biggest gaps for a game artist:** UV seams, weight painting, texture maps (normal, roughness, metal), baking, animation tools, export formats.

## Kiln's 3D modules today
| Module | Job | Draws with |
|---|---|---|
| Model | Meshes, UV, paint, sculpt, bones | Shared 3D renderer |
| Animate | Keyframes for position, rotation, scale, shape keys; sounds lane | Shared 3D renderer, same scene as Model |
| Level (+ World tab) | Brush levels, doors, terrain, generators, play test, checker; sky, fog, light | Shared 3D renderer, same code as Model |
| Pose | Mannequins, character creator, reference pictures | **Its own renderer, camera and handles** |
| Rooms | Floor plans, furniture, visual novel backgrounds | **Its own renderer and camera** |

Connected: Texture (textures, shaders), Assets (library), Forge (the engine, with its own 3D scene view).

**The problem:** three renderers, and different controls in Pose and Rooms. Every fix (keys, undo, snapping, lighting) has to be made more than once, and what she learns in one does not carry over.

## Where Kiln wins
| Win | What it means |
|---|---|
| Save, and it is in the game | Model and Level export into the game on save. Pose does not yet. |
| Game settings live on the object | Collision shapes, engine properties, Godot materials and import files. |
| You see it as the game will | Game lighting, low-poly PSX look, walk through a level (F5), find level problems (F7). |
| Level building | Brushes, rooms, door and window cuts, dungeon / cave / maze / arena generators, terrain, scatter. In Blender this takes add-ons or setup. |
| Characters | Body, hair and clothes creator with VRM export. |
| One program | The same project holds textures, sound, story, tasks, git and the engine. |
| Easier start | Drag-in shapes and a hint line under the view. |

None of these has been compared side by side by an experienced Blender user. Much of it is not tried by hand.

## What we lack
### A. She will hit these in real work
| Area | Kiln today |
|---|---|
| UV unwrap with seams | One island per face, or simple projections |
| Weight painting | None. Automatic weights only |
| Material maps | One colour texture plus numbers. No normal, roughness or metal map, in the view or the export |
| Baking (high poly to low poly: normals, shading) | Only light baked into vertex colours |
| File formats | In: glb, gltf, vrm, fbx. Out: glb. No OBJ, FBX or STL out; no OBJ, STL, USD or .blend into Model |
| Mesh basics | No loose edges or lone vertices, no editing several objects at once, no linked duplicates, no collections |
| Snapping | Grid only. Not to vertices, edges or faces |

### B. Animation and sculpting
| Area | Kiln today |
|---|---|
| IK and bone constraints | None in Animate. Pose can drag a hand or foot, only on its own figures |
| Curve (graph) editor | None. Five easing choices per key |
| Mixing clips | None |
| Sculpting | Six brushes. No masks, remesh or multires |
| Modifiers | Ten. No Boolean, Shrinkwrap, Lattice or Data Transfer |
| Curve and text objects | None |

### C. Do not rebuild: send these to Blender
Path-traced rendering (Cycles), geometry nodes, shader node trees, cloth / fluid / smoke / hair simulation, compositing, motion tracking, grease pencil, Python add-ons. (Video editing: Kiln has Cut.)

## Merge: five modules into two
**Rule: Model makes things. Level places things. Forge plays them.**

### Model, with workspaces across the top (as in Blender)
`Model · Sculpt · UV & Paint · Rig · Animate · Render`
One scene, one view, one set of keys, one undo.

| Today | Becomes |
|---|---|
| Animate | The Animate workspace. Easiest step: it already shares Model's scene |
| Pose: mannequins and character creator | Add > Character |
| Pose: drag a hand to pose | IK for **every** rig |
| Pose: line art and perspective guides | A style in Render |
| Rooms: background shots (day, evening, night) | Presets in Render |
| Rooms: furniture | A shelf of ready-made pieces, usable in Model and Level |

### Level
| Today | Becomes |
|---|---|
| World tab | One **Environment** panel, shared by Level and Render |
| Rooms: floor plan, room purposes, locks, "cannot be reached" check | A **Plan** layer on Level's top view |

Level should use the same select, move, rotate and scale keys as Model. Brush-only tools keep their own keys.

Texture stays separate and feeds Model's material panel. Assets stays the library.

### Must not get lost
- **Pose:** several scenes per file, body proportions, fly camera, line art, guides, Look tab, VRM and glb export, saved characters.
- **Rooms:** floor plan export (SVG, OBJ), reach check, furniture catalogue, importing your own furniture, three times of day.
- **Old files** (.kpose, .kroom, .kanim) open in their new place.
- Searching "Pose" or "Rooms" still lands in the right workspace.

## How to lack nothing: link Blender
**Not by embedding it.** Blender is GPL and Kiln is closed source.

**"Make this a Blender object"** (recommended):
1. Kiln hands the object to her own installed Blender, once.
2. From then on the **.blend file is the master**. She edits it in Blender.
3. Each time she saves, Kiln brings it in and **keeps its own settings on top** (collision, material setup, where it goes in the game).
4. It exports into the game as usual.

**Why one direction:** going back and forth loses things. glTF stores only triangles, so quads would be destroyed, and Blender-only features have nowhere to go in Kiln. The first hand-over therefore needs a format that keeps quads.

**Licence, to confirm before shipping:**
- A closed program that only launches Blender and exchanges files is generally treated as fine. Scripts that use Blender's Python interface are generally expected to be GPL.
- So: put any such script in a **separate, free GPL add-on**, and keep it out of Kiln itself.
- I could not open Blender's licence page (it refused the request). This rests on secondhand sources. It is not legal advice.
- **Check this now:** Pose already runs the installed Blender with a small such script **built into Kiln** (to read .blend and .dae).

## Order of work
Sizes are relative: S, M, L, XL. They are not time estimates.

| Step | Work | Size | Why here |
|---|---|---|---|
| 0 | Her QA notes on Model | S | Real evidence should reorder the rest |
| 1 | Blender link | M | Safety net for everything missing |
| 2 | Animate into Model; one Environment panel; workspace bar | M | Shows the new workflow cheaply |
| 3 | New mesh core: loose edges and vertices, multi-object edit, linked duplicates, collections | L | **Do before adding many more tools.** Later it costs more |
| 4 | UV seams and unwrap, weight painting, material maps and their export | L | Lets her finish a real game asset |
| 5 | IK, constraints, curve editor; bring Pose in | L | Pose's posing becomes everyone's |
| 6 | Bring Rooms in; remove the two extra renderers | L | One of each, at last |
| 7 | Baking, sculpt depth, snapping, more modifiers, formats | XL | Depth, guided by what she asks for |

## Your decisions
1. **Two modules (Model + Level)**, as proposed? Or one big 3D module?
2. May **Pose and Rooms stop being their own tiles**?
3. Is a **separate free GPL add-on** for the Blender link all right?
4. Does she need **path-traced renders**, or is Kiln's live look enough, with Blender for the rest?

## How we would know it works
Give her one real task: a rigged, textured, animated character, from empty project to walking in the game. Count every time she has to leave Kiln, and every time a key does not do what she expected. Both should fall with each step.
