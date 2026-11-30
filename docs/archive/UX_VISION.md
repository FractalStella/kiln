# Kiln UX vision — diegetic, modern, AAA

Companion to `docs/AUDIT.md` (which lists what is broken). This file says what the product should *feel* like and gives
concrete, buildable designs for egui. Work the AUDIT P0/P1 items first; the shared UI kit in §7 is the vehicle for both.

Reference bar: Procreate (nothing between you and the art), Figma (contextual properties, one toolbar), Blender 4 /
Unreal 5 (dense power, but calm), Apple Final Cut / Logic (direct manipulation, beautiful defaults), Linear (speed,
command palette, motion).

---

## 1. Principles (use them to settle every design argument)

1. **The canvas is the interface.** Panels serve the canvas; they never squeeze it. The work fills the window, edge to edge.
2. **Edit where it is.** A value that has a place on screen is edited *there*: sun direction on the sky, fog distance as
   rings on the ground, a bone's weights on the mesh, an effect's light as a draggable sun. Number fields are the fallback.
3. **Show, don't tell.** If a control needs a sentence of instructions, the control is wrong. Cursors, hover highlights,
   ghost previews and self-labelling handles replace paragraphs.
4. **Calm by default, rich on demand.** Show only what applies to the current selection and tool. Advanced settings exist
   but sit one click away (expanding chips, "More" disclosure).
5. **Try before you apply.** Hovering a preset, filter, palette, blend mode or effect previews it live; moving away
   reverts; clicking commits. Nothing is a blind dropdown.
6. **One way to do a thing.** Same toolbar, same inspector, same export sheet, same undo, same colours in every workspace.
7. **Everything is reversible and visible.** Every action is undoable, named ("Undo Move 3 layers"), and its result is
   visible where you are looking (inline toast near the cursor, not a status line at the bottom).

---

## 2. Visual system — "Forge 2"

Keep the identity (charcoal + ember, `src/theme.rs`) but make it calmer and deeper.

**Surfaces and depth.** Three elevation levels instead of flat boxes:
- *Stage* (`INK0`): the full-bleed canvas / viewport. Always behind everything.
- *Floating panels* (`INK1` at ~94 % opacity, 10 px corner radius, 1 px top inner highlight `rgba(255,240,220,0.05)`,
  soft drop shadow 0/8/24 px `rgba(0,0,0,0.45)`): toolbars, inspector, timeline, palettes float over the stage with an
  8 px margin, like Procreate / Figma UI3. Docking stays possible, but the default is floating.
- *Popovers* (`INK2`, 8 px radius, stronger shadow): menus, pickers, command palette, toasts.

**Colour roles** (strict — today orange is everywhere, so nothing stands out):
- Ember = *the* accent: current selection, the one primary button per view, active tool. Never decorative.
- Neutrals (`BONE*`) for all text and icons; 3 text levels only (primary / secondary / disabled at 40 % opacity).
- Semantic: teal = rig (bones, weights, skin), gold = time (keys, playhead, clips), moss = success / live, rust = destructive
  and recording (auto-key). Each object kind keeps its identity colour everywhere it appears (bone colours already do).

**Typography.** Chakra Petch is a display face: keep it for headings, workspace names and big numbers. Add a highly
legible UI face (Inter, OFL) for body text, labels and fields at 12–13 px. JetBrains Mono only for code and tracker
cells. Scale: 11 (caption) / 12 (label) / 13 (body) / 15 (section title) / 20 (panel title) / 28 (empty-state headline).
Tabular numbers in every numeric field so values do not jitter while scrubbing.

**Spacing.** 4 px base grid: 4 / 8 / 12 / 16 / 24 / 32. Controls 28 px tall (touch- and pen-friendly), icons 20 px on a
28 px hit target. Every stroke pixel-aligned (`painter.round_to_pixel`), every icon drawn crisp at 1×, 1.5×, 2×.

**Iconography.** One stroke icon family (extend `theme::glyph`), 1.5 px stroke, rounded caps, 20 px. Every tool,
workspace and object kind has an icon; labels appear in tooltips (name + shortcut + one-line purpose), in the command
palette, and in wide layouts only.

