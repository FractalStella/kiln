# Kiln Model: what to try and what to expect

Model uses the **standard 3D modelling keys** most artists already know. Press **F3** to search every tool. **F1** lists the keys. Right-click opens the menu for what you are editing.

It is Kiln's own modeller, not Blender inside Kiln. Please report anything that behaves differently from what your hands expect, even if it is small.

## Works like Blender
- **Z is up.** G Z moves up. Axis colours: X red, Y green, Z blue.
- **Navigation:** middle drag orbits, Shift pans, Ctrl or the wheel zooms.
- **Transforms:** G R S, axis keys (twice for local), Shift + axis for a plane, typed values, Shift for precision, Ctrl to snap, right-click cancels. Alt G / R / S clear.
- **Selection:** click, Shift click, Ctrl click (shortest path), Alt click (loop), box B, circle C, A, double A, Ctrl I, L, Ctrl L, Ctrl + and Ctrl -.
- **Edit tools:** E (follows the normal), Alt E, I, Ctrl B (wheel adds segments), Ctrl Shift B, Ctrl R (wheel sets the number of cuts, then slide), K, F, J, M, V (rip), Y, P, X, Ctrl X, Alt S, G G (edge slide), Shift N, Ctrl T, Alt J.
- **Hide in edit mode:** H, Shift H, Alt H.
- **Objects:** Shift A at the 3D cursor with Blender's default sizes, Shift D, X, Ctrl J, Ctrl P, Alt P, Ctrl A, Ctrl M, F2, H.
- **3D cursor:** Shift right-click, Shift S, Shift C.
- **F9:** adjust the last Add (vertices, rings, size), Extrude, Inset, Bevel, Subdivide or Merge by Distance.
- **Other:** F3 search, Shift R repeat, Z shading menu, Shift Z, Alt Z, N, T, O, Shift Tab, Pivot box (Median, 3D Cursor, Individual Origins, Active).
- **Export:** glTF. It opens in Blender with Z up.

## Different from Blender
| Area | What is different |
|---|---|
| Keyboard | The number pad and the top number row count as the same keys. In edit mode 1 2 3 pick vertex, edge, face, so use the axis widget or the ` menu for front and right views. |
| Keyboard | `.` frames the selection. The pivot is chosen in the Pivot box at the top. |
| Meshes | No loose edges or lone vertices. Single vertices cannot be extruded. |
| Objects | No linked duplicates (Alt D), no collections. |
| Hidden parts | They come back when you leave edit mode, and are never saved. |
| Pivot | Individual Origins works on whole objects, not on separate parts inside edit mode. |
| Bevel | No profile or clamp settings. |
| UV | Unwrap gives one island per face. No seams. Cylinder, sphere and view projection work. |
| Modifiers | Fewer than Blender: Mirror, Subdivision Surface, Solidify, Bevel, Array, Decimate, Triangulate, Weld, Smooth, Smooth by Angle. |
| Not there | Geometry nodes, shader node editor, workspaces, F4 and Q favourites, snapping to vertices, edges or faces, Ctrl number for subdivision. |
| Sculpt | A few brushes only. |
| Kiln extras | The tool column also has Block, Hole, Bone, Light, Camera and painting tools. |

## Worth trying
1. Add a cylinder, F9, set 12 vertices.
2. Tab, face mode, I, E, S, Ctrl B with the wheel.
3. Ctrl R with 3 cuts, then G G on one loop.
4. Mirror modifier on half a character; move vertices on the centre line.
5. Ctrl A after scaling, then bevel.
6. Export glTF and open it in Blender.

## When you report a problem
Please say what you pressed, what you expected, and what happened. A screenshot helps.
