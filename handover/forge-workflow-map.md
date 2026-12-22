# Forge layout: where every everyday job lives

Checked on 22 Dec 2026 against:
- the menus and docks in the Godot 4.7.2 editor source (scene, 2D, 3D, files, inspector, groups, import and run code, plus the per-node tools)
- Forge on Kiln's `release` branch at `6e9717c`
- the audit in `ui-audit/review/forge.md`

This is a map for the mockups, not a test of the running program. "Forge has it" means its command or label is in the code. It was not run again here.

**Place** is one of:
- **Screen**: always visible
- **Context**: in the bar over the view, only while that kind of node is selected
- **Menu**: one click away
- **Tab**: a panel or document tab

**Gap** marks a job with no visible place in the previous mockup (`refined-2-assets-below.png`).

## 1. Fixed parts of the window

| Part | Holds |
|---|---|
| ≡ | Scene, Edit, View, Help: new, open, recent, save all, reload, run a tool script, panels and saved layouts |
| Project name ▾ | Project settings, input map, autoloads, plugins, packages, translation, open the folder |
| Play group | Play, play this scene, pause, one frame. Play turns into Stop |
| Document tabs | Scenes, scripts, shaders, visual shaders |
| View bar, left | Select, move, rotate, scale, measure, local or global, snap |
| View bar, middle | **Context bar**. Always starts at the same place, so nothing moves |
| View bar, right | Camera or zoom, shading or screen shape, Show, 3D or 2D |
| Right column | Scene and History. Properties, Signals and Groups |
| Bottom panel | Assets, Output, Debugger, Animation, Audio, Changes |
| Status bar | Saved time, selection, warnings, frame rate and scene cost |

## 2. Running and fixing

| Job | Forge has it | Place | Gap |
|---|---|---|---|
| Play the project | Yes | Screen: Play | |
| Play only this scene | Yes | Screen: button beside Play | Gap |
| Play another scene | Yes, in Files | Menu: right-click a scene in Assets | Gap |
| Pause, one frame, stop | Yes | Screen: beside Play | |
| Movie maker, more than one game window | Yes, in Debug | Menu: right-click Play | Gap |
| Messages and errors | Yes | Tab: Output. The status bar shows the count and opens it | Gap |
| Breakpoints, stack, variables | Yes | Tab: Debugger | Gap |
| Profiler, video memory, network | Yes | Tab: Debugger, as its own pages. No separate Profiler tab any more | |
| Nodes of the running game | Yes | Scene panel: "Running game" switch, only while playing | Gap |
| Change the game while it runs | Yes | Properties, while playing | Gap |
| Show colliders and paths in the game | Yes | Menu: Show | Gap |

## 3. Scenes and nodes

| Job | Forge has it | Place | Gap |
|---|---|---|---|
| New, open or reopen a scene | Yes | + beside the document tabs, or ≡ | |
| New scene that inherits another | Yes, as a variant | Menu: right-click a scene in Assets | Gap |
| Add a node | Yes | Screen: + in the Scene panel | |
| Place a scene inside this one | Yes | Drag from Assets, or right-click it | Gap |
| Find a node, also by type or group | Yes, by name | Screen: search in the Scene panel | |
| Rename, duplicate, delete, copy, paste | Yes | Menu: right-click a node, plus the usual keys | |
| Change a node's type | Yes | Menu: right-click a node | Gap |
| Save a branch as a scene | Yes | Menu: right-click a node | Gap |
| Editable children, make local | Yes | Menu: right-click a placed scene | Gap |
| Attach or open a script | Yes | Script mark on the node's row, or + | |
| Unique name | Yes | Menu: right-click a node | Gap |
| Hide a node | Yes | Screen: eye on its row | |
| Lock a node | Yes | Screen: lock on its row, shown on hover or when locked | Gap |
| Select a group as one | Yes | Menu: right-click. Its row then shows a mark | Gap |
| Signals | Yes | Tab: Signals, with a count | Gap |
| Groups | Yes | Tab: Groups, with a count | Gap |
| Undo history | Yes | Tab: History | Gap |

