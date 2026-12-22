# Audit: shortcuts, help, and why duplication keeps happening

Scope: points 11 and 13 of the user's list. FractalStella/kiln, branch `release` (fetched 2026-12-21). Audit only, no plan, no code changed.
Builds on `ui-solidity/csp.md` and `ui-solidity/ps-and-others.md`. Paths are relative to the repo root.

## 1. Shortcut systems today: there are three, plus ad-hoc keys

### A. The generic system (built, used by one module)
- `src/ui/actions.rs`: `Action` (id, label, default keys, mouse gesture, in_palette, repeats). Tooltip and key matching built in.
- `src/ui/keymap.rs`: the user's choices, saved Kiln-wide in `shortcuts.json` by tab id + action id; `RESERVED` list (Ctrl+Z/Y/S/O/C/X/V/K/W/N/comma, Ctrl+Shift+M/D/P, F1, Esc) that no action may take.
- `src/ui/shortcuts_window.rs`: the rebinding editor (click, press keys, refuses reserved keys, per-row reset, per-tab reset).
- `src/modules/mod.rs:437`: `run_pressed_actions` runs a tab's actions when keys are pressed; `Tab::actions()` at line 637.
- Shell side: F1 window and command palette read `Tab::actions()`.
- **Only Paint implements `Tab::actions`** (`src/modules/paint/tabs/paint.rs:690`, `paint/actions.rs`). No other tab does. Paint also has a second keys path, `paint/pinned.rs` (user pins a key to a tool/brush), which calls `keymap::from_text/to_text/label` directly.
- Where the editor opens: Paint's More menu > Keyboard shortcuts. Nowhere else; Settings has no shortcuts page.

### B. Forge's own system (parallel, not connected)
- `src/modules/forge/tabs/forge/core/keymap.rs`: its own table `COMMANDS` (38 entries: id, label, default text), its own `Combo` parser (`parse`), its own `describe` and `pressed`. Duplicates `ui::keymap` (text<->keys, matching, formatting).
- Choices live in Forge's own settings (`settings.keys`, keyed `cmd:<id>`), not in `shortcuts.json`. Not shared with Paint's file.
- Rebinding UI: "Stage settings" window > "Keys" tab (`core/settings.rs` ~l.195-235, its own capture loop, its own `Window::new`). Different look and flow from `shortcuts_window.rs`.
- No reserved-key check: Forge's defaults include Ctrl+O ("Show the Library"; `RESERVED` says Ctrl+O is Open everywhere), Ctrl+N, Ctrl+W, Ctrl+Comma, Ctrl+A (add node, the design table says Select all), Ctrl+D (duplicate). A user can bind anything, including keys the shell owns.
- Command palette entries come from the OLD `Tab::commands` (`stage/stage_cmds.rs`), which prints the binding into the label string ("label   Ctrl+S").
- Tooltips: `core/main_screen.rs:58` formats the key with `keymap::binding(...)` by hand, not through `Action::tooltip`.
- Stage-tool keys (Q W E R T etc.) are separate again (`settings::ACTIONS`, captured with `key.name()` only, no modifiers).

### C. Hard-coded keys in every other module
- 92 files under `src/modules` match `Key::…`. Files with most `key_pressed(` / `consume_key(` calls: board 15, audio/studio 15, present 13, model/pose 13, cut 12, vector 11, model/rooms 11, forge/core/panels 9, story/dialogue canvas 8, pixel 8, photo 8, database 8, rig2d 7, scribe 6, code 6.
- None of these can be rebound, none appear in a generated list, and none are checked against `RESERVED` (an unreserved clash is only found by hand).
- Shared 3D keys (`src/gfx/scene3d/model_keys.rs`, `viewport.rs`, `animate/extras.rs`) are also fixed, and used by several modules.
- Fonts, Brushes, Ref, Rig, Story and the other kept modules: no `actions`, so no editor.

### Help / F1 / menus
1. **Shell F1 window** (`src/app/shell/windows.rs:12`, `help_window`): a long scroll of `ui.monospace` strings with hard-typed key lists ("Ctrl+K - ... Ctrl+N - ..."), then per open tab: title, blurb, and either the generated action grid (Paint only) or the tab's free-text `help()` string (OLD; ~40 tabs implement it, e.g. forge.rs:656 is one sentence). Its top block hard-codes keys that `RESERVED` also holds, so the two lists can drift. Uses egui's `ui.strong/monospace/separator`.
2. **Forge "Stage help"** (`forge/core/help.rs`, 126 lines, own `Window::new`): "Controls" tab (mouse lines by nav style plus keys) and a "Nodes" tab listing every node with a line each. Opened by the Forge `help` command (`stage_cmds.rs:143`) and `docking.rs:790`. This is the "big unreadable list" of point 10. Its key list is built from Forge's `COMMANDS`, not the shell's, so F1 and Stage help show two different truths in the same module.
3. **Editor preferences** (`forge/inspect/editor_prefs.rs`) has a third place for keys: a searchable "shortcuts keys keyboard navigation" section and a "Reference ... F1" button.
4. **Menus**: shell tab strip (`app/shell/tab_strip.rs:66, 878`: "Shortcuts and tips (F1)", "Help  F1"), Forge menubar (`core/menubar.rs`), Paint More menu. Three different homes for "help" and two for "keyboard".
5. F1 is claimed twice: reserved for the shell help, and the Forge ships its own help window.

