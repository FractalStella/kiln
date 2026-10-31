# Kiln audit — regression, UX, completeness (2026-10-31)

Written for Claude (or any developer) to work through. The goal: a sellable tool that feels obvious at a glance —
Apple-style: things are where your eye already is, controls live on the object they change (diegetic), every screen
explains itself without prose, nothing is unfinished, nothing is specific to one user's files.

Design direction (diegetic, modern, AAA) and the shared UI kit that implements these fixes: **`docs/UX_VISION.md`**.

**How to use this file.** Items are grouped by priority. Each has *where* (file:line or screen), *what is wrong*,
*fix direction*, and a *done when* check. Work top to bottom; tick items off by deleting them or appending `✅ (commit)`.
Do not invent new features while P0/P1 items remain. Respect the existing rules in `README.md` (theme constants, tab API).

Evidence was gathered by: `cargo build/test --release`, a grep sweep, and `--auto-shot` screenshots of every tab at a
1265×1385 window (empty state + `KILN_SCENARIO=1` populated state) — re-take them the same way to verify UX fixes:
`KILN_DATA_DIR=/tmp/k KILN_AUDIO=off ./target/release/kiln-rs --tab <id> --auto-shot out.png` (Rig 2D needs a file argument).

## Progress (2026-10-31)
Done: P0.1 crash containment · P0.2 Rig 2D undo budget + change token · P1.2 responsive panels/toolbars · P1.3 overlaps · P1.4 developer
overlay (Ctrl+Shift+D) · P1.5 actionable empty states (World, Animate, Anim Nodes) · P1.7 undo in Generate / Anim Nodes / Shaders (shell undo) ·
P1.8 F1 help for Animate / World · P1.9 project name + unsaved dot in the rail · P2 Rig 2D names / bone chips / bone filter / quiet bones / opacity
column · P3 warnings ~140 -> 43, legacy liquid code removed, README · UX_VISION milestone 1 started: Forge 2 theme (Inter, rounded, soft
shadows, calm hover), Rig 2D floating cards on a stage, one-row toolbar.
P0.3 Forward+ parity (HDR passes everywhere, plain colour uniforms, plane decodes sRGB in Forward+/Mobile: diff 6.4 -> 5.8, effects match; translucent layers blend in linear light there) · plain glTF export · all file dialogs off the UI thread.
Open: P1.1 shared toolbar for the other tabs · P1.6 shared export sheet · remaining P2 per-tab items · UX_VISION
milestones 2-5.

---

## 0. Regression status (baseline for every change)

| Check | Result |
|---|---|
| `cargo test --release` | 289 passed, 0 failed, 4 ignored |
| Build warnings | ~140: 26 unused methods, 25 unread fields, 19 unused fns, 22 deprecated `egui::Id`/salt APIs, 4 deprecated renames, unused vars/imports |
| Clippy | **not installed** (`rustup component add clippy`) — run `cargo clippy -- -W clippy::correctness -W clippy::suspicious` once available |
| `.unwrap()` outside tests | ~519 (most are safe invariants; IO/import paths checked — PSD/clip/glTF importers run on a worker thread, so a panic there is reported, not fatal) |
| Glyph coverage | every non-ASCII UI character is in the bundled fonts (a missing `▾` in Patterns was found and fixed in this commit) |

Keep this table green: every PR runs the full test suite and must not add warnings.

---

## P0 — crashes, data loss, runaway memory