## 4. The view

| Job | Forge has it | Place | Gap |
|---|---|---|---|
| Select, move, rotate, scale | Yes | Screen | |
| Measure | Yes, key M only | Screen: ruler after Scale | Gap |
| Local or global axes | Yes | Screen | |
| Snap on and off, and its steps | Yes | Screen: click the grid mark, ▾ for steps, smart, guide and pixel snap | |
| Snap to a vertex, drop to the floor | Yes | Hold a key while moving. Drop to floor is in the right-click menu | Gap |
| Set or reset the pivot | Yes | Menu: right-click in the view | Gap |
| Camera angle, orthographic, two or four views | Yes | Menu: Perspective ▾ | |
| Shading and debug views | Yes | Menu: Lit ▾ | |
| Preview sun and sky | Yes | Menu: Lit ▾ | Gap |
| Grid, icons, helpers, cost | Yes | Menu: Show ▾ | |
| 2D rulers | Yes | Screen in 2D. Show ▾ turns them off | Gap |
| 2D guides | Yes, for snapping | Drag out of a ruler | Gap |
| 2D zoom | Yes | Screen in 2D: the percentage | Gap |
| Screen shape: 16:9, 16:10, 21:9, 4:3, phone, own size | Only while playing | Menu: Screen ▾. Only previews, changes nothing | Gap |
| How the game stretches: off, canvas, viewport. Keep, keep width, keep height, expand | In Project settings | Menu: last section of Screen ▾ | Gap |
| Preview another language | Yes | Menu: Show ▾ | Gap |
| Scatter scenes with a brush (new in 4.7) | Not found | Context: when a scene is picked in Assets | Gap |

## 5. Assets

| Job | Forge has it | Place | Gap |
|---|---|---|---|
| Browse folders | Yes | Screen: folder tree with file counts | Gap |
| See and go up the path | Yes | Screen: every part of the path is a button | Gap |
| Favourites and recent | Favourites yes, recent for scenes | Screen: top of the tree | Gap |
| Search the whole project | Yes | Screen: search in the panel's header | |
| Show one kind only | Yes | Screen: All, Scenes, Models, Materials, Textures, Sounds, Scripts. More ▾ holds Kiln's Cast, Moments, Maps and Saved | |
| Sort, or group by kind | Sort yes | Screen: ▾ beside the kinds | Gap |
| Picture size, tiles or list | Yes | Screen: slider and two buttons | Gap |
| See more at once | Yes, as a drawer | Drag the panel's top edge, or double-click a tab for full height | Gap |
| Import files | Yes | Screen: import button, or drop files in | Gap |
| Import settings | Yes, in a window | Properties shows them when a file is selected | Gap |
| New folder, script, shader, resource | Yes | Screen: + in the panel's header | |
| Where a file is used, rename, move, delete | Yes | "Used in" in Properties. The rest by right-click | Gap |
| Colour a folder | Yes | Menu: right-click a folder | Gap |
| Kits and online library | Yes | Last line of the folder tree | Gap |

## 6. Bigger editors

| Job | Forge has it | Place | Gap |
|---|---|---|---|
| Scripts | Yes | Tab: document | |
| Shader code and visual shader | Yes | Tab: document | Gap |
| Animation, keys and curves | Yes | Tab: Animation | |
| Animation states | Yes | Tab: Animation, when an animation tree is selected | Gap |
| Audio buses and effects | Yes | Tab: Audio | Gap |
| Tiles | Yes | Tab: Tiles, added last while a tile layer is selected | Gap |
| Sprite frames | Yes | Tab: Frames, added last while an animated sprite is selected | Gap |
| Theme and styles | Yes | Tab: document | Gap |
| Version control | Yes | Tab: Changes, with a count | |
| Project settings, input, autoloads | Yes | Menu: project name | Gap |
| Export | Yes | Screen: Export in Kiln's bar | |
| Kiln's own Cast, Moments, Flow and Ledger | Yes | Tab: document, opened from + beside the tabs | Gap |

