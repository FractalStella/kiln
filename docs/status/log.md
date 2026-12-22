2026-12-13 QA-0163/0158/0156 Paint: free transform box with handles (Ctrl+T), imported layers open it; shortcut recorder tested for Ctrl/Alt/Shift, cause of 0156 not found
- 2026-12-13 Paint gap review fixes 1 to 6 (release, branch claude/project-thread-aqrmwi): compiled, not run.
- 2026-12-13 Paint gap review fix 7 (duplicate controls removed, as Fractal picked): compiled, not run.
2026-12-13 Paint gap items 8-13 and 16: percent sliders (opacity, density), Text size bar slider, layer rename by double-click, brush row accent bar, fading status and composite readout, per-tool cursors, Docks glyphs (paint added, layers2 to layers), Resize smooth/nearest/crop with 3x3 anchor [compile only]
2026-12-13 QA-0146 Paint: realistic presets Oil brush, Acrylic brush, Gouache (Paint group), Watercolour, Blender, Palette knife (Wet group) in gfx/brush/kiln.rs WET table; paint-carrying ones mix as Pigment; compiled, mixing test extended, not on screen
2026-12-13 Wet brush Carry paint: reservoir keeps the bristles covered, empties slower (factor e per 25 widths), gentler drag when loaded (gfx/brush/wet.rs), two new tests; not seen on screen.
2026-12-13 QA-0171, QA-0200, QA-0173 Paint Colour dock: HSV and RGB bars (typed values), harmony row (Pair, Near, Triad, Split) and recent colours in a scrolling strip; Navigator card (whole picture, visible part outlined, drag to pan, zoom, Fit, Flip view) from the Docks menu; compiled only
2026-12-13 QA-0199 marching ants: animated dashes and 2 px base line in Paint selection (input.rs); compiles. QA-0210 not reproduced, see untested.md. Branch claude/project-thread-0osnpj.
2026-12-13 QA-0210 dock bar pulled inside the dock edge, clear of scrollbars (paint.rs); compiles, not screenshotted.
2026-12-15 Home No project icon: folder icon in the project menu (src/project/workspace.rs), rustfmt fix d2730bc3. Compile not run per owner. Branch claude/home-no-project-icon, draft PR #134.
2026-12-17 Hold to snap hidden: no toolbar switch; HOLD_SNAP_ON = false in paint.rs gates strokes.rs hold_snap; code kept. Branch claude/project-thread-wfqff6.
2026-12-18 Paint: one tool table (tools.rs SPECS) replaces TOOLS, TOOL_GROUPS and ~30 written tool lists; Hidden/HIDDEN replaces HOLD_SNAP_ON and the Text tool early return (card 221).
2026-12-18 Paint: guides and drawing rulers undo as Step::Aid (aids.rs); Step::Select and sel_apply folded into it (card 231).
2026-12-18 Paint: selection undo recorded explicitly (sel_edit) instead of the frame tracker; AidCheck flags unrecorded aid changes in debug builds (card 231 part 2).
2026-12-18 Paint: LayerKind (icon, colour, name) and Stack::why_not(Edit) give one place for a layer's kind and its refusals; the kind badge is a 12 px theme::corner_badge with a sized glyph, no longer clipped (card 228).
2026-12-18 Paint: ruler layers (LayerKind::Rulers) hold the drawing rulers and the symmetry; the eye turns them on and off, undo through layer steps, old per-canvas rulers load into one ruler layer (card 229).
2026-12-18 Paint: Smudge, Blur, Spray, Dither, Clone stamp and Healing brush are pinned brushes instead of column tools, pinned once with their old keys; old saved tools load as Brush (card 225).
2026-12-18 Paint: drag tools in the column to reorder them, Shift+drag moves a whole group; the order is kept app-wide in its own file (card 226).
2026-12-18 Paint: Quick access dock: named sets of tools, brushes, colours and actions; drag brush tiles and tool buttons in, + adds the tool, brush or colour in use or any action, right-click a tool or pinned brush to add it (card 227).
2026-12-18 Paint: View > Artboards (was Board), Rotate view works with several canvases (the board turns as one sheet) and leaves no black box, Space pans with the Rotate tool, hold H springs back, a hovering pen shows the full-size outline, zoom pill has a reset-rotation button, module menu button is named after its module (cards 248-253, 255).
2026-12-20 Feature usage: ui::usage counts clicks (egui Clicked events) and action keys per module after a first-start yes, saved to usage.json in Kiln's data folder; File > Feature usage dashboard (used, shown but never used, Export, Add tester files); compiled only
2026-12-21 Feature usage: shown controls read from egui's accessibility tree (every control, no per-widget hooks), value changes counted, all hooks in ui/usage.rs; compiled only
2026-12-21 theme::kit: Kiln's own controls mirror egui's (one finish hook), every call site moved, CLAUDE.md rule, kit tests, code-reviewer check; compiled only
2026-12-21 theme::kit: first 41 hand-drawn controls named (kit::hand_drawn / kit::name), 152 left in UNNAMED_ALLOWED; compiled only
2026-12-21 theme::kit: 179 of 193 hand-drawn controls named, 14 left (tasks.md); compiled only
2026-12-21 Control names overlay (palette, Preferences > Debug in test builds) and Preferences > Feature usage switch; compiled only
2026-12-21 Feature usage review fixes: no Ctrl+Shift+L (clashed with Forge unlock and Scribe align left), names overlay betas only, one counting switch (Preferences), calmer dashboard, question says names are in exports; compiled only
2026-12-21 Feature usage keeps only Kiln's own wording (build/labels.rs lists src literals); user-named controls count as "<kind> (your names)" or under ui::usage::as_one groups (Layer/Project/Folder rows marked); compiled only
2026-12-18 Forge inspector: keep the layout still while a value is edited, rebuilt on release for PR 129 (the Paint redesign work is left out; it is already on release through later Paint PRs).
2026-12-21 Tests: Windows test runs that crash with an access violation now print the test, the faulting DLL and a backtrace in the job log, to find the intermittent crash.
2026-12-21 Tests: the Windows unit-test crash is WARP (DirectX's software renderer on CI) racing when several GPU tests run at once; on Windows GPU tests now take turns.
2026-12-21 Team: when signed in to GitHub the top bar shows "@login" as a label, "Add me from GitHub" (until you are marked) and "Change GitHub account" (sign-in window only); empty state says "Add me from GitHub"; Projects Sign out bumps github_login::generation so the Team tab notices.
