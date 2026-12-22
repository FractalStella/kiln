# E - Icons audit (read-only; repo at origin/release; nothing built or rendered, drawing code read)

Paths are relative to the repository root . F = src/modules/forge/tabs/forge.

## 1. The icon system: there are at least 9 icon mechanisms, not one

| # | Mechanism | Where | Size / stroke | Colour decided by |
|---|---|---|---|---|
| 1 | `theme::glyph(painter, id, centre, colour)`: ~146 string-ID vector glyphs drawn with egui shapes | src/ui/theme/glyphs.rs:413-1292 | 16 px box (`size::ICON`, spacing.rs:38), 12 px `BADGE`; stroke 1.5 / thin 1.1 / soft fill alpha 70 | caller. Buttons: `icon_btn` (widgets.rs:862) = TEXT_SECONDARY, TEXT on hover, TEXT_MUTED disabled. Toolbars: `glyph_tint(id)` (widgets.rs:512) hard-codes 20 ids to a colour |
| 2 | Module marks `theme::icon(id)` ("rig2d", "build", "world", "animate", "paint", "generate", "patterns", "shaders", "nodes", "dialogue", "music", "studio", "daw", "font", "library" + fallback circle) | glyphs.rs:3-145 | 18 px, stroke 1.6 | group colour |
| 3 | `kind_icon(kind)` 3D outliner kinds: mesh, light, spawn, bone, camera | glyphs.rs:147-190 | 16 px, stroke 1.3 | caller |
| 4 | `hearth::mark(id)` large module pictograms, 33 ids (rig, particles, brushes, tiles, ref, rooms, pose, sfx, photo, vector...) | src/app/hearth.rs:18-351 | scalable (`s`), stroke 2*s | module group colour (`glaze`) |
| 5 | `forge_ui::icon(name)` another set: chip, bolt, flame, crown, phone, globe, pixels, frame, gauge, book, plug, link, check | src/ui/forge_ui.rs:45-165 | | caller |
| 6 | Forge node-kind glyphs (`Glyph` enum, 33 shapes) | F/core/kind_glyphs.rs:50-310, F/core/kinds.rs:34-70 | 16 px, stroke ~1.3 | `kinds::family_color`: 3D=GROUP_1, 2D=GROUP_7, UI=GROUP_4, other=TEXT_SECONDARY (kinds.rs:218) |
| 7 | Forge stage-toolbar private glyphs: `tool_glyph` (select/move/rotate/scale/rect) + `small_glyph` (lock, unlock, group, ungroup, grid, smart, local, ruler, pan, list, anchor) | F/stage/stage_overlay.rs:6-57, 547-629 | stroke 1.6-1.7 | `tint(name)` stage_overlay.rs:534: one colour per tool (move=DANGER red, scale=WARNING, rotate=GROUP_4, select=GROUP_6, pan=INFO...) |
| 8 | Forge dock-family marks (Files, Animate, Tiles, Audio, Output, Changes) | F/core/dock_tabs.rs:100-150, colours :77-86 | stroke 1.3 | `family_tint` (6 colours) |
| 9 | Godot editor SVG atlas (`icons::paint`), built from Godot's own editor icons | F/core/icons.rs:25; build/godot_icons.rs | 32 px cells | tint arg. Used only for folder emblems/pickers (library.rs:257, :378, add_part.rs:117) |
| + | Text characters / emoji in labels | see section 4 | font size | label colour |
| + | KilnIcons.ttf (Material font, PUA) loaded as font "icons" (theme.rs:176) but no PUA char appears in any .rs file: dead asset |  | | |
| + | Hand-rolled toggles: `eye_toggle`, `lock_toggle`, `radio_eye`, `collider_toggle`, `switch_icon`, `drive_icon` | glyphs.rs:195-385 | 20x18 hit box, stroke 1.3 | own state logic |