**Motion** (egui: `ctx.animate_value_with_time`, `animate_bool_with_time`). 120 ms ease-out for hover and press,
180 ms for panels and popovers opening, 240 ms for layout changes (panel collapse, canvas re-fit). Selection outlines
draw on with a quick sweep; new keyframes pop (scale 1.3 → 1); deleted items fade and collapse instead of vanishing.
Numbers tween when changed by presets. Respect a "Reduce motion" preference.

**States.** Hover = surface lifts one step + 1 px ember-tinted outline; pressed = inset; keyboard focus = 2 px focus
ring (visible only when navigating by keyboard); disabled = 40 % opacity of the normal look (not a different grey);
loading = skeleton shimmer in the exact shape of the content, never a blank area.

---

## 3. App shell

```
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│ ◉ Diane •   Rig 2D ▸ Mainline        [ ⌘K  Search actions, assets, layers…  ]   ↶ ↷  Export ▸ │  title bar
├──┬─────────────────────────────────────────────────────────────────────────────────────────┤
│▣ │  ╭ tools ╮                                                       ╭ inspector ─────────╮ │
│◇ │  │ ↖ ✎ ⬡ │              full-bleed canvas / viewport              │ only the selection │ │
│◎ │  ╰───────╯                                                       ╰────────────────────╯ │
│≋ │                    [ contextual bar floats next to the selection ]                      │
│  │  ╭ timeline / shelf (only where time or assets matter) ──────────────────────────────╮  │
│⌂ │  ╰──────────────────────────────────────────────────────────────────────────────────╯  │
└──┴─────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Title bar:** project name + unsaved dot (click: rename, Save as, reveal in folder, versions), breadcrumb of the
  current context, the command palette field, global undo/redo (routed to the active workspace, tooltip names the
  step), one **Export** button (the shared export sheet, AUDIT 1.6).
- **Rail:** icon-only, grouped with thin separators — *Draw* (Rig 2D, Paint, Patterns), *3D* (Build, World, Animate),
  *Make* (Generate, Shaders, Anim Nodes), *Story & sound* (Dialogue, Music), and Library pinned at the bottom with Home.
  Labels on hover; a small dot badge for "has unsaved / has errors / export running". Project buttons move to Home and
  the title bar.
- **Command palette (Ctrl+K):** every action of every workspace (with shortcut shown), every asset, layer, bone, clip,
  song and conversation; typing "bloom" offers "Add Bloom effect layer", "Open Bloom in Shaders", "Bloom.tres asset".
  It doubles as the searchable help.
- **Asset shelf (Ctrl+Space, any workspace):** the Library slides up as a strip of live thumbnails from the bottom edge;
  drag any asset onto any canvas (texture → layer / material / fill; song → dialogue cue; shader → object). The Library
  workspace remains for organising.
- **Home:** recent projects as large thumbnails (auto-captured from the last workspace), templates ("2D character rig",
  "PSX level", "Seamless texture set", "Visual novel scene", "Chiptune"), and a drop zone. Shown at launch and from ⌂.
- **Notifications:** short results appear as a pill *near the cursor* for 2 s ("Exported to …/Diane ↗" — click opens the
  folder); long jobs (exports, renders, imports) show a progress chip in the title bar with cancel, and a history popover.
- **Settings:** UI scale (90–150 %), reduce motion, autosave interval, default export folder, theme accent.

---

## 4. Interaction patterns (build once in the kit, use everywhere)

- **Contextual bar.** Rig 2D's canvas action bar becomes a kit component: a small floating toolbar that sits beside the
  current selection on every canvas (layers, 3D objects, nodes, notes, dialogue nodes) with the 4–6 most likely actions.
- **Scrub fields.** Every number: drag the label horizontally to change it (Shift = fine, Ctrl = snap), click to type,
  arrow keys nudge, the unit is shown faintly. Sliders only where the range is the point (opacity, strength).
- **In-place HUD while dragging.** Moving/rotating/scaling shows the value next to the cursor (Rig 2D does this — make it
  universal), plus snapping guides with distances.
- **Hover-to-preview** for presets, palettes, filters, blend modes, shader templates, generator presets, music
  instruments (plays a note), dialogue portraits (shows the expression in the playtest frame).
- **Variations grid.** Anywhere there is a seed or "Randomize": a 2×2 / 3×3 grid of live variants; click one to adopt
  it, click again to branch from it.
- **Drag to connect / bind.** Drag a layer onto a bone to bind it; a texture onto an object to assign it; a node port
  onto another; a song onto a dialogue node. Valid targets glow while dragging; invalid ones dim.
- **Radial tool menu.** Hold Space (or right-click-hold) on a canvas: the workspace's tools in a ring under the cursor,
  release on one to pick it (pen and tablet friendly).
- **Inspector as chips.** Sections collapse to one-line summary chips ("Skinned · 4 bones", "Physics: jiggle",
  "Mask: 2 shapes"); click to expand; the chip's icon jumps to the matching canvas mode.
- **Before / after.** A split slider over any preview (shaders, filters, effects, colour adjustments, export preview).
- **Undo history.** A popover from the undo button with named, thumbnailed steps; click any step to go there.
- **Keyboard everywhere.** Every action reachable via the palette; shortcuts identical across workspaces for the same
  verb (V/Q select, B brush, E eraser, G fill, I pick, Tab mode, Space play, F frame, H helpers).

---

## 5. Workspace ideas (diegetic first)

**Rig 2D**
- Bones rendered as slim translucent outlines in their identity colour; they solidify on hover / in the Bone and Weights
  tools. Selecting a layer lights its bones and draws faint "strings" from the layer's centre to them; selecting a bone
  tints the area it influences (heat-map at 25 % opacity) instead of only outlining bounding boxes.
- Bind by dragging a layer (from the canvas or list) onto a bone; unbind by dragging it off into empty space.
- Weight brush cursor shows radius *and* strength as a filled ring; the bone being painted pulses.
- Timeline rows and keys coloured by bone / layer identity colour; scrubbing the ruler shows a pose thumbnail.
- The camera frame looks like a device frame with safe areas and the export resolution; "Godot preview" toggle shows
  exactly what the exported scene will render (effects included).
- Pose library: thumbnails of saved poses along the timeline's left edge; drag one onto the timeline to key it.

**Build (3D)**
- Viewport-first: shape palette becomes a bottom shelf of rendered thumbnails you drag in; materials as live spheres.
- Hover a face/edge/vertex to pre-highlight it (mode switches implicitly with modifier keys); measurements appear on
  hover (edge length, face area); grid snapping shows ghost placement before the drop.
- Clickable orientation cube in the corner; double-click an object to frame it.

**World**
- A sky dome you can grab: drag the sun across the sky (yaw/pitch), scroll on it to change intensity; a time-of-day
  dial (dawn → night) that animates sun colour, sky and fog together.
- Fog near/far drawn as two rings on the ground plane, draggable. Presets as rendered thumbnails ("PSX dusk",
  "Night forest", "Clear noon") with hover preview.

**Animate (3D)**
- Auto-key on = a thin rust border around the viewport (Maya/Blender convention, instantly readable).
- Motion trails on the selected object; drag a trail point to retime / reshape.
- Dope sheet and curves share Rig 2D's timeline component.

**Paint and Patterns** (one brush engine — AUDIT P2)
- The brush cursor shows the real tip (size, shape, colour, opacity), the stabilizer string, and symmetry ghosts.
- Hold-to-reveal colour puck (Procreate-style) under the cursor: hue ring + value square + recent colours.
- Palette docked as a strip on the canvas bottom edge; drag colours onto the canvas to fill, onto each other to blend.
- Patterns: the repeated tiles fade toward the edges so the editable tile reads instantly; the output square is a
  draggable frame (drag its corner to change "tiles across").

**Generate**
- A gallery wall of live thumbnails; selecting one expands it to the stage with its sliders floating over the preview;
  a variations grid replaces "Randomize".

**Shaders / Screen FX**
- Effects as a stack of cards on the preview's right edge (toggle, drag to reorder, strength slider on the card);
  before/after split; the effect's light handle drawn as a sun on the preview.

**Anim Nodes**
- Graph auto-fits; each node shows a tiny live waveform of its output; the output node shows the animated texture.

**Dialogue**
- Nodes show the speaker's portrait, colour and first line; choices fan out as labelled lanes; playtest is a game-like
  frame (text box, portrait, choices) docked beside the graph and highlights the current node as you play.

**Music**
- Piano roll notes coloured by instrument; loop region dragged on the ruler; horizontal mixer strips under the editor;
  instrument cards play a note on hover; waveform previews for samples.

**Library**
- Masonry grid with hover-play animated thumbnails, Space = quick look (large preview, plays audio/animation), tags and
  smart collections ("Used in Rig 2D", "Not used anywhere", "Animated"), and "Where is this used?" with jump links.

---

## 6. AAA polish checklist

- 60 fps idle and while scrubbing on the target GPU; never a frame hitch on click (move heavy work off the UI thread,
  show skeletons).
- No layout jumps: reserve space for things that appear (errors, chips); panels animate size changes.
- Consistent 4 px grid, pixel-aligned strokes, crisp icons at every UI scale.
- Every task > 300 ms shows progress; every task > 2 s can be cancelled.
- Every empty state: illustration/icon + one sentence + one or two buttons.
- Every destructive action is undoable; confirmations only for things undo cannot restore (closing unsaved work).
- Contrast WCAG AA for text; focus visible; UI scale setting; all actions keyboard-reachable.
- Branded launch: splash with the kiln mark for < 1 s, then Home; app icon and file icons for `.kiln`.
- Sound (optional, off by default): soft clicks for key placement and snapping.

---

## 7. Implementation plan (egui)

Build a `src/ui/kit/` module and migrate tab by tab — no tab draws its own buttons, panels or toasts after migration.

| Component | Purpose |
|---|---|
| `FloatPanel` | elevated, rounded, shadowed panel; dock/float; collapse to icon strip; remembers size |
| `Toolbar`, `IconButton`, `ToolGroup` | the single toolbar; overflow "»" menu; tooltip = name + shortcut + purpose |
| `Scrub` | drag-label numeric field (fine/snap modifiers, units, tabular digits) |
| `Chip`, `ChipSection` | inspector summary chips that expand |
| `Segmented`, `Swatch`, `ColorPuck` | mode switches, colours |
| `ContextBar` | floating actions beside a canvas selection |
| `HoverPreview` | try-before-apply wrapper: preview on hover, revert on leave, commit on click |
| `Variations` | grid of seeded variants |
| `CommandPalette` | Ctrl+K; tabs register actions via `Tab::actions()` (new trait method) |
| `Toast`, `Progress` | cursor pills, title-bar job chips |
| `EmptyState` | icon + headline + buttons |
| `UndoStack<T>` | shared undo with labels and byte budget (AUDIT 1.7) |
| `ExportSheet` | shared export dialog (AUDIT 1.6) |
| `Timeline` | one timeline for Rig 2D / Animate / Nodes (keys, ruler, scrub thumbnails) |

Milestones:
1. Kit foundations (FloatPanel, Toolbar, IconButton, Scrub, Toast, EmptyState) + Forge 2 tokens + Inter font; migrate
   **Rig 2D** fully as the flagship.
2. Shell: title bar, grouped rail, Home, command palette, asset shelf.
3. Migrate Paint + Patterns (and unify their brush engine), then Build/World/Animate (shared viewport chrome).
4. Migrate Generate, Shaders, Anim Nodes, Dialogue, Music, Library.
5. Diegetic extras per §5 and the polish checklist.

Verify each milestone with screenshots of every migrated tab at 1280×720 and 2560×1440 (see AUDIT §0) and a short
screen recording of the main flow of that workspace.