## 7. The context bar

It starts at one fixed place and shows the kind of node, then its tools. With nothing selected it is empty. With several kinds selected it shows only what they share. When a tool cannot be used it stays there, dimmed.

| Selected | Tools |
|---|---|
| Mesh | Add collider ▾, Outline, Walkable area, UV ▾ (view UV1 and UV2, unwrap for baked light) |
| Control | Anchors ▾, Size in container ▾, Wrap in ▾ |
| Control inside a container | Same, with Anchors dimmed and Size in container active |
| Aspect ratio container | Same as Control, plus Ratio ▾ (16:9, 4:3, 1:1, own) and Fit ▾ (inside, cover, width, height) |
| Sprite (2D) | Add collider, Shadow shape, Turn into ▾ (mesh, polygon), Region |
| Animated sprite | Frames, Play |
| Collision shape | Shape ▾, Fit to mesh |
| Collision or other polygon | Edit points, Add, Remove. Polygon also has UV and Bones |
| Rigid, static or character body | Add collider ▾, Layers ▾ |
| Path (2D and 3D) | Select, Add, Remove, Curve handles, Tilt (3D), Close, Mirror handles ▾ |
| Skeleton (3D) | Edit bones, Pose ▾ (reset, apply to rest), Make physical bones, Insert key ▾ |
| Skeleton (2D) | Make bones, Pose ▾ (reset, save as rest) |
| Tile layer | Paint, Line, Box, Fill, Erase, Pick, Terrain. The tiles are in the Tiles tab |
| Grid map | Paint, Box, Fill, Erase, Pick, Floor, Turn ▾ |
| Particles | Restart, Fit visible area, Emit from ▾ (a mesh in 3D, a picture in 2D), Turn into CPU or GPU |
| Camera | Look through, Preview, Match the view. Camera (2D) has Limits |
| Light, sun | Aim from the view, Range, Bake |
| Navigation area | Bake, Clear |
| Navigation obstacle | Edit points, Flip, Clear |
| Multi mesh | Scatter on a surface ▾ |
| Baked light, voxel light, occluder | Bake |
| Block shapes (CSG) | Join ▾ (add, cut, overlap), Turn into mesh |
| Audio source | Listen, Range |
| Animation player, tree | Open the Animation tab |
| Placed scene | Open scene, Editable children, See changes |

### Add collider
- Exact (trimesh), Convex, Simple convex, Several convex
- Box, Sphere, Capsule, Cylinder
- Put it beside the mesh or in a new static body. Kiln picks "beside" when the parent is already a body.

### Anchors
- All 16 Godot presets
- Distance from the edge
- Keep its size
- Scale with the screen, which is Godot's "Set to Current Ratio"

### Size in container
- Across and down: Fill, Start, Centre, End
- Expand, and the share it takes

### Wrap in
- Margin, Centre, Aspect ratio, Scroll, Vertical box, Horizontal box, Grid, Panel

## 8. New work, compared with Forge today

Most of this moves things Forge already has. I did not find these in its code, so they would be new:
- Grouping Assets by kind, and a Materials filter
- Import settings inside Properties instead of a window
- Screen shapes in the editor view, not only while playing
- Wrap in ▾
- Several convex, and the Box, Sphere, Capsule and Cylinder colliders made from a mesh
- UV views and unwrap
- Scattering on a surface, scene brush, physical bones

These two change something you have today, so they need your yes when the work is planned:
- The Profiler becomes a page of the Debugger
- The scene tree's lock mark shows only on hover or when locked

## 9. Icons and menus

- One icon has one meaning. No icon stands for two things, and each shows what it is for.
- The four mesh colliders show the same U-shaped object with the collider around it. Box, Sphere, Capsule and Cylinder show their own shape.
- New drawings, in Kiln's own line style, are in `new-source/kit/icons-new.js`.
- Menu rows are 21 px high with 15 px icons. Menus are only as wide as their text.
- Picture-only choices, such as the 16 anchor presets, show the name of the chosen one beside them, and every name on hover.