Godot-side (godot/host/*.gd, godot/addons) draws no icons. `assets/icons` holds only kiln.svg. `assets/modules` is empty (module pictures not drawn).

Wiring: icon-only buttons are `icon_btn(ui,id,tip)` (24x24), `tinted_icon_button` (34x28, Forge/debug), `icon_btn_tinted`, `btn_icon`, `icon_toggle`, `chip_toggle`. Menu items get icons by keyword guess: `infer_glyph(label)` (widgets.rs:240-470, ~70 branches, ~50 target ids). Unknown ids silently fall back to a plain circle (glyphs.rs:1297) and `icon()` falls back to a circle too (glyphs.rs:142). Example of a miss: `theme::glyph(.., "save", ..)` at src/app/shell/windows.rs:146 draws a circle - no "save" glyph exists.

Stroke widths differ per mechanism: 1.1/1.3/1.5/1.6/1.7 px and fill styles (soft fill, solid fill, outline) are mixed with no rule. Colour has two jobs mixed together: state (accent = on) and identity (per-icon hue via `glyph_tint`, per-toolbar hue in Forge).

## 2. Look-alike icons with different meanings (and same icon, different tint)

A. **Same glyph, tint carries the meaning (the user's complaint)**
1. `"collider"` used for two different Forge toolbar buttons: F/stage/stage_overlay.rs:898 (teal/INFO, "Mesh: make colliders and outlines") and :922 (pink/GROUP_1, "Sprite: make a collider from the picture"). Same shape, different colour, different target. The 4 Forge popup icons (anchor blue GROUP_6, collider teal, collider pink, bone violet; :799-802) use colour as the only identity.
2. Forge node kinds: the 2D and 3D versions share one glyph and differ only by tint (3D GROUP_1 vs 2D GROUP_7, kinds.rs:218). Pairs: Node3D/Node2D, StaticBody3D/2D, CharacterBody3D/2D, RigidBody3D/2D, Area3D/2D, Camera3D/2D, Marker3D/2D, Path3D/2D, AudioStreamPlayer3D/2D, CPUParticles3D/2D (kinds.rs:94-171). Also `Empty` is Node/Node2D/Node3D, `Mesh`==`Generic3D` (kind_glyphs.rs:58), Lamp = OmniLight3D = PointLight2D, Row = HBox = VBox, Button = HSlider = ProgressBar = CheckBox = OptionButton, Text = Label = RichTextLabel = LineEdit, Panel = ColorRect = Panel = Margin = Scroll, Sprite = Sprite2D = AnimatedSprite2D = TextureRect, Tiles = TileMapLayer = GridContainer, Mesh = MeshInstance3D and the 4 primitive MeshInstance3D entries differ (sphere/cylinder/capsule/plane are distinct - good).
3. Forge toolbar: select and the "list"/"local" toggles share colour GROUP_6; rotate/grid/smart share GROUP_4; scale/lock/ruler share WARNING; pan/group/ungroup share INFO; unlock/rect/bones share GROUP_7 (stage_overlay.rs:536-543). Colour therefore does not identify function either.
4. Forge file kinds are told apart by tint only: .tscn GROUP_2 and .kn GROUP_2, .gd GROUP_5 and .tres/.res/.material GROUP_5 (F/core/file_kinds.rs:54-72); glyph_for gives all FileClass::Other the one Document glyph (library.rs:42-52).
5. Dock-family tints: Tiles GROUP_7 = Rect/unlock; Audio INFO = Pan/Group tools; Files WARNING = Scale/Lock (dock_tabs.rs:77-86): one hue means 3-4 unrelated things.
6. `glyph_tint`: delete, stop and record are all DANGER (widgets.rs:519); plus, check, play all SUCCESS (:514, :520); one red for "destroy", "stop", "recording".

B. **Near-identical shapes for different functions**
1. `"move"` 4-way arrow (glyphs.rs:635) vs Forge Move tool (stage_overlay.rs:24) vs Forge Pan (:608, same 4 arrows + centre dot, only the dot differs, colours red vs blue) - move object and pan view look the same. Nearly the same as "up/down/left/right" chevron cross too.
2. `"group"` (glyphs.rs:835) == `"folder"` (:850) == `"switch"` outline (:1139) == `"open"` (:854): the same tabbed-folder silhouette (group is the folder without the tab-line). Also `dock_tabs::mark(Files)` and Forge `Glyph::Folder`.
3. `"duplicate"` (:928, two overlapped squares, back thin/front soft) vs `"overlays"` (:1157, identical construction, 11 px squares) vs `"clip"`: duplicate and overlays look alike.
4. `"light"|"lamp"` bulb (glyphs.rs:436) vs `kind_icon "light"` sun-with-rays (:158) vs module icon `"world"` (sun with 8 rays, :20) vs hearth `"particles"` (dot + 8 rays, hearth.rs:44) vs Forge `Glyph::Zone`/`Sun`: sun/rays shape = light, world, particles.
5. Module icon `"build"` (hexagon cube, :14) == `kind_icon "mesh"` (:152) == Forge `cube()` (kind_glyphs.rs:42) == glyph `"cube"`: one 3D-cube shape means module "Build", "mesh", "mesh node" and "cube".
6. Module icon `"rig2d"` (two circles + line, :8) == `kind_icon "bone"` == glyph `"bone"` == Forge "Bones" popup (stage_overlay.rs:941).
7. `"collider"` (corner brackets + circle, :507) vs `"camview"` (corner brackets + circle, :1101) vs `"fit"` (corner brackets + square, :858) vs `"trigger"` (dashed square + dot, :1051): four "bracket" icons that differ by a dot.
8. `"fog"` (3 offset lines, :514), `"rows"`/`"rows_compact"`/`"rows_large"` (stacked bars, :897), `"menu"` hamburger (:1077), `"wind"`, `dock_tabs::mark(Output)` = three lines, glyph "rows_compact" for the Output dock (dock_tabs.rs:93), `"list"` toolbar glyph: all are 3 horizontal lines.
9. `"filter"` (two circles, :1130) vs `"blend"` (two circles, :1135) vs `"radial"`; `"merge"` vs `"anchor"`; `"setup"` (a stick figure, :874) is used as the **Inspector/"Traits" dock icon** (docking.rs:367) and for the import-settings empty state (assets.rs:454) - it reads as "person/pose".
10. `"pen"` is both "edit/rename/comment/label/replace/draw/skin" (infer_glyph widgets.rs:~362, ~455) and the Paint drawing tool (paint 2 uses, pixel). Rename and brush share one icon.
11. `"check"` stands for check, verify, validate, **save, apply, update, commit, confirm** (infer_glyph :259-265) - save = tick.
12. `"fit"` stands for resize, transform, scale, fit, zoom, frame, focus, normalise (infer_glyph) although a dedicated `"scale"` glyph exists (:655).
13. `"gear"` stands for set, switch, toggle, auto, setup, plugins, input map, change projects (infer_glyph :~430); `"close"` stands for none, clear, clear selection, deselect, ignore, close, quit; `"up"` stands for fold/collapse/move up.
14. Two icon tables use the same id for different drawings: glyph `"paint"` (three fading dots, :933) vs module icon `"paint"` (3x3 checker, :36); glyph `"animate"`/`"music"` forward to icon(); glyph `"camera"` vs kind_icon `"camera"` (slightly different geometry); glyph `"bolt"` (:1209) vs forge_ui `"bolt"` (:58); glyph `"check"` vs forge_ui `"check"`; glyph `"linked"` vs forge_ui `"link"`.
15. Empty states use the `"plus"` glyph for "nothing here / no commits / no notes / no results" (forge_ui::empty: uidesign.rs:890, git/projects.rs:929/:1077/:1178, notes.rs:641, jams/browse.rs:778, jams.rs:1492, audio/studio.rs:1586, arrange.rs:397, cut/panels.rs:679, tiles.rs:1091, add_part.rs:296, scene3d/panels.rs:2181 = 13 uses) and `"select"` (cursor) for "nothing selected / no characters / no settings match" (11 uses). "plus" in an empty state looks like an Add button.
16. Forge text glyph collisions: `⧉` = Duplicate (core/hub.rs:951) and "open the scene this placeholder comes from" (core/panels.rs:1262, `◌` when held); `▲` = warning (hub.rs:1774, :1803; home.rs:409; panels.rs:1223 plus git/tools.rs:175, 282, 601, 825), scroll-up (theme/chrome.rs:289), "floor up" (stage/gm_paint.rs:67), expand-up; `▶` = play (traits_card.rs:292), start node (story/dialogue/canvas.rs:57), "Next" (present.rs:1521), "playing" (:929); `●` = recording (audio 7+), dirty (code.rs:680), connected (panels.rs:1660), ready (presets_ed.rs:521), done (journey.rs:315), current branch (git/tools.rs:459), selected project (tab_strip.rs:209); `◆` = animation key (traits_card.rs:231, cut/panels.rs:78/753/768/866, rig2d x2ui.rs:859/955), "shape" menu (present.rs:1670), mind-map shape tool (mind.rs:374), class symbol `◇` (script/ide_ui.rs:144); `✎` = pen tool (mind.rs:405), comment node (dialogue canvas.rs:67), editor tab in Forge (stage/view.rs:306); `◉` = mind-map node (mind.rs:403) and "visible" (uidesign.rs:906); `✓` and `✔` both used for ok.
17. Toggles: visibility is drawn 5 ways: `eye_toggle` (eye / two dashes when hidden, glyphs.rs:195), `radio_eye` (ring+dot, :344), `◉`/`○` text (uidesign.rs:906), `●`/`○` buttons (particles.rs:965, tiles.rs:1260), and a "show" button using glyph "eye" (console.rs:316). Locked colour is ACCENT, unlocked is SEPARATOR (near invisible, glyphs.rs:325-330); the plain `"lock"` glyph and Forge's own `small_glyph "lock"` (stage_overlay.rs:551) are different drawings again.

## 3. Same function, different icons across modules

| Function | Variants (with evidence) |
|---|---|
| Delete / remove | bin glyph `"delete"` (paint 4, gfx 1, refboard 1); text `x` in 13 Forge `sbtn("x")` (hub.rs:873/948/1000/1551, panels.rs:1563/1705, profiler.rs:699, stage_overlay.rs:315...); `×` (Forge code_tools.rs:248/341, board.rs:3355, model/pose/panels.rs:298/367/563); `✖` (model/rooms/plan.rs:934); `🗑` emoji (mind.rs:770); `✕` (assets/library.rs:1567). Forge uses 0 bin glyphs for delete. |
| Close | `"close"` glyph (~70 uses) vs `×` text (22 files) vs `✕`; Forge tabs/chips use "x" text. |
| Add | `"plus"` glyph, `"+ Node"` text button (panels.rs:812), `"create"` (box with plus) for "new script" (panels.rs:822), `"plus"` for New scene and New script (home.rs:265, :319): same icon for two different creations. |
| Duplicate | glyph `"duplicate"` (paint, gfx, app); `⧉` text (hub.rs:951); words "Copy"/"Duplicate" (anim_ed.rs:205, data_editors.rs:773, presets_ed.rs:495). |
| Rename / edit | `"pen"` (infer_glyph), `✎` (mind, forge tab), words "Rename" (anim_ed.rs:201, panels.rs:1738). |
| Visibility | see 2B-17. |
| Lock | glyph `"lock"`, `lock_toggle`, Forge `small_glyph lock/unlock`, `🔒` emoji (vector.rs:956). |
| Settings | `"gear"` (app 1), `"setup"` (stick figure, Forge Traits dock, assets.rs:454), `⚙` (board.rs:179 emoji list), `⋯` buttons. |
| Search | `"search"` glyph (app 2, paint 1), `🔍` emoji (board.rs:179, assets), none in Forge fields (kit TextEdit hint only). |
| Folder | glyph `"folder"`, Forge `Glyph::Folder`, Godot atlas `Folder`, dock_tabs mark, hand-drawn `paint_folder` (library.rs:243), `📁` (assets/library.rs:1362). 6 drawings. |
| Play / stop | glyph `"play"`/`"stop"`/`"pause"`/`"record"`, `▶`/`■`/`⏸`/`⏮`/`⏭`/`●` text (audio/wavedit.rs:1068-1072, cut/panels.rs:1096-1131 incl. `|◀` `▶|`, insight.rs:195/198, traits_card.rs:292/295, music.rs:1680, arrange.rs:638). |
| Undo / redo | glyph `"undo"`/`"redo"` (paint 5); `⟲ ⟳` (model/rooms.rs:1375/1379 for rotate 90), `↺` (traits_card.rs:253 reset; present Back), `⟲ Step` (scenes.rs:1363 restart). The same curl arrow means undo, reset, rotate, restart. |
| Save | no glyph; `check` via infer_glyph; `"save"` missing (windows.rs:146 draws circle). |
| Export/import | `"export"`/`"import"` glyphs (tray arrows) correct; Forge `import` used as a drop spot (home.rs:177). infer_glyph maps ~25 file-type words to `"export"`. |
| More / menu | `⋯` (Forge x5: console.rs:279, library_bar.rs:125, anim_panel.rs:679, inspector_bar.rs:70, panels.rs:830; pixel hint text), `☰` (mind.rs:518, scribe 337 justify), glyph `"menu"` (paint, app, code). |
| Disclosure | `▾ ▸ ▼ ▶` text (≥60 uses; code/view.rs:74, files.rs:250, panels.rs:250, inspector_pages.rs:354, scene3d/model_ops.rs:690) vs glyph `"down"/"right"` chevrons (graphics.rs:407, many). |
| Move / reorder | glyph `"up"/"down"` (audio, rig, scenes, scribe), `↑ ↓` (hub.rs:957/960, list_edit.rs:199/203), `▲ ▼` (gm_paint.rs:67/70). |
| Rotate/scale/move | glyphs.rs:635-660 vs Forge `tool_glyph` (stage_overlay.rs:24-57) - two independent drawings of the same three tools; move uses filled arrowheads in one, open chevrons in the other. |
| 2D/3D node types | `kind_icon` (5 kinds, gfx/scene3d/panels.rs:2117), Forge `Glyph` (33), Godot atlas class icons, glyph `cube/obj/lamp/camera/bone/mesh`, hearth marks. |
| Star/favourite | `★ ☆` text (audio x6, scene3d/model_keys.rs:2651, forge library.rs:922, library_bar.rs:138) vs glyph `"star"` (paint 1). |
| Align left/right | text `☰` for Justify (scribe.rs:337) and "•≡"/"1≡" for lists (scribe.rs:376/380, present.rs:808): no align/list glyphs exist. |

## 4. Text / emoji standing in for icons (non-comment code lines; /tmp scan of 150 lines + single-char buttons)
- Single-character Forge buttons: `sbtn("x")` 13, `sbtn("×")` 4, `↑`2 `↓`1 `▲`1 `▼`1 `■`1 `▶`1 `⧉`1 = 25 in Forge (0 shared with the glyph set); whole app 7 `×` + 13 `x` + same.
- Other: `⋯` 10, `●/○` 28, `◆/◇` 14, `▾/▸` ~53, `✓/✔` 18, `★/☆` 13, `✂` x3 (audio/studio.rs:1426, cut/panels.rs:61), `⟲ ⟳ ↺ ↻` 6, `⏸ ⏹ ⏺ ⏭ ⏮ ⏩` 9, `≡ ☰` 7, `◀ ▶` in Back/Next buttons (story, audio, present, git: 8), `✎` 4, `▤ ▦ ◉ ↗ ✎` as mind-map tool icons (mind.rs:367-507), emoji `🔒 🗑 📁 🔍 ⚠` (vector.rs:956, mind.rs:770, assets/library.rs:1362, board.rs:179).
- Emoji depend on the font fallback (colour/mono differs on Windows vs Linux); fonts/tabs/font/chars.rs lists are character data, not icons.
- Glyph count by module (explicit ids in call sites): paint ~56, rig ~25, app ~15, gfx ~13, board 14; Forge ≈ 9 `icon_btn/glyph` call sites in 147 files.

## 5. Missing / unconventional icons and the conventional alternative (from Blender, Godot, Unity, Photoshop, Krita, Figma conventions; no web search used)
| Feature | Kiln now | Convention |
|---|---|---|
| Save | tick / circle | floppy-disk (universal; Photoshop/Krita/Blender use it or text) |
| Delete | `x` / `×` | trash can; `×` only for "close tab / remove chip / clear field" |
| Inspector panel | stick figure ("setup", docking.rs:367) | Godot: info/"i" or sliders; Unity: "i"-circle; Blender: properties sliders/orange square |
| Scene tree / Parts dock | "nodes" boxes+curve | Godot hierarchy: tree/branch (stacked indented rows); Unity: list-tree |
| Hide state | two dashes | eye with slash (Blender/Photoshop/Figma use closed-eye or struck eye) |
| Lock | ok shape; unlocked colour SEPARATOR (invisible) | open padlock same contrast |
| Move vs Pan | same 4-arrows | Move: 4-arrow cross; Pan: hand (Photoshop/Figma/Krita) |
| Rotate | curl arrow (also undo/reset) | circular arrow (270-300 deg), distinct from undo's hooked arrow |
| Scale | square + diagonal arrow (also "fit") | Blender: square with corner arrow; Godot: box with 4 corner handles; zoom/fit = magnifier or corner-brackets |
| Search | magnifier OK; Forge none | magnifier |
| Settings | gear OK | gear; "⋯" is "more", not settings |
| More actions | `⋯` (Forge) vs `☰` (mind) vs "menu" | horizontal ellipsis for overflow, hamburger only for the app/module menu |
| Instantiate scene | "linked" chain | Godot: scene icon with "link/instance" overlay (chain acceptable but distinct from "parent/follow", which also maps to "linked") |
| New script | "create" box+plus | Godot: script page with plus |
| Layers | diamond stack | Blender/Photoshop/Krita: stacked sheets; "layers" is also Forge "Arrange" (stage/arrange.rs:66), which means lock/group/snap/measure: Arrange = Godot's Group/Lock/Snap icons or align icon |
| View options | eye (stage_overlay.rs:123) | Blender "Overlays/Shading" icons (circle + dots, monitor); eye is visibility |
| Skeleton/bones | two circles + line OK | Blender/Godot: bone shape (octahedron) |
| Colliders | corner brackets | Godot: CollisionShape icon; Unity: wire box/sphere; brackets conflict with "fit" |
| Output / messages | 3 lines | terminal/console `>_` or speech-text (Godot Output), not a list |
| Debug steps | step_into/over/out | VS Code/Godot arrows: fine; "Continue" uses `"play"` (same as run/preview), convention: play-with-bar |
| Warning | `▲` text (DECORATION/WARNING) | triangle with `!` (error = circle `!`) |
| Empty state | plus / cursor | illustration or neutral icon (box/inbox), not Add |
| Favourite | text star | star glyph exists (glyphs.rs:1285) but unused in Forge/audio |
| Align/list/justify | text tricks | align glyphs (4 bars), bullet list, numbered list |
| Align left/centre in toolbars | no glyphs | standard 4-line align icons |

Counts: ~146 vector glyph ids; 9 icon mechanisms; 6 identical-shape-different-tint clusters (A1-A6); 17 look-alike clusters (B1-B17); 25 single-char text buttons in Forge; 0 delete-bin uses in Forge vs 17+ `x/×` uses; 1 confirmed missing glyph referenced (`save`); ~50 module-agnostic ids returned by a keyword guesser (`infer_glyph`).
