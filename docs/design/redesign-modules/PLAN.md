# Redesign implementation plan (Fractal approved the mockups 2026-12-14)
Source of truth for the look: docs/design.md "Redesign system". Mockups: this folder (M-*.png, M-Home, M-Shell, M-Adaptive, M-States, M-Access) and ../paint-ui/redesign/*.png. REVIEW.md lists known mockup faults (Model Environment rows, Brushes popover, Forge-Code completion). Generators (m_*.py, run.py) draw the boards; regenerate PNGs with /tmp/pm layout described in REVIEW.md.
Rules for every step: one branch per step, draft PR to release, code-reviewer and design-reviewer before merge, tools/check.sh only until the test split (PR #18) lands, status files updated, nothing hard-coded: sizes and colours are tokens. Features must not be lost: each module step ends with the parity list below ticked.
Ember cards: the 15 Paint UI cards (0177 0181 0182 0185 0186 0189 0191 0195 0202 0212 0214 0215 0216 0218 0219) are mapped in ../paint-ui/redesign/README.md. Cards for other modules are mapped when each step starts: read docs/ember-cards.md, fetch the open cards read-only for that module, list them in the PR.

## Order at a glance (build order; tag = effort and risk)
- 0 Prep and decisions: Easy
- 1 Tokens and shared panel frame: Hard (touches every screen)
- 2 Background, pattern and solid-area exclusions: Hard
- 3 Shell, Home and top bar: Medium
- 4 Adaptive layout engine and saved workspaces: Hard
- 5 States and accessibility kit: Medium
- 6 Paint, in five PRs: Hard
- 7 Settings: Easy
- 8 Fonts: Easy
- 9 Brushes: Medium
- 10 Ref: Medium
- 11 Rig: Medium
- 12 Model: Hard (shares code with Level)
- 13 Level: Medium (do with 12)
- 14 Story: Medium
- 15 Board: Medium
- 16 Notes: Easy
- 17 Team: Easy
- 18 Git Tracker: Medium
- 19 Forge: Hard
By tag: Easy 0, 7, 8, 16, 17. Medium 3, 5, 9, 10, 11, 13, 14, 15, 18. Hard 1, 2, 4, 6, 12, 19.

## Step 0: decisions and prep (small PR) [Easy]
- Merge or rebase onto release (live work is on the release branch, not master); settle PR #18 first or compile-only.
- Files: docs/status/tasks.md, questions.md. Risk: branch drift. Test: none.

## Step 1: tokens and the shared panel frame (the base of everything) [Hard]
- New chrome colour roles and size tokens (header 28, row 30, control 22, icon 16, tool button 32, inset 8, gaps 4/8/12) in src/ui/theme.rs and src/ui/theme/; replace SURFACE_RAISED, BORDER outlines and surface roles; keep group, state, axis colours. Update docs/design.md Colours (marked superseded).
- One panel frame drawn by the dock host (PanelSpec: tabs, menu, fold, control rows, body rows, footer) in the shared dock code; docks split by dark gaps; remove dock arrows, panel bodies fill their frame, move by dragging the tab. Find today's dock host first (tools/s.sh "dock"). Put it in the shared module, never per module.
- Buttons: theme::btn keeps adding icon and colour; ibtn-style icon buttons always carry a tooltip. Control states: rest, hover, pressed, key focus, off; tooltip after 500 ms.
- Cards: 0214, 0215. Risk: every screen changes at once, so land behind the token swap with screenshots (`screenshot_every_module` test) before and after. Test: unit tests for token values and panel layout maths in tests/unit/ui.

## Step 2: backdrop, pattern and exclusions [Hard]
- src/app/wallpaper.rs, src/app/backdrop.rs, src/app/shell.rs: draw the picture and heat lines behind see-through chrome, under a tint set by Strength; extend wallpaper::exclude into a shared "solid area" API used by the panel frame (colour wheel and sliders, swatches, canvases, viewports, previews, thumbnails, text fields, code). Keep all Look controls.
- Cards: 0216 (colour wheel see-through). Risk: draw order change (overlay is now over the window at alpha); performance of the pattern. Test: unit test that registered solid rects are skipped; screenshot of the colour wheel with a busy picture.

## Step 3: shell, Home and top bar [Medium]
- src/app/shell/home_screen.rs, src/app/home/*, tab_strip.rs, menus.rs, projects_ui.rs, pinned_version.rs: restyle Home per M-Home (compact, no scroll, kept modules only, no templates, no switcher, thumbnails), top bar per M-Shell (username, Search Ctrl K, Settings, Help, version), File menu, save dialog, updater toast. Hidden modules are removed from Home, Search and menus, not from the code.
- Risk: Arrange modules and pinning must keep working; module hiding is another thread's work (coordinate). Test: Home layout fits 1366x768 without a scrollbar (screenshot test).

## Step 4: adaptive layout engine [Hard]
- Shared dock host: wide (>=1600) two docks, laptop (1200 to 1600) one right dock plus icon strip, narrow (<1200) icon strip with floating pinned cards, Tab hides panels; work area never under 60% width. Tool bar per tool pattern (badge, values, switches, Cancel/Apply). Saved workspaces (0202) in the module bar.
- Cards: 0202. Risk: egui layout jitter on resize; use hysteresis. Test: unit tests for the breakpoint function.

## Step 5: states and accessibility (shared pieces) [Medium]
- Empty, loading, error, offline, missing-file widgets in the kit (src/ui); focus ring; UI scale 90 to 150%; contrast check of every text role (selected row must pass AA). Replace per-module copies.
- Risk: scale touches every pixel size, so do it after tokens. Test: contrast ratio unit test over the palette.

## Step 6: Paint (first module, proves the system) [Hard]
- src/modules/paint (+ src/ui/canvas2d): tool column grouped with flyouts and group colours, tool bar per tool, own cursors, Layers/History tabs, Game preview panel, selection bar, rulers and guides, live adjustments, brush library, rotate handles, Alt+right drag size. Split paint.rs (F10) as part of this, after Paint and Brushes (F21) merge.
- Cards: 0177 0181 0182 0185 0186 0189 0191 0195 0202 0212 0214 0215 0216 0218 0219. Risk: biggest module; split into PRs: (a) frame and tool column, (b) tool bars and cursors, (c) layers, history, selection bar, (d) guides and adjustments, (e) brush library.

## Steps 7 to 19: one PR per module (order: easy and shared first)
Each PR: restyle onto the shared frame, place the dropped features from the parity list, update docs/modules/<Name>.md, screenshot test. Parity list = features the mockups add back; tick each.
7. Settings [Easy] (src/modules/settings): Look page rows, Storage, Preview, Tools; "Where the picture never shows". Parity: heat lines, pattern strength and motion, sparks, per-module background, random pool, adult toggle, strength, reset.
8. Fonts [Easy] (src/modules/fonts): glyph grid, glyph detail, Font info (spacing, guide heights), Ligatures, Print and scan, Accent builder.
9. Brushes [Medium] (src/modules/brushes): set list, sections, pressure curve, per-app previews and export popover (anchor below Export), Changed filter.
10. Ref [Medium] (src/modules/refboard): canvas, Items, Palette (Picked colours, hold I), right-click menu (flip, turn, grey, lock, opacity, front/back), key hints.
11. Rig [Medium] (src/modules/rig): layers and bone Groups, timeline with onion skin, constraints, export popover; keys coloured by group, orange only for the selected key and playhead.
12. Model [Hard] (src/modules/model, shares code with Level): outliner, properties, Env tab (sky, sun, ambient, fog, ground, Export .tres), shapes strip, modifier stack, bake, terrain, rooms, tool options, coach hints. Risk: Model and Level share code, so do both in one PR or Level right after.
13. Level [Medium] (src/modules/level): Perspective, Top, Side, Front views framed to content, Checker, Env tab, world presets and camera in the top bar.
14. Story [Medium] (src/modules/story): node canvas, Variables and Functions (custom functions), choice wires, script text sync, game files and JSON export.
15. Board [Medium] (src/modules/board): columns, cards, calendar, archive, roadmap, live file menu, bulk edit bar.
16. Notes [Easy] (src/modules/notes): editor, preview, links and backlinks, graph, import folder, export files, delete.
17. Team [Easy] (src/modules/team): people, task cards matching Board states, free days, contacts.
18. Git [Medium] Tracker (src/modules/git): changes (staged and unstaged), history, branches, tags, merge, stash, conflict strip, push (the one filled button).
19. Forge [Hard] (src/modules/forge, src/lang/ide): scene tree, stage, inspector, files, output, code editor with completion and hints; follow the Forge habit and identity tests in docs/design.md.
Run steps 7 to 19 in any order after step 6, but 12 and 13 together. Hide-the-others work is a separate thread.

## Open points before building
- Re-view the mockups the builders did not re-check (Shell, States, Access, Level) and fix the Model Environment clipping.
- Confirm default ember use for Forge tile and the group colour change (Art pink, Team teal) against docs/design.md GROUP roles.
- New dependencies: none planned. Any change to CLAUDE.md needs Fractal's approval.