1. **No crash safety net.** `src/shell.rs` has no `panic::set_hook` and no `catch_unwind` around tab `ui()`; only
   `gpu/liq2.rs` catches panics. Any bug in any tab kills the app and loses up to 2 minutes (autosave interval).
   *Fix:* install a panic hook that writes an emergency `.kiln` (reuse the autosave path) plus a crash log
   (`~/.local/share/kiln-native/crash-<time>.txt` with backtrace + tab id); wrap each tab's `ui()` in
   `catch_unwind(AssertUnwindSafe(..))`, and on panic show an in-tab error card ("This workspace hit a problem — your
   project was saved. Reload workspace / Send report") instead of exiting. *Done when:* a deliberate `panic!()` in a tab
   leaves the app running and an emergency save on disk.

2. **Rig 2D undo stores the whole document as JSON per step.** `src/tabs/rig2d.rs:69-72` (`commit`) pushes
   `doc.snapshot()` (`src/doc.rs:218`), a JSON `String` of the full document, keeping up to 200. A real project
   (Diane.kiln) is **32.5 MB** of `doc.json` → every edit serialises 32 MB (visible hitch) and history can reach
   **~6.5 GB**. `assets()` (`rig2d.rs:635-638`) also hashes that string to detect changes.
   *Fix:* command/diff-based undo, or structural sharing (`Arc` per node/mesh/anim, snapshot = cheap clone of Arcs),
   plus a byte budget like Patterns' `UNDO_BYTES`; use a monotonically increasing revision counter as the change token
   instead of hashing. *Done when:* 100 edits on Diane.kiln stay under ~300 MB RSS and each edit commits in < 5 ms.

3. **Exported Godot effects differ between renderers.** `src/export.rs:419` turns HDR 2D on only for the
   Compatibility renderer; under Forward+ bright effects over bloom come out ~35 % dimmer than Kiln. Also
   `MAX_WIDTH := 1920` (`export.rs:324`) silently caps effect resolution.
   *Fix:* in Forward+, keep HDR on and convert explicitly (linear→sRGB) in the final display pass; make the cap a
   property on the `.tscn` root (`@export var max_width`). *Done when:* `/tmp/kiln_compare.sh`-style comparison
   (see git history) gives mean diff < 4 in both renderers.

---

## P1 — system-wide UX (fix once, every tab benefits)

### 1.1 Two design languages
Rig 2D uses the icon toolbar (`theme::tool_button`, grouped clusters TOOLS / SCENE / MODE / VIEW / EDIT / IMPORT-EXPORT).
Every other tab uses rows of plain text buttons ("Select [Q]", "+ Line", "Export JSON...", "Download .gdshader").
*Fix:* one shared toolbar component (icon + tooltip with name, shortcut, one-line purpose) used by every tab; text
buttons only for primary actions. Same panel anatomy everywhere: left = *things* (list/browser), centre = *canvas*,
right = *properties of the selection*, top = *tools*, bottom = *time* where relevant.
*Done when:* screenshots of all 12 tabs read as one product.

### 1.2 Layout breaks at ordinary window sizes
At 1265 px wide: Rig 2D canvas shrinks to ~250 px while side panels keep fixed widths; toolbars are cut off
(Rig 2D "Ex[port]", Generate "512x51", Patterns status line, Shaders "BASE"); Anim Nodes' export row runs off-screen;
Dialogue's right panel cuts its "x" buttons. *Fix:* side panels become resizable with min/max and collapse to an icon
strip under a width threshold; toolbars overflow into a "»" menu instead of clipping; the canvas always keeps ≥ 50 %
of the width. *Done when:* every tab is usable at 1280×720 and 2560×1440.

### 1.3 Overlapping text (real rendering bugs)
- Animate: the HUD ("no clip – press + in the timeline") is drawn on top of the shortcut hint line at the top of the
  viewport (`src/tabs/animate.rs:232` + the hint row).
- Paint: the top bar's status text overlaps the "Mirror X / Mirror Y" checkboxes ("Mirr64x64…", `src/tabs/paint.rs:397`).
- Music: the audio-status text overlaps the time/position readout ("N̶o̶ audio device…"), and the render toast covers
  the Master section.
*Fix:* status text goes in the layout (or a right-aligned `with_layout`), never painted at a fixed position over
widgets. *Done when:* no overlapping glyphs in any screenshot at 1265 px and 1920 px.

### 1.4 Debug / developer output visible to customers
Library: "0 items, 0 shown | 0 thumbs cached, 0 pending | refresh 0.03 ms" (`src/tabs/library.rs:248`).
Build: "N objects N tris N draw groups" (`src/tabs/build/viewport.rs:81`). Music toast: "29.4s in 0.14s (209x realtime,
24 cores) peak 0.75 finite=true". Generate: "… ms GPU". GPU name shown twice (rail + status bar).
*Fix:* one Developer overlay (Ctrl+Shift+D) for timings/counters; customer-facing text says what happened in words
("Exported 2 songs"). *Done when:* `grep -rn "ms GPU\|finite=\|draw groups\|thumbs cached"` hits only the dev overlay.

### 1.5 Empty states that strand the user
Good: Music ("Make some music" + three buttons). Weak: Anim Nodes ("No texture. Create one in GENERATE or PATTERNS
first." — no button), Animate (empty Objects list, no hint), World (blank viewport, `0 tris`; the starter floor only
exists after Build was opened once — `src/tabs/build.rs` creates it lazily), Library (Clear enabled with nothing to
clear), Shaders preview, Dialogue playtest (grey square). *Fix:* every empty state = one sentence + the one or two
buttons that fix it (jumping tabs via `tabs::request_tab`), and the shared scene is initialised at startup, not by
visiting Build. *Done when:* a first-time user can reach a result from any tab without reading help.

