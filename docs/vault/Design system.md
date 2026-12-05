# Design system

## Identity (owner's rules, do not break)
Warm kiln/forge: soot + cream surfaces, ember-orange accent; bricks live on as form (fired-brick module tiles in running bond, the
brick motif), not as a literal brick wall. Rejected: grey restyle, brown
"poop" palette, navy, flat bootstrap cards, gradients, gloss, intro animations, cartoon scenes. Depth = bevels / recessed / lit edges.
Colours: `theme::INK0..3` surfaces, `BONE/BONE2/BONE3` text levels, `EMBER` = THE accent (selection, active tool, the one primary
button). `TEAL` rig, `GOLD` time, `MOSS` ok/live, `RUST`/`DANGER` destructive + recording.

## The UX rule of 2026-11-17 (why the redesign)
Kiln used one generic layout everywhere ("right side panel with all the buttons"). It fails: users cannot find Export between 10
irrelevant buttons, panels overlap at small sizes. **Each module gets the layout its job needs, modelled on the app people
already know for that job** (see each module note). Apple-level obviousness: the user knows where to click without being told.

### Checklist for every module
1. **One primary action**, right-most in the top bar, ember-filled (`theme::primary_button`): Export / Record / Render / Present.
   Everything to do with export lives behind it (an export sheet/window with that format's options), not scattered.
2. **Top bar** (`theme::top_bar`): left = mode switch (`theme::segmented`) and/or document name; right = primary, then a few
   secondary actions; rare stuff in `theme::more_menu` (⋯).
3. **Show only what applies now**: tools for the current mode, properties for the current selection. Empty states say what to do
   first with one button.
4. **Layout from the reference app**, not from the other modules: e.g. Fonts = glyph grid → glyph editor (Glyphs), Audio = record
   view / arrangement (GarageBand), Present = slide strip + slide + inspector (Keynote).
5. **No overlap at 1280x720**; nothing important hidden at 1920x1080. Side panels use `theme::fixed_panel`, sizes relative to
   the window, collapse or wrap gracefully. Check with the windowless screenshots.
6. Labels in plain words; tooltips carry the shortcut. No paragraph of instructions where a better control would do.
7. Keep features: move, regroup, hide behind disclosure — never delete working functionality.

## UI kit (`src/ui/theme.rs`, bottom)
`primary_button(ui, glyph, text, tip)`, `quiet_button`, `segmented(ui, &mut v, &[(v, label, tip)])`, `more_menu(ui, tip, |ui| ..)`,
`section(ui, title)`, `top_bar(ui, id, left, right)` (right side is right-to-left: add the primary button first). Older:
`tool_button` (30x28 icon + rich tooltip), `icon_text_button`, `card()/bar_card()`, `fixed_panel`, `empty_state`, `glyph(painter, id, ..)`
(icon ids: grep `"[a-z]+" =>` in theme.rs), `drag_value`, `slider`.

## forge kit, 2026-11-25 (`src/ui/forge_ui.rs`, owner said panels looked "bootstrap AI like")
Fired-brick widgets for panels: `slab`/`slab_fold` (bevelled section with a heat line), `brick`/`bricks` (choice tiles with icon well and glaze), `field`/`left_label`, `value`, `heat_meter`, `chip`, `callout` (accent bar), `toggle`, `pick`, `card` (row with icon well), `code_box`, `tip` (hover tooltip with title and body). `theme::section` now has the ember tick and etched line everywhere. Clarity rule (owner, 2026-11-25): every tool says what it is for in one line, labels its inputs with units or an example, has one obvious button, and empty states say what to do first. Every new control gets a `tip`. Links in wrapped text are not underlined (egui draws the underline into the next row at 1.5 line height); they underline on hover. Tests: `the_widgets_lay_out_without_overlapping_text`, e2e overlap tests at widths 420-1400.

## Look, 2026-11-17 (owner liked brushfactory.co's calm, clean feel; adapted, not copied)
- **Forge heat** (`theme::heat_lines(ui, rect, strength)`): ember isolines (marching squares over a drifting sine field) that climb
  slowly like warm air, brighter towards the bottom of the window. ONE field in window coordinates: every call reveals the same lines,
  so pieces meet seamlessly. Used at: home 0.9, stage 0.6, header 0.5, `top_bar` 0.4, `empty_state`/`loading` 1.0, crash card 0.8,
  dialogs/modals via `window_heat(ui)` 0.35. Cost: 0.53 ms for a full-HD field (measured once; that test no longer exists), mesh cached per rect per
  1/25 s tick (12-entry ring), ~25 fps repaint only while focused. Preferences → "Moving heat lines" (`prefs.no_heat`) turns all off.
- Kit additions 2026-11-17: `window_heat(ui)` (first line inside a Window/Modal), `loading(ui, rect, text)` (heat + spinner + one line),
  `brick_motif(painter, rect, col)` (scrap of running bond for headers/empty slots).
- **Floating cards**: `theme::card()` / `bar_card()` = INK1, 10 px radius, 3 px outer margin, hairline lit edge, soft shadow.
- Reference values from brushfactory: 1 px borders, 12 px radii, one filled CTA per view, short plain labels, generous spacing.

## Plan 2026-11-17 (wall agent): one forge, one product
Owner: "Remove the bricks, add that pattern, maybe add bricks in another form, keep the general vibe" and "the animated pattern in
more places". Written before coding; the sections below it describe what was built.

Status: built as planned (home.rs, hearth.rs trimmed, theme.rs kit, shell.rs chrome). Checked at 1280x720 and 1920x1080.

**Forge heat becomes one field behind the whole window.** `heat_lines` samples the field in window coordinates (grid snapped to the
window, fade measured against the window height, not the rect), so every place that shows it reveals the *same* drifting isolines:
header, stage, empty states and dialogs line up seamlessly. Callers only choose the strength. The mesh is cached per rect and per
1/25 s tick, so extra repaints (pointer moves at 144 Hz) reuse it; repaint is still asked at ~25 fps and only while focused; `prefs.no_heat`
turns every use off (now also on the home screen). Strengths: stage 0.6, home 0.9, empty states / loading 1.0, crash card 0.8,
header 0.5, dialog backdrops (`window_heat`) 0.35, module top bars 0.4.

**Home (no more brick chimney).** Backdrop = INK0 + heat at 0.9 (sparks stay, rarer, from the window's bottom edge; "Rising sparks"
pref). Left: Recent files as a floating card (`card()` look: INK1, 12 px radius, hairline lit edge, soft shadow), search on top.
Right: the launcher, a scrollable column:
- Header: a tiny running-bond brick motif (5 bricks, 1 px mortar) + "Your modules · N" in the display face, BONE2.
- One course per category of `suite::GROUPS` (label in small caps, BONE3, left column 96 px); categories without modules are skipped.
- Tiles are *fired bricks*, not cartoons: brick proportion (~3.3:1, 204 x 62 at 1x), INK2 face, 8 px radius, a lit 1 px top edge and a
  dark 1 px bottom edge (bevel), soft shadow; inside, a recessed square well (INK0) holding the module mark in its glaze colour, then
  name (BONE, medium 14) and tagline (BONE3, 12). Courses are laid in **running bond**: every other course is set half a tile in,
  and the 8 px gaps between tiles read as recessed mortar over the heat.
- Hover: face lifts to INK3, 1 px ember edge, pointer cursor; press: darker. Search dims non-matches. Right-click menu, tooltip unchanged.
- Last tile: an empty recessed slot (INK0, hairline) "+ Add module"; opens the Add window (only modules compiled in or downloadable,
  grouped by category, one ember Add/Download per row).
- Below 880 px wide the Recent card hides (as before); 2..6 tiles per course depending on width.

**Chrome consistency.** Header (forge bar) gets the faint heat; dialogs (About, Preferences, Help, Add a module, palette) use
`window_heat`; About gets the kiln mark + wordmark heading; window titles in sentence case. New kit: `theme::window_heat(ui)`,
`theme::loading(ui, rect, text)` (heat + spinner + one line, for loading/progress screens), `theme::brick_motif(painter, rect)`.
- Scrolling (2026-11-17): themed scrollbars in theme::apply (10 px, warm handle); theme::scrollbar for painted views (arrows + track + ember handle; Rig dope sheet time + rows, zoom −/+/Fit), theme::scroll_list for layer/bone lists (always-visible bar + ⤒▲▼⤓ buttons; Rig layers + bones, Tiles layers); Pixel timeline bars always visible.
