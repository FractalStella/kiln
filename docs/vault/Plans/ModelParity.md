# Model: full coverage list

The owner (2026-11-30): "I don't like the things that we are missing for the module. Cover everything, do not skip things, do not take the short path." Every line is built or being built. Tick only when it is in the app. Tests run before a publish only, so ticks mean built and compiled.

## 1. Interaction
- [x] G R S with axis and plane lock, typed values, precision, right-click cancel
- [x] Typed maths in transform input (2*1.5, 1/3)
- [x] Pivot: median, 3D cursor, individual origins, active
- [x] Pivot: bounding box centre
- [x] Transform orientations: Normal, View, Cursor (Global and Local exist)
- [x] Snap: increment, vertex, edge, face
- [x] Snap: edge middle, edge perpendicular, volume, align rotation to target
- [x] Proportional editing: falloff shapes (smooth, sphere, root, inverse square, sharp, linear, constant, random), wheel radius, connected only, in object mode too
- [x] Box, circle select; shortest path; loops; linked; more/less; invert
- [x] Edge ring select (Ctrl Alt click), boundary loop
- [x] Select similar (Shift G): normal, area, perimeter, sides, material, length, coplanar
- [x] Select all by trait: non-manifold, loose, faces by sides; sharp edges; random; checker deselect; mirror; interior faces
- [x] Lasso select
- [x] 3D cursor, snap menu
- [x] Views from the number row, orbit, pan, zoom, ortho (5), local view, frame
- [x] Quad view shortcut, maximise area, walk and fly navigation
- [x] Pie menus: shading, views, mode (Ctrl Tab), pivot (Shift .), orientation (,), falloff (Shift O)
- [x] Q quick favourites, F3 search, F9 adjust last
- [x] F4 file menu
- [x] Measure tool in Model; annotate (draw notes in the view)
- [x] Overlays: face orientation, normals, edge lengths, face areas, wire over solid, crease and seam colours
- [x] Statistics overlay
- [x] Workspaces: Modelling, Sculpt, UV, Paint, Materials, Rig, Animate, Render

## 2. Objects
- [x] Duplicate, linked duplicate, make single user, join, separate, parent, apply, origin, mirror
- [x] Collections: move to (M), a collections list above the properties, hide and lock a collection, export one
- [x] Single vertex, loose edges and lone vertices in meshes (data, drawing, picking, tools, saved with the project; engine exports carry faces only)
- [x] Curves: Bezier and poly paths and circles, handles, extrude points, bevel round profile, taper, convert to mesh
- [x] 3D text from any font, including fonts made in Kiln, extrude and bevel
- [x] Empties shapes (axes, diamond, arrow, cube, sphere, circle; pictures are reference images)
- [x] Lattice object
- [x] Convert to mesh (curve, text, modified shape)
- [x] Instance a collection

## 3. Mesh edit tools
- [x] Extrude (faces, edges, individual), inset, bevel with segments, vertex bevel, loop cut, knife, subdivide, rip, edge slide, shrink/fatten, split, connect, fill, bridge, dissolve, merge, separate, hide
- [x] Extrude a single vertex or edge into loose geometry
- [x] Extrude along normals
- [x] Extrude to cursor (Ctrl right click)
- [x] Inset: depth, outset, individual
- [x] Bevel: profile shape, clamp overlap
- [x] Bevel: arc mitre at outer corners
- [x] Bisect
- [x] Spin and screw tools
- [x] Poke faces, beautify faces, grid fill, fill holes, limited dissolve, un-subdivide, offset edge loops
- [x] To sphere, shear, bend, push/pull, randomise
- [x] Set flatten (make faces planar)
- [x] Edge crease (Shift E), bevel weight, mark sharp, smooth shading by sharp edges
- [x] Vertex slide (G G)
- [x] Rip fill
- [x] Symmetrize any axis from the menu
- [x] Loop cut slide with even option; subdivide with cuts, smoothness and fractal in F9
- [x] Face assign, select by material, separate by material

