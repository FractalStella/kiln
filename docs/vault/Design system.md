# Design system

## Identity (owner's rules, do not break)
Warm kiln/forge: soot + cream surfaces, ember-orange accent, red brick and cabin wood on the Kiln tab. Rejected: grey restyle, brown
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

## UI kit (`src/theme.rs`, bottom)
`primary_button(ui, glyph, text, tip)`, `quiet_button`, `segmented(ui, &mut v, &[(v, label, tip)])`, `more_menu(ui, tip, |ui| ..)`,
`section(ui, title)`, `top_bar(ui, id, left, right)` (right side is right-to-left: add the primary button first). Older:
`tool_button` (30x28 icon + rich tooltip), `icon_text_button`, `card()/bar_card()`, `fixed_panel`, `empty_state`, `glyph(painter, id, ..)`
(icon ids: grep `"[a-z]+" =>` in theme.rs), `drag_value`, `slider`.

## Look, 2026-11-17 (owner liked brushfactory.co's calm, clean feel; adapted, not copied)
- **Forge heat** (`theme::heat_lines(ui, rect, strength)`): ember isolines (marching squares over a drifting sine field) that climb
  slowly like warm air, brighter towards the bottom. Shell draws it on the stage at 0.45 behind every workspace; `theme::empty_state`
  draws it at 1.0 (use it in big empty canvases). ~25 fps repaint only while focused. Preferences → "Moving heat lines" (`prefs.no_heat`).
- **Floating cards**: `theme::card()` / `bar_card()` = INK1, 10 px radius, 3 px outer margin, hairline lit edge, soft shadow.
- Reference values from brushfactory: 1 px borders, 12 px radii, one filled CTA per view, short plain labels, generous spacing.