### Gap table
| Need (point 11) | State |
|---|---|
| One list of actions per module | Paint only (Forge has a private list; the rest hard-coded) |
| User rebinding | Paint (global file), Forge (own file, own UI). Others none |
| One editor window | `ui/shortcuts_window.rs`; Forge ignores it |
| One help window | `app/shell/windows.rs`; Forge adds its own; most tabs show raw text |
| Reserved/global keys enforced | Only inside the generic editor; not for Forge or hard-coded keys |
| Tooltips from the same source | Paint yes; Forge manual; rest typed |
| Command palette | Paint via actions; Forge via OLD `commands` (24 impls of `fn commands` in the tree) |

## 2. Why duplicates keep appearing

### What the rules say today
- **CLAUDE.md**: "Before building anything, check whether Kiln already has it. Never duplicate." Also: controls only from `theme::kit`; module notes before editing a module; "Keep context small... read only the lines you need".
- **docs/coding.md**: "Reuse before writing: search for an existing helper first; shared code goes in a shared engine, never copied into a module." No definition of search, no place to look.
- **docs/architecture.md**: "merge whatever does the same job into one shared piece; the merge list is below" and "UI widgets live in `src/ui/theme/` and `src/ui/forge_ui.rs`: use them, never build a new one for the same thing." Two widget homes are named, so the rule itself endorses two systems.
- **docs/design.md**: has a Shortcuts section that says "There is no single shortcut table for all of Kiln: each module maps its keys like the standard apps of its field" and "A module *may* list its keys as Actions". It also has "Two scopes": inside a module "the field's standard wins". Together these are an explicit licence to have module-specific key code, popups and layouts. Rules about look (colour, text size, spacing) are strong; rules about *behaviour reuse* are one sentence.
- **Reviewers**:
  - `code-reviewer.md` lists duplication as one clause among five in focus item 3 ("duplication of something Kiln already has"), says "do not add rules of your own" and "open only the lines you need... never read whole large files". It has no list of the shared systems, so it can only flag a duplicate it already happens to know. Its controls check is limited to egui widget names.
  - `design-reviewer.md` judges colours, text amount, coherence "with existing screens of the same module and its neighbours", and design.md infractions. It checks looks in screenshots, not whether a behaviour (tabs, menus, key rebinding, docking) is a second implementation. It reads only "the changed screens", so a module that never changes is never compared with Paint.
  - Both are told not to add rules, so a gap in the written rules is a gap in review.

### Why they fail (mechanisms seen in the repo)
1. **The existing system is not discoverable.** `Action`/`keymap` are described in design.md and refactor.md, but the Forge keymap was written next to it with the same names (`keymap.rs`, `COMMANDS`, `binding`, `parse`). Nothing lists "systems that exist" in one place (no index of shared pieces by job: tabs, menus, popups, shortcuts, help, colour pickers). `docs/modules/` has notes for only three modules (Brushes, Home, Paint), so CLAUDE.md's "check docs/modules/<Name>.md" gives nothing for Forge or the rest.
2. **"Reuse" is a sentence, not a check.** Tests ratchet looks: `every_control_comes_from_the_kit`, `hand_drawn_controls_are_named` (UNNAMED_ALLOWED, 193 at start), `every_colour_is_a_role`, `written_layout_sizes_only_go_down` (baseline covers only `modules/paint`), contrast, overflow. No test says "a second key parser", "a second tab strip", "a second help window", "a second Window::new for the same job" is a failure.
3. **Ratchets are scoped to Paint.** `literal_baseline.txt` has one entry (paint); the layout rules test (`panel_check::paint_layout_rules`) is Paint's; design.md says "other modules join when they move onto the dock frame". New code elsewhere is unmeasured by construction.
4. **Two widget homes, and the second grows.** `ui/forge_ui.rs` (751 lines: chips, slabs, wells, bevels; its header says "bevels, recessed wells, no flat cards" which the design.md says to avoid) next to `ui/theme/` and `theme::kit`. The kit test covers only egui builders, not these. Tab-like things in the tree: `theme::tab_bar` (glyphs.rs:273), `forge_ui::tab_chip_icon`, `theme::segmented` / `segmented_str`, `dock` tabs, plus Forge's own `docking.rs`. Menus: `kit::menu_button`, `theme::sub_menu`, `more_menu`, `icon_menu`, `menu_text`, `icon_menu_text`, `settings_menu`, `fit_menu`.
5. **Windows as the default container.** 41 `Window::new` in Forge alone (9 Code, 8 scene3d, 7 Rig, 7 shell, 5 Git). Each is hand-built, with its own width, title, tabs and close rule. design.md says "a module, a tool panel, a list to work in or a document is never a popup" but no check counts or lists them.
6. **Module scope exception swallows the rule.** "Inside a module the field's standard wins" is applied to *implementation* (key parsing, window frames) as well as *habits* (which key does what). The exception should apply to defaults, not code.
7. **Migration is "at each tab's rework".** refactor.md moves `help`/`commands`/`run_command`/key handling into actions "at each tab's rework". Nothing blocks new OLD-style code, and the OLD methods still exist (about 40 `help()` impls, 24 `commands`), so new tabs copy the nearest example, which is the old one.
8. **Context-saving rules push against searching.** "Read only the lines you need", "keep replies short", and a worker/reviewer brief of one batch of cards mean the agent rarely scans the tree for an equivalent before writing. QA-card workers get a card, not an inventory of shared pieces.
9. **Review comes last and finds only what it knows.** Reviewers run after the code is written and CI is green; a duplicate that compiles, is formatted and uses kit controls passes both.

