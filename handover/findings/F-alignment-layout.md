# F — Alignment and layout stability (read-only audit, release checkout)

## 1. Centred vs left-aligned content
Counts of `vertical_centered|centered_and_justified|horizontal_centered` in src/modules: forge 4, audio 4, rig 2, paint 2, jams 2, git 2, board 2, others 1 each (about 28). There is no rule saying when content is centred. Centring is chosen per call site.

**Paint colour panel (the user's example).**
- `paint/tabs/paint/colour_panel.rs:112` wraps the wheel in `ui.vertical_centered`. The rows below it are left-aligned:
  - the swatch row at :118 (`ui.horizontal`);
  - the palette and sliders sections.
  So the panel mixes a centred widget with left-aligned rows.
- `wheel_size()` (:47) is `width.max(WHEEL_MIN = 160)`, so the wheel is as wide as the panel. It only looks centred when it exactly fills the width.
- In a narrow float, `width < 160` makes the wheel overflow to the right. `vertical_centered` cannot centre something wider than its space, so the wheel then sits at the left edge and spills out. This is my reading of the code; I did not run it.
- The `colour_dock` frame (:62-70) exists once. Docked and floating panels share it through `dock/host.rs` `floats()` (:406), so the only difference between the two is the width.
- The wheel is drawn with `allocate_exact_size`, with no alignment of its own (`theme/colour_wheel.rs:123-124`).
- `colour_block` (`paint/chrome.rs:195`) also uses `vertical_centered`, so the rail's colour squares are centred.

**Other centring, by module**
- Empty states: `theme/states.rs:64` is `vertical_centered` inside a card centred on the rect. Callers of `forge_ui::empty`:
  - forge 23, rig 8, scene3d 5, git 5, audio 5, texture 4, uidesign 3, story 3.
  - Inside left-aligned panels this gives a centred blob. Some call sites centre it themselves (`rig/inspector.rs:138`), others do not (`audio/studio.rs:1269`, `foley.rs:516`, `wavedit.rs:836`).
- `audio/foley.rs:608` uses `centered_and_justified`. `model/rooms/plan.rs:1425` and `rig/timeline.rs:539` use `vertical_centered` for hints.
- Windows: `theme::dialog_window` anchors `Align2::CENTER_CENTER`, but it is used only in paint (2 calls). There are 72 `egui::Window::new` calls under src/modules (forge 41, code 9, rig 7, git 5, story 3, board 2, others 1 each). 36 forge and 7 code windows call `dialog_look`. Positions and anchors are decided per window.
- Forge has 56 `Align2::CENTER` or `centered` hits. Most are anchors for windows and overlays.

**Best implementation:** `theme::bars` slots (left, centre, right placed by one rule, `bars.rs:43-100`) and the paint `rail`. They place things by rule instead of by call site.

## 2. Property rows and forms
- `theme/rows.rs` (47 lines) only paints selected-row backgrounds and drop lines. There is **no shared property-row or form-row helper**.
- Existing helpers:
  - `slider_row` (`widgets.rs:1099`): name column of `min(36% of width, LABEL_W=150)`, rail, `ROW_VALUE_W` 76. It handles narrow widths by shrinking the name first. Callers: audio 19, paint 3, forge/rig/model 0.
  - `theme::grid()` (`spacing.rs:172`, `egui::Grid` with GAP×2 and ROW_H): forge 22, board 5, scenes 4, jams 3, code 3, texture 2, story 2, rig 2, paint 2, audio 2, others 1.
  - `theme::section/section_title/section_row` (`widgets.rs:1033-1067`): forge 44, model 43, texture 30, audio 18, cut 14, paint 13, assets 11, fonts 9, others fewer. This is the one widely adopted piece. A left-aligned `egui::Grid` of rows is how the form helpers are built.
- Ad hoc fixed widths:
  - `add_sized([N.0, ..])`: rig 12, model 12, forge 9, texture 3, audio 3, photo 2, cut 2.
  - `set_min_width/set_width/exact_width` with a literal of 2–3 digits: forge 24, audio 16, scribe 9, rig 7, and more across 20 modules.
  - Per-module label widths:
    - forge `cutscene_ed.rs:322` (`label_w = 150.0`);
    - forge `projset.rs:628` (uses `LABEL_W`);
    - board `roadmap.rs:5` (`LABEL = 280.0`);
    - brushes `brushes.rs:45`.
  - Per-module panel sizes: audio, texture and rig hard-code `egui::Panel::left/right` size ranges (see §4).
- Section headers: `CollapsingHeader` is used raw in forge 25, rig 15, model 3, code 3, settings 2, jams 2, assets 2, notes 1, board 1, audio 1. There is `theme::disclosure` (`widgets.rs:1004`) and a forge-only `forge_ui::fold_band/fold_band_with` (`forge_ui.rs:380,416`), so there are three header styles. `section_title` is the non-folding one.
- Colour pickers: 62 calls of `kit::color_edit_button_*`, which wrap egui's stock picker (`kit.rs:537-557`): model 17, forge 12, rig 5, texture 4, paint 4, others. `theme::colour_wheel` is used only by the paint colour panel. The paint picker is the better one, and nothing else uses it.
- Best: Paint's `slider_row` plus `section_title` (width-aware, truncating, one value-box width). Worst: forge, rig and model, which build rows by hand with `add_sized`.

## 3. Layout-shift hazards
- **Scrollbars.** `theme.rs:241` sets `scroll.floating = false` globally, so every vertical scroll area takes 10 px from the content width when content overflows. A list growing past its height, or a section folding or unfolding, reflows everything inside.
  - 261 `ScrollArea::` in modules, 142 with `auto_shrink([false..])`.
  - `beside_scrollbar()` (`theme.rs:52`) is called only from paint (1) and home (4). It reserves the width only when the content overflows, so the content still jumps.
  - Paint's own comment at `colour_panel.rs:66` says "the scroll bar, which floats over the content", which contradicts the global `floating = false`. Only `bars.rs:248` (rail) sets `floating = true`.
  - Fix idea (not for now): decide one policy and put it in one scroll helper. `scroll_list` (`chrome.rs:260`) is a start, with `AlwaysVisible`, and is used rarely.
- **Wrapping.** `horizontal_wrapped` in modules: forge 75, texture 31, rig 28, story 24, audio 21, assets 19 (about 280 in total). Toolbars wrap onto a second row and shift the content under them. The shared bar wraps deliberately (`bars.rs:100,158`) and keeps slot widths between frames via `id`. The ad hoc ones do not.
- **State-dependent size.** About 140 `.strong()` calls, some on the selected item (bold is wider than regular). About 26 `if on {a} else {b}` size flips. Only 5 `add_visible/set_invisible/set_opacity` calls, so appear/disappear is mostly done with `if cond { add }`, which does not reserve space.
  - The kit's hand-drawn controls (swatch ring in `colour_panel.rs:122-128`: the ring thickness goes from 1 to `SELECTED_EDGE`, but it is drawn inside the same rect, so it is stable) are the good pattern.
- **Right-to-left blocks.** 105 `Layout::right_to_left` blocks put the value or action at the right. If it grows, it pushes the label. `slider_row` fixes the value width. The other modules (audio studio.rs 1040, 1338, 1536, 1780, 1887; rig inspector.rs 222, 452, 532) do not.
- **Hover-dependent UI:** `theme/states.rs:150` and `windows heat` (`window_heat`) are paint only, with no size change.

## 4. Shared panel frame vs per-module frames
- `ui/dock.rs` is "the one panel frame" (header, tabs, menu, fold, control rows, body, footer: `dock.rs:1-3,19-40`). `PanelSpec` is used in 13 modules (board, brushes, fonts, forge, git, model, notes, refboard, rig, settings, story, team, paint) plus `gfx/scene3d`. Most of them set `menu: false, fold: false, control_rows: 0, footer: false`, so only the header look is shared.
- There are **three docking implementations**:
  1. `dock::host::Host` plus `Tree` (full tree docking, floats, splits, adaptive icon strips): **paint only** (`paint/tabs/paint/docks.rs:122`). This is the baseline.
  2. `dock::movable::movable/host` (simpler edge docking): board 2, brushes 2, fonts 5, git 2, model 4, notes 2, settings 2, team 1.
  3. Forge's own `forge/core/docking.rs` (952 lines, own `Zone`, `Side`, `Layout`), which builds on `movable::zones` and `PanelSpec` but not on `Host`.
- **Other modules use raw `egui::Panel::left/right/top/bottom`:** audio 13, texture 12, forge 8, rig 6, scribe 6, story 4, pixel 4, fonts 4, particles 3, jams 3, present 3, cut 3, scenes 3, tiles 3, refboard 3, and more. Sizes are hard-coded per module (for example texture `nodes.rs:685`, `patterns.rs:1525/1567/2044/2088`, `texmix.rs:453/559`; audio `studio.rs:1695/1704/1741`, `music.rs:1582/2307/2315`). These panels cannot be moved, floated or re-docked.
- Not on any shared dock: audio, texture, particles, photo, vector, pixel, scribe, code, cut, scenes, present, tiles, jams, assets, database, mind, playtest, uidesign, level, translate (20 of 34).
- Floating: only paint (`host.rs floats()` :406) and forge allow free floats. Forge draws 41 `egui::Window` calls of its own.

## 5. Top bars and burger
- Guide (`docs/design.md:36-37`): mode and document name left, main action right, rarely used actions behind ⋯.
- Shared helper: `theme::top_bar` (`widgets.rs:1132`, over `bar_row` → `theme::bar` slots), with the accent underline. Used by 26 modules (counts: audio 8, texture 5, model 3, story 3, fonts 2, others 1, scene3d 7).
- Modules **without** `top_bar`: brushes, forge, level, paint, pixel, refboard, rig, translate (8 of 34).
  - Forge: own menubar (`forge/core/menubar.rs`, a "Menu" button when compact, otherwise File/Edit… menus), with a `File` menu that is different from the ⋯ pattern.
  - Paint: `chrome.rs:394` own tab strip, with `more_menu` in the palette area (`status_bar.rs:236`) and the status bar built through `theme::bar` (`status_bar.rs:59`) — it is the only user of `theme::bar` outside `top_bar`.
  - Rig: own `toolbar()` (`rig/tabs/rig2d/chrome.rs:92`) plus a `rig_layers` Panel. Pixel, brushes, refboard: custom.
  - Level and translate: no bar and no menu at all.
- `more_menu` (⋯) present in 24 modules; absent in code, level, photo, rig, scenes, settings, team, translate, vector (9). Code, photo, scenes, team, vector and settings have a `top_bar` but no ⋯.
- Audio has 8 `top_bar` calls and 4 `more_menu`, so it builds a bar per tab; texture 5/2; model 3/2; story 3/1.

## Summary of best implementations to copy
- Docking and floating: `dock::host::Host` (paint only).
- Bars: `theme::bar` slots and `top_bar`.
- Rows: `slider_row` plus `section_title`.
- Colour: `theme::colour_wheel`, used nowhere except paint.
- Windows: `theme::dialog_window`, used 2 times (paint) against 72 raw windows.
- The `kit::hand_drawn` stable-ring swatch pattern.