## 4. Modifiers
- [x] Mirror, Subdivision, Solidify, Bevel, Array, Decimate, Triangulate, Weld, Smooth, Smooth by Angle, Simple Deform, Cast, Displace, Wireframe
- [x] Boolean (with another object)
- [x] Screw
- [x] Shrinkwrap
- [x] Lattice
- [x] Curve
- [x] Remesh (voxel)
- [x] Skin (tubes around loose edges)
- [x] Mask (by vertex group)
- [x] Build (faces appear over time)
- [x] Wave, Warp
- [x] Edge Split, Weighted Normal
- [x] Laplacian smooth, corrective smooth
- [x] UV Project, UV Warp
- [x] Multires (for sculpting)
- [x] Vertex groups usable by modifiers

## 5. UV
- [x] Seams, angle based unwrap, lightmap pack, cylinder, sphere, from view, smart project, pack, average scale, G R S, A, L
- [x] Cube projection, follow active quads, reset
- [x] Pin and unpin, live unwrap
- [x] Stitch, weld, align, minimise stretch
- [x] Vertex, edge, face, island select modes; UV sync with the view
- [x] Stretch display, checker texture preview
- [x] 2D cursor and snapping

## 6. Sculpt
- [x] Draw, inflate, smooth, flatten, pinch, grab; X symmetry
- [x] Draw sharp, clay, clay strips, clay thumb, layer, blob, crease, fill, scrape, snake hook, thumb, nudge, rotate, slide relax, elastic grab, pose
- [x] Mask painting, invert and clear mask, hide by box
- [x] Remesh (voxel) and dynamic detail
- [x] Multires levels
- [x] Symmetry on any axis and radial
- [x] Falloff curves, stroke spacing, pen pressure
- [x] Mesh filters (smooth, inflate, random all)

## 7. Painting
- [x] Vertex colour brush, texture paint, weight paint (draw, add, subtract, blur, mirror)
- [x] Vertex paint: blur, average, smear, blend modes, fill, sample colour (Shift X)
- [x] Texture paint: clone, mask, fill, gradient, blend modes, stencil
- [x] Weight paint: gradient, vertex groups (many, named), lock and normalise all

## 8. Materials and shading
- [x] Base colour and texture, alpha modes, emission, roughness and metal in view, normal maps
- [x] Material slots list with assign and select
- [x] Preview ball
- [x] Roughness, metal, occlusion and height maps
- [x] Clearcoat, transmission and index of refraction, specular tint
- [x] World lighting from a picture (HDRI)
- [x] Node based material editor (reuse Kiln's node graph)

## 9. Rigging
- [x] Bones, automatic weights, weight paint, pose tool, Auto IK
- [x] Edit bones: extrude from tip (E), subdivide, duplicate, delete, parent and connect, roll, X mirror editing, .L .R naming, symmetrize
- [x] Rest pose, clear pose, apply as rest, paste flipped
- [x] Constraints: IK, copy rotation, copy location, limit rotation, damped track, stretch to, child of
- [x] Bone groups and custom bone shapes

## 10. Animation
- [x] Keys, timeline, auto curves, auto key, shape keys, clips, export
- [x] Insert key menu (location, rotation, scale)
- [x] Graph editor with curve handles
- [x] Layered clips (non-linear animation)
- [x] Drivers
- [x] Markers, motion paths, onion skin
- [x] Constraints applied during playback and export (baked)

## 11. Rendering
- [x] Game view, still render, transparent, direction sheets
- [x] Path traced render with soft light and shadows
- [x] Camera depth of field, motion blur
- [x] Sun, point, spot and area lights with shadows in the still render
- [x] Render animation (PNG frames, GIF, video)
- [x] Compositing: bloom, colour correction, outline, vignette on the render

## 12. Simulation
- [x] Rigid bodies baked to keys
- [x] Cloth baked to shape keys
- [x] Soft body
- [x] Hair cards and strands
- [x] Particles to mesh instances

## 13. Procedural
- [x] Geometry nodes (Kiln node graph over meshes)

## 14. Import and export
- [x] glTF and GLB in and out, FBX in, VRM in
- [x] OBJ in (the older tick was wrong: Model could not read OBJ until 2026-11-30)
- [x] OBJ out with materials
- [x] STL in and out
- [x] PLY in and out
- [x] DAE, USD, Alembic: through a converter (needs Blender installed)