## 3. Rules, checks and tests that would make reuse the default (candidates, not a plan)

### Written rules
- R1. A "Shared pieces" index, one table in docs/architecture.md: job (tabs, menus, popup/window frame, dock, key editor, help, command palette, colour picker, toast, empty state, list/tree, search field...) -> the one file/function, and "do not add another". CLAUDE.md points to it first. Each module note links to it.
- R2. Rule in CLAUDE.md and both reviewers: a change that adds a new *kind* of thing (container, tab strip, menu, key handling, picker) must name the existing one it checked and why it cannot be improved; "improve in place" is the default, and the improvement lands in the shared piece, then the module uses it.
- R3. Rewrite the "Two scopes" and Shortcuts text: the field's standard decides *defaults and habits* (which key, which tool rail), never a separate implementation. The code for rebinding, help, docks, tabs, menus and popups is global.
- R4. Say that `forge_ui.rs` is to be merged into the kit and that no widget is added to it; add to the kit instead.
- R5. Retire OLD APIs: no new `help()`, `commands()` or hand-read keys; new tabs implement `actions` from day one.
- R6. Reviewers: add an explicit "reuse" section to both agents (list from R1; grep for the job words: `Window::new`, `Key::`, `fn .*tab`, `menu`, `ComboBox`), and instruct design-reviewer to compare the behaviour to Paint's, not only the screenshot.
- R7. Agent briefs (qa-card-worker, architect): require the "existing piece checked" line from R2 in the PR body.

### Checks and tests (ratchets, same style as `UNNAMED_ALLOWED`)
- T1. Key code: count files that read `Key::` / `key_pressed` / `consume_key` / `egui::Event::Key` outside `ui/keymap`, `ui/actions` and an allow-list; may only go down. Fail if two files define a text-to-keys parser (`fn parse`/`from_text` with `"Ctrl"`).
- T2. Every tab with keys must implement `actions`; list of tabs that do not may only shrink. Also a test that every `Action` default avoids `RESERVED`, and no two actions of one tab share keys (Forge's `COMMANDS` would currently fail on Ctrl+O, Ctrl+N, Ctrl+W, Ctrl+Comma).
- T3. `shortcuts.json` is the only store: a test that no settings struct has a `keys` map.
- T4. `Window::new` / `egui::Window` budget per folder (like `UNNAMED_ALLOWED`); new floating things use one `theme::window` frame (to build), whose test can check title, close, width token and tab strip.
- T5. Tab-strip count: only one function may draw a tab row; a grep test lists the allowed definitions and fails on a new `fn *tab*` that draws.
- T6. Menu/popup count: same pattern for `menu_button`, `ComboBox`, `popup_below_widget`, `sub_menu` and friends: all through one kit entry point.
- T7. Help: a test that the F1 window source contains no literal key strings (it should come from `RESERVED` + actions), and that no tab returns non-empty `help()` once its `actions` exist.
- T8. Extend the existing ratchets (literal sizes, layout rules, colour roles, contrast) from "paint" to every kept module in `literal_baseline.txt`, with the current count as baseline.
- T9. A "duplicate function body" scan in CI (e.g. a hashed token window over `src/`, reporting near-identical blocks above N lines across different files; fail on growth). Needs approval if it adds a dependency.
- T10. A CI job on PRs: list of new `pub fn` / `fn` names in the diff whose name or doc matches a word in the R1 table, shown to the reviewer agents as input.

### Things not checked
- Not run: any build or test. Counts are from `grep` on the branch, so they are indicative (e.g. `Key::` files include non-shortcut uses).
- Did not open every hard-coded module to list its keys one by one.
- `ui/shortcuts_window.rs` and `keymap.rs` internals not audited for bugs.
- The wider UI-solidity/colour/icon findings (points 1-10, 12) are other threads' scope.