### 1.6 Export is scattered and named inconsistently
"Export GLB", "Godot bundle", "Export dialogue + Godot addon...", "Export for Godot (whole project)", "Save _env.tres...",
"Download .gdshader" (web wording in a desktop app), "Save Godot shader...", Rig 2D's folder export. *Fix:* one
**Export** button per tab in the same toolbar slot, opening one sheet: target (Godot project folder / files / image /
video), what is included (checkboxes with sizes), destination remembered per project. "Library → Export for Godot"
becomes the whole-project version of the same sheet. *Done when:* every export path goes through the shared sheet and
names match.

### 1.7 Undo is inconsistent
Rig 2D, Build, Animate, World, Music, Dialogue, Patterns, Paint each have their own stack and their own button
placement (top row, toolbar, text "undo 0 / redo 0", inside the "Tile" section…); **Generate, Anim Nodes and Shaders
have no undo at all**. *Fix:* a tiny `UndoStack<T>` with byte budget + labels used by every tab, undo/redo in the
shell (rail or title bar) routed to the active tab, menu shows "Undo Move layer". *Done when:* Ctrl+Z works and shows
what it will undo in all 12 tabs.

### 1.8 Help is prose, and missing in places
Animate and World return an empty `help()` (F1 shows nothing). Most tabs explain themselves with paragraphs
("Drag from an orange dot to a green dot; click a green dot to disconnect", "Click = primary – Right = secondary –
Shift = remove"). *Fix:* make the interaction self-evident (hover affordances, cursor changes, ghost previews,
handles that label themselves — Rig 2D's smart selection is the model) and keep help to F1 + tooltips. Remove inline
instruction paragraphs that restate tooltips. *Done when:* every tab has F1 content and no panel shows more than one
line of instruction at a time.

### 1.9 Project identity
The rail shows New / Open / Save / Save as / Recent / Help as plain buttons, but never the **project name or unsaved
state**. *Fix:* project name + "•" when dirty at the top of the rail (click = Save as / rename / reveal in folder),
Recent as a real list with thumbnails. *Done when:* you can always see which file you are in and whether it is saved.

---

## P2 — per workspace

### RIG 2D
- **Imported names are raw.** Moho imports show `L|Hand Back__0007`, `B|B56`, `G|CG_witch_psd__0001`. Strip known
  exporter prefixes (`L|`, `B|`, `G|`, `InvBG|`) and the `__NNNN` PSD index for display (keep the raw name for re-import
  matching, `src/import/gltf_rig.rs`). *Done when:* the witch imports as "Hand Back", "Back Leg", …
- **Bone chips / counts are noise on Moho rigs.** Moho binds every bone with zero weight, so every layer shows
  "●●●● +82" and every bone row "14". Count a bone only when its weight on the layer exceeds ~1 % (bind data in
  `LayerData.bind`, chips in `rig2d/multi.rs:bound_icon`, counts in `images.rs:layers_of_bone` / `multi.rs:bound_count`).
  Optionally prune zero-weight bones from `bind.bones` on import.
- **89-bone tree is unusable**: deep indentation, no search, no collapse. Add filter field, collapse/expand, auto-scroll
  to the selected bone, show depth with guide lines instead of indentation past level 4.
- **Bones drawn over the art by default** clutter the canvas (Diane: 89 coloured bones on top of the picture). Dim bones
  to outlines outside the Bone/Weights tools; full colour only on hover/selection.
- Per-row "100%" opacity field on every layer is visual noise; show it only when ≠ 100 % or on hover.
- `fx_layers.rs:207` comment says "effects cannot be exported to glTF; offers to bake" — outdated since live Godot
  effects exist; re-check that UI path still makes sense.
- `export.rs:175`: per-layer shader stacks are still "cannot be exported" — either export them (same pass system as
  effect layers, clipped to the layer) or block them with a visible badge on the layer.
- Godot FX: masks limited to 3 masked effect layers (R/G/B packing); export silently drops the rest with a note — use a
  texture array or one mask texture per layer.
- Status bar + left rail both print the GPU model.

### BUILD (3D)
- Text-button tool column ("Select [Q]", "Block [B]" …) → icon toolbar (see 1.1).
- "untitled" label next to Godot bundle is unexplained (scene name?) — make it the editable scene name.
- Shapes palette is good; give it a search field and recently-used row.
- Self-test code lives in shipping paths (`build/viewport.rs:64-65` `KILN_SELALL`, `selftest` state, `build/scenario.rs`).

### WORLD
- Blank viewport on a fresh session (see 1.5) and no empty-state message.
- Raw numeric fields ("E 0.60", "yaw 35 pitch -50"): give the sun a draggable direction gizmo in the viewport
  (diegetic) and label energies.
- "camera free" orange toggle is unexplained. No F1 help.
- Several notes explain Godot behaviour in prose ("Preview glow is an approximation…") — move to tooltips.

### ANIMATE (3D)
- HUD text overlap (1.3). Default transform mode is Rotate (E) while everywhere else it is Move.
- Empty Objects list with no guidance; the timeline bar is a row of text buttons ("Key sel (I)", "Delete key", "Copy",
  "Paste", "ease"). No F1 help.

### PAINT
- Top bar overlap (1.3). Tool buttons labelled "Pencil B" mix name and shortcut — use icons + tooltip like Patterns.
- Paint and Patterns are two different painting engines with different brushes, palettes (Paint has 4 presets,
  Patterns 41), stabilizer (Patterns only) and stamps. Unify the brush engine and palette system (one module used
  by both) so improvements land everywhere.

### GENERATE
- No undo (1.7). Top bar truncates at narrow widths.
- "target – choose texture – / Replace" vs Patterns' "Replace "name"" — same action, two UIs; unify.

### PATTERNS
- Status line in the canvas header truncates; tile size + undo/redo hidden inside the "Tile" section — move undo to
  the shell (1.7) and tile size next to the canvas.
- Pixel stamps and HD stamps are two separate systems; consider converting the pixel stamps into HD shapes rendered
  without anti-aliasing so there is one list.

### SHADERS
- No undo. "Download .gdshader" wording. The "BASE" header is clipped. Generated code panel needs a horizontal
  scrollbar that does not overlap the last line.
- Screen FX vs 3D shader stack are two modes behind a top toggle that is easy to miss — make them two clear entries.

### ANIM NODES
- Graph canvas is a narrow grey strip (~350 px) while the right panel takes half the window; nodes render too small
  to read and the graph does not auto-fit. Give the graph the centre, auto-fit on load, readable node size.
- Export buttons run off-screen ("Save MOV ProRes (alpha)…"): group under one Export sheet (1.6).
- No undo.

### DIALOGUE
- 13 text "+ X" buttons in four wrapped rows → a node palette (icons, drag into the graph) or the right-click menu only.
- Graph renders tiny and off-centre on load (same auto-fit issue as Anim Nodes).
- Right panel overflows horizontally (choice "x" buttons clipped).

### MUSIC
- Status overlap (1.3); developer render stats in toasts (1.4).
- Mixer channel strips stack vertically in the right panel and need long scrolling — horizontal console strips under
  the tracker / roll fit better.

### LIBRARY
- Debug counters (1.4). "Clear" enabled when empty. "Export 0 selected…" label — hide the count at 0.
- "Make something new: Tile / Noise / Pixels / Model / Shader / Music" are tab jumps disguised as creation buttons —
  make them create the thing and open it.

---

## P3 — genericity and code health

- **Tests depend on one user's machine.** `src/import/gltf_rig.rs:150,192,200` hard-code
  `/home/fractal/Projects/godot/...`; the tests silently pass when the files are missing. Move small fixtures into
  `tests/fixtures/` (a trimmed Moho glTF with a bone-nested layer, as in the witch) and fail loudly when absent.
- **Debug hooks in the shipping binary.** ~40 `KILN_*` environment variables and 13 `test_scenario` functions are
  compiled into release (`world.rs:165-168`, `rig2d.rs:337-341`, `build/scenario.rs`, `build/viewport.rs:64`).
  Put them behind `#[cfg(feature = "dev")]` so customers cannot hit them and the binary shrinks.
- **~140 warnings / dead code**: delete unused functions, fields and variants; migrate deprecated egui `Id` APIs.
- **README is stale**: says 148 tests (now 289); Rig 2D `.glb` "cannot hold" effects (it can now); describe the
  Godot FX pipeline (multi-pass SubViewports, pose mirroring, renderer differences).
- **Importer assumptions**: the glTF importer now stacks by node order (Moho convention, fixed in commit
  "glTF rig import: stack layers in the file's node order"); verify with a Blender-exported 2D rig and a Spine/DragonBones
  export so other tools are not mis-ordered (add a per-import "layer order" option if they disagree).
- **Unwrap audit**: convert the remaining `unwrap()`s on user data (`src/tabs/build/import.rs` 19, `src/export.rs` 10,
  `dialogue.rs` 9, `music.rs` 6) to errors shown in the UI.

---

## Suggested order of work

1. P0.1 crash safety net, P0.2 Rig 2D undo memory (both protect customers' work).
2. P1.3 overlaps + P1.4 debug text (small, very visible).
3. P1.2 responsive layout, then P1.1 shared toolbar + panel anatomy (biggest perceived-quality jump).
4. P1.7 shared undo, P1.6 shared export sheet, P1.5 empty states, P1.8 help, P1.9 project identity.
5. P2 per-tab items, then P3 hygiene; P0.3 Forward+ parity whenever Godot export is touched next.

After each step: `cargo test --release`, zero new warnings, re-shoot the affected tabs at 1265 px and 1920 px and
compare against the screenshots described above.
