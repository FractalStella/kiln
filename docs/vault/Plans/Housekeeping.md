---
tags: [plan, audit, housekeeping]
---
# Housekeeping audit (2026-11-30)

Goal: make Kiln easy for other people and agents to work on. **No feature may be lost.**

Read-only audit: no code was edited, nothing was built or run. The tree was being edited during the audit, so **find things by symbol name, not line number**. Lines are very long, so sizes are also given in KB.

## Summary

| Area | Finding | Size | Risk |
|---|---|---|---|
| Disk | `.claude/worktrees` = 201 GB (du), `target/` = 107 GB, `dist/` = 805 MB | ~200 GB+ | low, owner OK needed |
| Dead symbols | ~65 items nobody calls (+ some test-only) | ~420 lines, ~31 KB | low |
| Old Engine start page | only reachable under `cargo test` | ~240 lines, ~18 KB | medium |
| Hidden dead code | `#![allow(dead_code)]` in `lib.rs` silences the compiler | unknown | none to look |
| Warnings | 354 in `target/test-logs/build.log` (266 deprecations) | ~88 non-deprecation | low |
| Real bugs | trash never purged, C# rename not wired, colour-parse panic, Windows URL splitting, 39 NaN panics | | fix first |
| Duplicates | ~24 undo stores, ~14 slug rules, 10 "open URL", 28 folder walkers, more | ~500 easy lines, 1500+ with UI | low to high |
| Structure | `shell.rs` 198 KB, `tabs/engine` 2.3 MB, 3528 lines over 300 chars, no rustfmt | | main newcomer blocker |
| Docs | README is stale; no ARCHITECTURE or CONTRIBUTING | | none |
| Dependencies | none unused; 4 can be engine-only; unused-by-default `dylib` output (180 MB `.so`) | build time | low to medium |

**Before step 1:** `git status` shows 209 modified and 59 untracked files (last commit 0.29.2). Commit (owner's call) before any housekeeping, or nothing can be reviewed or reverted.

---

## 1. Dead code

Method: script over all `.rs` files in `src/` (tokeniser skips comments and strings, follows `cfg(test)`, skips trait-impl methods, counts serde attribute names and `{var}` captures). An item is dead when no live code names it. A second pass checked private functions inside their own module. `modules/*` crates only `#[path]` the same sources.

Limit: **methods with common names, struct fields and enum variants are not covered.** Step 10 (compiler) finds those.

### 1a. Delete (no callers at all)

| File (under `src/`) | Symbols |
|---|---|
| `tabs/engine/editor_prefs.rs` | old class-doc window: `class_window`, `goto_class`, `class_doc_ui`, `link_row`; `search_classes` (test only); then field `doc_class`. ~125 lines, 8.4 KB. F1 now opens the Reference window (`docs_ui.rs`) |
| `tabs/engine/traits_card.rs` | `SPECS`, `PLACE`, `LOOK`, `BEHAVE`, `is_plain`, then type `Spec` if unused (~30 lines, 4.2 KB). `graphics.rs` has its own live `LOOK` |
| `tabs/build/ops.rs` | `loop_cut_edge`, `loop_cut_sel`, `symmetrize_sel`, `make_face_from_verts` |
| `theme.rs` | `rail_button`, `ember_line` |
| `forge_ui.rs` | `filter_chip` |
| `texgen/ui.rs` | `create_block`, `fit_side` |
| `tabs/rig2d.rs`, `rig2d/*` | `pick_any`, `drive_ui::nearest_cell_of`, `timeline::ClipDrag`, `tools::_use` |
| `tabs/engine.rs` | `color_for` |
| `tabs/engine/*` | `panels::dir_menu`, `panels::kind_of`, `add_part::card`, `home::tag`, `game_view::draw_game_pane`, `graphics::preset_index`, `host::set_dual`, `icons::class_icon`, `ide_ui::project_error_count`, `presets_ed::form_label` |
| `tabs/office` | `present_model::scale_all`, `rich/layout::face_name` |
| `import/psd.rs` | locals `group_marks`, `group_recs` (kept alive by `let _ =`) |
| others | `ember/docs::alias`, `ember/warnings::shadowed_in_script_base`, `export::render_frames`, `home::show_add`, `lib::dev_env_os`, `screenfx/ui::names_map`, `build/emesh::mark_of`, `desk/board::is_done`, `studio/kit::draw_step`, `unity::ENGINES`, `shaders.rs::SHAPES` |

### 1b. Never called, but looks like a lost feature (decide: wire or delete)

| Symbol | What it means |
|---|---|
| `tabs/engine/history.rs` `purge_old_trash` | **Bug.** `.kiln/trash` is never emptied. The 14-day purge exists but nothing runs it. Wire it on project open |
| `tabs/engine/csharp_ui.rs` `cs_rename` | **C# rename has no entry point.** `csharp/server.rs` `rename` works and is tested; nothing in the app calls it. Wire it |

Check `docs/vault/Plans/Gaps.md` for each before deleting anything else that looks like a feature.

### 1c. Only tests call these (move under `#[cfg(test)]`, or delete with the test)

`csharp::can_edit` · `ember/names::pascal_members` · `gpu/procs::MAX_PRIMS` · `lsp_engine::without_engine` · `build/meshcut::warp_of` · `build/simulate::{run_bodies, run_cloth}` · `cut/render::ffmpeg_args` · `engine/console::collapse` · `engine/icons::{file_icon, parse_folder_colors, write_folder_colors}` · `engine/kinds::class_exists` · `engine/parts::{strip_nodes, dependencies, history_zip}` · `texgen/animenc::quantize` · `hearth::face` · `tabs/mod.rs` `AsAnyMut::as_any_mut_` (the whole supertrait only serves the test-only `Tab::as_any_mut`).

Before deleting one, check whether its test covers live behaviour (for example `run_cloth`). If so, keep it as a test helper.

### 1d. Old Engine start page (Forge)

`workspace::hosted()` always returns `true` outside tests (see Gotchas, "Patterns, examples, C#").
- Delete from `tabs/engine/start.rs`: `start_page` (~175 lines, 13 KB), `first_run`, `hidden_file`, `hidden_games`, `save_hidden`, `kind_of`, and `modified_secs` if then unused.
- **Keep** `Wizard`, `wizard_window`, `template_tile`, `open_game`, `refresh_git`, `project_kind` (used by `gate.rs`, `home.rs`).
- Delete `hosted()`, `HOSTED_IN_TEST`, and the false branches in `engine.rs`, `engine/gate.rs`, `engine/home.rs`, `engine/menubar.rs`.
- About 6 spots in `engine/e2e.rs` (e.g. `e2e_start_page_offers_2d_3d_empty`) and `engine/shots.rs` `start_first_run` must move to the gate page. Needs the engine tests to verify.

### 1e. Files, assets, scripts, docs

No unreachable `.rs` file was found.

| Item | Verdict |
|---|---|
| `./\` directory in the repo root | Junk made by a test: it holds `\/home9999999fractal/.../target/testhome/slot3/...` with monkey-typed names. Delete, then **fix the test**: a typed relative path creates folders in the repo (set the test's working directory to its sandbox) |
| `builds/` (4 empty `kiln-webreal-game-*`) | Delete; find the test that writes here; add to `.gitignore` |
| `tools/add_kit_docs.py` | One-off; its output is already in `assets/kit/*.gd`. Only `Gaps.md` mentions it. Delete if kit docs will not be regenerated |
| `tools/wallpaper_psd.py` | No reference anywhere; reads `/tmp/kiln_mascot`. Archive or delete |
| `tools/mascot_psd.py` + `assets/mascot/` (328 KB) | No code in `src/` loads the art or slot JSON. Looks like unfinished art. **Owner decides**; if kept, move to `design/mascot/` |
| `tools/roundtrip_compare.py` | Only mentioned in old handover/log docs. Manual tool: keep with a note or delete |
| `tests/input/*.json` (67) | No automated runner. Manual `KILN_INPUT` scripts tied to fixed window sizes; `build_*` predate the Model/Level split. Keep the 3 README examples, archive the rest once checked |
| `docs/designs/` (6.9 MB, in git) | Mock-ups. Move out of the repo or into `docs/archive/` |
| `docs/{HANDOFF,HANDOVER,HANDOVER_2026-11-27,HANDOVER_2026-11-27_B,AUDIT,UX_VISION}.md` | Historical. Move to `docs/archive/`; fix links in `Kiln.md` and `Now.md` |
| `docs/vault/Plans/` (28 notes) | Mostly finished plans. Keep live ones (Gaps, Aim*, Plan3D, Release, Workflow, this), archive the rest |

All `assets/kit`, `assets/modules`, `assets/backgrounds`, `assets/docs` content is wired in. Font licence files are unreferenced on purpose: **keep**.

### 1f. Disk (not in git)

- Worktrees: 23 under `.claude/worktrees`. Most of the size is each one's `target/` (e.g. `k-scribe/target` = 24 GB of 24 GB). `du` may overstate shared btrfs extents.
- 17 worktrees are on branches merged into master: `k-*` (8), `qa-friend-ux`, `feature-batch-7`, `agent-{a057, a4c68, a4e97, a6e2e, a7d77, af78b, afa6e}`.
- **6 are not merged:** `agent-af876` (branch `run-debug-export`), `agent-{a40b1, a5217, a6cfa, ab3f4, ac44f}`. Inspect before removing.
- Check each for uncommitted files first, then `git worktree remove`. Deleting only their `target/` folders is the safe first move.
- Also in `target/`: `debug` 36 G, `quick` 34 G, `release` 18 G, Windows 9.6 G, `cov` 5.5 G, `dyn` 3.3 G.

---

## 2. Duplicated logic

`docs/vault/Plans/DuplicateAudit.md` already merged geometry and image formats. Rule for every merge below: **file output and exported names must stay byte-identical** (add golden tests first).

Proposed homes: `src/util/` (no egui), `src/platform/` (OS), `src/ui/` (egui widgets), `src/test_support/`.

### 2a. Small and mechanical

| What | Copies | Single home and signature |
|---|---|---|
| Open URL / folder (`xdg-open`, `cmd start`, `explorer`) | `github_login.rs`, `tabs/jams.rs`, `tabs/projects.rs`, `engine/{panels, start, editor_prefs, store, project_menu}.rs`, `engine/web.rs` (2) | `platform/open.rs`: `open_url(&str) -> io::Result<()>`, `open_path(&Path) -> io::Result<()>`, `reveal_parent(&Path)`. Use `github_login`'s `&` escaping |
| Base64 | encode: `dialogue.rs` `b64`, `office/present_export.rs` `b64`, `desk/mind/draw.rs` `base64`. decode: `dialogue.rs` `unb64` = `music/webfmt.rs` `unb64` (identical); `build/import.rs` `b64` (strict, URL-safe) | `util/b64.rs`: `encode(&[u8]) -> String`, `decode_lossy(&str) -> Vec<u8>`, `decode(&str) -> Option<Vec<u8>>` |
| XML/HTML escape | `office/md`, `office/rich/{convert, docx}`, `office/present_export`, `desk/mind/draw`, `engine/web`, `vector/svg`, `uidesign/unity`, `brushes/bplist` | `util/text.rs`: `xml_text(&str)` (3 chars), `xml_attr(&str)` (adds quote). `po.rs` and `uidesign.rs` escapes are a different format: leave |
| CRC32 | `export.rs`, `office/present_export.rs` | `util/crc32.rs` |
| PNG encode | `export.rs` `png`, `build/glb.rs` `png`, `import/gltf_rig.rs`; `project.rs` `png` is the public one (different compression) | `util/png.rs`: `encode(w,h,&[u8],ColorType, Compression) -> Result<Vec<u8>>` |
| Block on a future | `lib.rs`, `screenfx/tests.rs`, `gpu/liq2.rs` | `gpu/block_on.rs` |
| Headless GPU test setup | 8 `egui_wgpu::RenderState {` literals: `tabs/mod.rs`, `tabs/build.rs`, `tabs/rig2d/sync.rs`, `shell.rs`, `shell/dogfood.rs` (+ screenshot helpers) | `test_support/gpu.rs`: `headless(format) -> (Gpu, RenderState)` |
| Folder walking | 28 local `walk` fns. `engine/ide_ui.rs` alone has 5 near-identical; also `panels`, `lean`, `web`, `refs`, `watch`, `budget`, `forge`, `host`, `parts`, `scene_ops`, `workspace`, `shell`, `library`, `notes`, `release` | `util/fs.rs`: `files(root, max_depth, skip: impl Fn(&Path)->bool) -> Vec<PathBuf>`. Keep each skip rule. Migrate the 5 in `ide_ui.rs` first |
| Home folder | ~13 reads of `HOME`/`USERPROFILE` (`workspace`, `home`, `shell`, `main`, `projects`, `projects/net`, `build/text3d`, `rig2d/text`, `rich/faces`, `engine/{export,start}`, `customize/storage`, `csharp`) | `platform/dirs.rs`: `home() -> PathBuf` |
| Time | unix-now written many times (`overview`, `jams`, `server`, `engine/parts` ...); calendar in `tabs/desk.rs` `civil` **and** a second hand-rolled one in `engine/store.rs` `fmt_time`; "ago" in `home.rs`, `projects/core.rs`, `engine/forge.rs` | `util/time.rs`: `now_secs()`, `civil(days)`, `ago(SystemTime)`. Wording differs: keep as a style argument |
| Byte sizes | `engine/budget`, `engine/lean`, `engine/engine_dl` (`mb`), `customize/storage` (`human`) | `util/text.rs`: `bytes(u64, SizeStyle)` |
| Colour | `[u8;3] -> Color32`: `jams`, `dialogue/canvas`, `desk/board`, `office/rich/layout`, `workspace`, `paint`. RGBA: `vector`, `office/present`, `mind/draw`, `uidesign`. `u32 -> [f32;3]`: `world.rs` = `build/model.rs`. to hex: `dialogue`, `mind/draw`, `rich/convert`, `rich/docx`, `present_export`, `vector/svg`. parse: `dialogue/canvas`, `dialogue/model`. lerp: `rig2d/meshui`, `engine/forge` | `ui/color.rs`: `rgb`, `rgba`, `from_u32`, `to_hex(c, upper, hash)`, `parse_hex(&str)->Option<[u8;4]>`, `mix(a,b,t)` |
| Maths | `lerp` (`particles`, `texmix`, `liquid2`, `meshtools`), smoothstep (`rig2d/bend`, `liquid2`, `paint/ops`) | `geom.rs` -> `util/math.rs`. **Do not merge** noise/hash/rng functions: changing them changes generated art |
| Slugs and file names | `export`, `build/glb` (+ wrapper in `library/export`), `dialogue/addon`, `dialogue/model::slug_s`, `music/export`, `sfx::slugify`, `screenfx`, `projects/release`, `texgen/ui`, `engine/parts`, `engine/web`, `font`, `fd/place`; names: `workspace::safe_name`, `shaders::safe_name`, `scripts::safe_stem`, `newgame::clean_name`, `brushes::file_stem`, `particles`, `soundfx`, `office/scribe` | `util/slug.rs`: `slug(&str, &Rule{lower, ascii_only, sep, keep, collapse, trim, fallback, max})`, one named `const Rule` per old behaviour. DuplicateAudit left these apart to avoid renaming exports: **golden tests for every old function first**. `engine_dl::safe_name` and `asset_lib::safe_relative` are path security checks: leave |

### 2b. Large shared systems (each module needs its own check)

| System | Copies | Home and signature |
|---|---|---|
| Undo | Own `undo`/`redo` stores: `animate`, `build`, `build/mpaint`, `cut`, `dialogue`, `font`, `music`, `paint/buf`, `paint/layers`, `patterns`, `photo`, `pixel`, `pose`, `rig2d`, `rooms`, `scenes`, `studio` (`History`), `texmix`, `uidesign`, `vector`, `wavedit`, `world`, `desk/mind`, `office/{database, present, rich/editor}`, `soundfx`. Plus the shell's `ShellUndo` (14 tabs use `shell_undo`) | `ui/history.rs`: `History<T: Clone+PartialEq>{observe(&T, settled), undo(&mut T)->bool, redo(&mut T)->bool, entries()}` with optional memory cap. Start with the plain `Vec<Doc>` ones (`uidesign`, `mind`, `database`, `present`, `vector`, `texmix`, `scenes`, `pose`). Leave pixel-delta stores (`paint/buf`, `mpaint`) |
| Canvas pan/zoom | `paint/canvas`, `pixel`, `patterns`, `vector`, `photo`, `tiles`, `refboard`, `particles`, `rig2d`, `dialogue/canvas`, `build/uv_editor`, `desk/mind`, `office/rich/editor`, `rooms/plan`, `engine/nav` | `ui/view2d.rs`: `View2d{pan, zoom}` with `to_screen`, `to_world`, `handle(&Response, &Rules)`, `fit(content, rect)`. Per-module zoom limits and buttons stay as `Rules` |
| Timeline / ruler / transport | `animate`, `rig2d/timeline`, `cut/panels`, `music/{arrange, roll}`, `pixel`, `studio`, `engine/{anim_panel, dope_sheet, menubar}` | `ui/timeline.rs`: first only `ruler()`, `TimeAxis{t2x,x2t,zoom}`, `transport()`. `sfx::ui::lane` already shows sharing works |
| Waveform | `foley`, `wavedit`, `studio/wave`, `music/arrange`, `library` | `ui/waveform.rs`: `peaks(&[f32], n)`, `draw(painter, rect, &peaks, style)` |
| Layer lists | `rig2d/lists`, `tiles`, `paint/layer_panel`, `pixel`, `photo`, `vector`, `build/cliptool`, `animate/extras` | `ui/rows.rs`: one row widget (eye, lock, name, rename, drag). Do not unify data models |
| Confirm dialogs | 28 `egui::Modal`, 84 `Window` sites; confirms in `library`, `music`, `studio`, `projects/commit`, `rig2d/lists`, `customize/storage` (2), `engine/scene_ops` | `ui/confirm.rs`: `confirm(ctx, id, title, body, yes, danger) -> Option<bool>` |
| Saving files | 189 non-test `fs::write` calls in 96 files; atomic helper (`project::write_bytes_atomic`) used far less; separate `engine/presets_ed::write_safe` | `util/fs.rs`: `write_atomic`. **Audit each user-document write**; temp and generated files can stay. This is also a data-safety fix |
| Image to egui texture | 54 `ColorImage::from_rgba*`, 62 `load_texture` sites | `ui/texture.rs`: `upload(ctx, name, w, h, &rgba, filter)` |
| Per-tab boilerplate | 41 `save_entries` + 41 `load_entries`, mostly one JSON file | helper `json_entry(name, &doc)` / `from_entry(map, name)` |
| Texture checkerboards | `library/thumbs`, `tiles`, `engine/library_bar`, `shaders/preview`, `build.rs`, `build/uv_tools` | only the two on-screen painters are worth merging (`ui/checker.rs`) |

---

## 3. Broken or suspicious code

**2026-11-30: items 1-5 fixed** (compiles, no tests). Item 4 uses `src/open_target.rs`; the other "open folder" copies are not merged.

Confirmed by reading:

1. **Trash never purged** (`purge_old_trash`, see 1b).
2. **C# rename unreachable** (`cs_rename`, see 1b).
3. **Panic on story data:** `tabs/dialogue/canvas.rs` `hex_color` checks byte length 6 or 8, then slices `t[i..i+2]`. A 6-byte non-ASCII colour string (e.g. two `€`) panics. Used for character colours from the story file. Fix: require `t.is_ascii()`.
4. **Windows URL splitting:** `jams.rs`, `projects.rs`, `engine/editor_prefs.rs` pass raw URLs to `cmd /C start`. `engine_command` adds no quoting, and Rust only quotes arguments with spaces, so `&` splits the command. Jam and repo URLs come from user or remote data, so the rest can run as a command. `github_login.rs` already escapes it. Fix with the shared `open_url` (best: do not go through `cmd`). Not tested on Windows.
5. **NaN panics:** 39 non-test `partial_cmp(..).unwrap()` (`rig2d/keyops` 11, `rig2d/fx_tracks` 5, `rig.rs`, `rig/{drive,meshgen,scene}`, `music/compile` 3, `build/{emesh,render,picker,atlas,panels}`, `animate*`). Mesh and animation values come from imported files. Replace with `total_cmp` (mechanical).
6. **Stray directories from tests** (`./\`, `builds/`), see 1e.

Suspicious leftovers (from the warning log):

- `engine.rs` (top bar) and `engine/menubar.rs` still build ~10 unused values **every frame**, including clones of layouts and history.
- `can_undo`/`can_redo` are computed and unused in `rooms`, `pose`, `photo`, `texmix`, `vector`, `dialogue`, `engine`. `rooms.rs` also passes an **empty** right side to `top_bar`. Probably left from moving undo buttons to the shell. Check each has Undo reachable.
- `engine/forge.rs` computes `cols` and never uses it (layout now wraps).
- `engine/psettings.rs` `last`/`any`, `office/database.rs` `r,c`, `build/panels.rs` `engine`, `build/emesh.rs` (`o` never read), `engine/traits_card.rs` (`cat` overwritten).
- The log's unreachable `Key::Q if shift` arm in `build/viewport.rs` is **already fixed** in the current tree.
- Deprecations: 145 `egui::Id::new`, 61 `WidgetType`, 57 `Ui::id` / `show_inside` / other. Do **not** blindly swap `Id::new` for `Id::unique`: stable ids keep focus and saved panel state (see Gotchas on text box ids).
- ~508 non-test `unwrap()`. Sampled loaders (PSD group stack, glTF indices) look guarded by earlier checks. Not all were reviewed.
- Docs conflict: `CLAUDE.md` says "push after every step"; `Now.md` says do not commit until the owner says. Pick one before adding contributors.

---

## 4. Structure

### 4a. Biggest files

| File / folder | Size | Note |
|---|---|---|
| `tabs/engine/` + `engine.rs` | 2.3 MB, 120 files, flat | needs subfolders |
| `tabs/build/` + `build.rs` | 2.0 MB, ~79 files | Model **and** Level |
| `tabs/rig2d` | 765 KB | already split |
| `shell.rs` | 198 KB | ~65 KB of it (line ~1241 to end) is tests and tools |
| `engine/e2e.rs` | 188 KB | tests |
| `tabs/pose.rs` | 158 KB, nearly one file | split |
| `build/panels.rs`, `engine.rs`, `engine/library.rs`, `build/viewport.rs`, `desk/board.rs` | 60 to 125 KB each | split |
| `export.rs` | 79 KB | contains `KILN_FX_SCRIPT` (~320 lines of GDScript) and `RIG_IMPORT_SCRIPT` as Rust strings: move to `assets/godot/*.gd` + `include_str!` |

Biggest functions (KB / lines): `hub_ui` 34/141, `export::glb_for` 33/215, `engine/view::draw_view` 33/190, `ide_ui::edit_file` 31/151, `pose::ui` 28/174, `home::ui` 26/241, `library_tab` 26/338, `projects::ui` 25/192, `viewport_pane` 25/178, `database::view` 22/154, `theme::glyph` 22/107, `tab_strip` 21/162, `project_home` 21/229, `model_keys::exec` 21/150.

### 4b. What a newcomer trips on

| Name | Trap |
|---|---|
| `tabs/build` | no "Build" module exists: it is Model + Level |
| `model.rs` (root) | 2D import types, **not** 3D Model |
| `doc.rs`, `rig.rs`, `rig/`, `rigasset.rs`, `gpu/` | all Rig 2D, scattered at root |
| "Forge" | Engine module title, `forge_ui.rs` (widget kit used by many tabs), `engine/forge.rs`, old theme name |
| `unity/` | holds the export target switch for **Godot and Unity** |
| `plugins.rs` / `engine/plugins.rs` | downloadable Kiln modules / Godot addons |
| `modules/` (root) | plugin crate shims, not the app's modules |
| `studio` | Audio takes tab, engine `studio.rs`, and the "Kiln Studio" edition |
| Ids vs names | `dialogue`=Story, `desk`=Board+Notes+Mind, `office`=Scribe+Present+Database, `refboard`=Ref, `uidesign`=UI, `projects`=Git Tracker, `library`=Assets, `world`=part of Level, `music`+`daw`=same code |
| `pixel_retro.rs`, `patterns_hd.rs` | children of `pixel` / `patterns` living beside them |
| `lib.rs` | blanket `allow(dead_code)`; also holds `shot()` and a pluraliser |
| Module lists | `suite.rs`, `make_tab_id` in `shell.rs`, `tabs/mod.rs`, `Cargo.toml` features, `tabs::origin_label`, `library/insight.rs`, tab descriptions in `shell.rs`: adding a module means editing all |
| Formatting | 3528 lines over 300 chars, no `rustfmt.toml`: bad for diffs, grep, review and agents |

### 4c. Target layout

```
src/
  lib.rs  main.rs
  app/        shell/{mod,prefs,project_io,tab_strip,undo,popout,recovery,tests/}
              home.rs home_guide.rs overview.rs suite.rs examples.rs loader.rs
              look/{hearth,wallpaper,backdrop}.rs
  ui/         theme/{mod,fonts,widgets,glyphs,textcheck}.rs  kit.rs (was forge_ui)  a11y.rs
              + color, history, view2d, timeline, waveform, confirm
  util/       math(geom) image(imgfmt) png b64 text slug fs time crc32
  platform/   command(engine_command) open dirs winsetup secret github_login update ffmpeg plugins
  project/    mod(project) workspace team auto_export
  formats/    export/{mod,gltf,godot_scripts} psd_write(psd) rigasset import/
  gfx/        gpu/ texgen/ screenfx/
  audio/      sfx/
  lang/       ember/ lsp lsp_engine lint_worker fx_script_lint
  services/   server/ csharp/ export_target(unity)/
  modules/    (was tabs/)  mod.rs = Tab trait, shared state, mailbox
    rig/        ui (rig2d) + runtime (doc, model→import_types, rig, rig/)
    scene3d/    shared (was build)  model/  level/{level,world}  animate/  rooms/  pose/
    paint/ pixel/ photo/ vector/ font/ brushes/ particles/ refboard/ tiles/
    texture/    texmix generate patterns shaders nodes
    audio/      studio wavedit foley music soundfx
    story/ (dialogue)  scenes/  uidesign/  cut/  assets/ (library)
    writing/    scribe present database          (was office)
    planning/   board notes mind jams playtest projects team
    settings/   (customize)   files/ (fd)
    engine/     {core,host,stage,inspector,script,anim,assets,project,ship,debug,docs,tests}/
plugin-crates/   (was modules/)
```

### 4d. Move map (one commit per row, each compile-checked)

Rules for **every** move:
1. `git mv` only; no code changes in the same commit.
2. At first keep old paths alive: `pub use new::path as old_name;`. Remove aliases later.
3. Fix `#[path]` (21 in `src/`, plus `modules/*/src/lib.rs`).
4. Fix relative `include_str!`/`include_bytes!` (175 lines in 39 files).
5. Fix tools that read source paths (`third_party.py` is fine; `mascot_psd.py`, `wallpaper_psd.py`, `test.sh` change-detection pattern `src/tabs/engine`) and CI.
6. Update `Brain/Why.md` (indexed by file) and `docs/vault/Modules/*`.
7. Test names include module paths (`tools/test.sh` filters such as `shell::audit::monkey`): update them.

| Order | Old | New |
|---|---|---|
| M1 | tail of `shell.rs` (`tab_fit`, `shots`, `audit`, `tutorial`, panic hook) | `shell/tests/*.rs` |
| M2 | `geom`, `imgfmt` | `util/` |
| M3 | `engine_command`, `winsetup`, `secret`, `github_login`, `update`, `ffmpeg`, `plugins` | `platform/` |
| M4 | `ember`, `lsp`, `lsp_engine`, `lint_worker`, `fx_script_lint` | `lang/` |
| M5 | `theme`, `forge_ui`, `a11y` | `ui/` |
| M6 | `gpu`, `texgen`, `screenfx`; `sfx` | `gfx/`; `audio/` |
| M7 | `project`, `workspace`, `team`, `auto_export`; `export`, `psd`, `rigasset`, `import` | `project/`; `formats/` |
| M8 | `server`, `csharp`, `unity` | `services/` |
| M9 | `home*`, `overview`, `suite`, `examples`, `loader`, `hearth`, `wallpaper`, `backdrop`, `shell*` | `app/` |
| M10 | `pixel_retro`, `patterns_hd`, `font.rs` path | under their parent folders |
| M11 | `tabs/engine/*` | feature subfolders, one group per commit |
| M12 | `tabs/build` | `scene3d` (do together with, or after, the [[Plan3D]] Model/Level decision) |
| M13 | `doc.rs`, `model.rs`, `rig.rs`, `rig/`, `tabs/rig2d` | `modules/rig/` |
| M14 | `tabs/` | `modules/` (rename root `modules/` to `plugin-crates/` first) |

Also: replace the many module lists with one table in `suite.rs` (id, title, description, constructor, feature).

### 4e. Missing docs

| File | Must contain |
|---|---|
| `README.md` (rewrite) | What Kiln is, build, run, test, where docs are. Today's one is stale ("Rust rewrite", `kiln-native`, "Build"/"World" workspaces). Move its dev hooks and Rig 2D detail into the vault |
| `ARCHITECTURE.md` | Crate map, `Tab` trait life cycle, shell/project file format, shared textures and `renumber.rs`, global stores and `start_clean`, engine host + `engine-patch`, editions and features |
| `CONTRIBUTING.md` | System packages, Rust version, engine build, `KILN_GODOT`, `tools/test.sh`, never launch the GUI during tests, no-comments rule and where reasons go, `fd::Dialog` not `rfd`, atomic writes, licence/EULA terms for contributors (closed source) |
| "Add a module" checklist | every file to touch |
| `tools/README.md` | one line per script |

---

## 5. Dependencies and build weight

All direct dependencies are used. `egui` is listed only to switch on a font feature; `winresource` is used by `build.rs`.

| Change | Win | Care |
|---|---|---|
| **`crate-type = ["rlib","dylib"]` -> `rlib`** | Stops linking a 180 MB `libkiln_rs.so` (566 MB in the quick profile) that the all-in-one app does not use. Probably the largest build-time win (not measured) | Only the `--split` build needs `dylib`. Cargo cannot gate crate type by feature: either that script patches it, or retire the split build |
| Retire split build (**owner decision, it is a feature**) | Removes 9 crates in `modules/`, `plugins.rs`, `plugins` feature (~20 `cfg`s), `--split` in `install.sh`, `libloading` | No release in `.github/workflows` uses it. If modules must stay separately downloadable, keep it |
| Make `gilrs` optional under `m-engine` | smaller Kiln edition | only `engine/pad.rs` |
| Gate `server` under `m-engine`; make `argon2`, `tiny_http` (and `getrandom`) optional | smaller Kiln edition | `main.rs --serve` needs a `cfg`; `getrandom` also in `engine/scripts.rs` |
| Make `md5` optional under `m-engine` | tiny | **Do not swap for sha2**: its values are stored in projects (text keys, part hashes) |
| 17 of the `m-*` features | They only change `suite::compiled`; apart from `m-audio` and `m-engine` the code compiles anyway | Collapse only if the split plan is dropped |
| `git2` with vendored libgit2 + OpenSSL | heaviest C build | Needed for portable releases; could use system libs in a dev profile. Measure first |
| `rusqlite` bundled | C build | needed (`.clip`, `.sut`, server): keep |
| Duplicate versions in `Cargo.lock` | 515 names, 546 packages | all transitive: leave |

Measure with `cargo build --timings` before and after (when no one else is building).

---

## 6. Work plan

**2026-11-30 (second pass), compiles in both editions, tests not run:**
- Done: 11 (no new warnings left except deprecations), 12 (b64, XML escape, crc32, PNG; home dir and block_on left, their copies differ), 13, 14 (the walkers with matching skip rules: 7), 15, 19 (12 scripts, byte-compared), 22 (42 in-place writes of project files), 23 M2-M9 (old paths re-exported).
- Extra (owner): all test modules moved to `tests/unit/`. Small `#[cfg(test)]` helper methods stay in `src/`.
- Done later on 2026-11-30: 16 (`rustfmt.toml`, format-only commit, listed in `.git-blame-ignore-revs`; both editions compile, tests not run).
- Later still on 2026-11-30 (compiles in both editions and the whole workspace; **no tests run, nothing tried by hand**):
  - 18: `gilrs`, `md5` engine-only. `dylib` left (only the split build needs it: step 30).
  - 20: only the identical helper copies merged (`src/util/shared.rs`).
  - 21: **not done on purpose**. No two slug functions are alike; one shared rule set would save ~30 lines and risk renaming users' exported files.
  - 22 done earlier. 24: five big files split; engine files grouped in folders (M11).
  - 25: `src/app/shell/tab_table.rs` holds constructor + description. `suite.rs`, features, `origin_label` stay separate.
  - 26: `ui/history.rs` in the ten plain-snapshot modules. Pixel-delta and text stores left.
  - 27: only `ui/texture.rs` and `json_entry`. Confirm dialogs and waveforms **left**: they differ in look and wording.
  - 28: only `ui/view2d.rs::zoom_about` (six canvases). Full `View2d` and shared timeline **left**: coordinates, limits and rulers all differ.
  - 29 and M10, M12-M14: done. `tabs` is now `modules` (alias `crate::tabs` kept), `build` is `scene3d` (alias kept), root `modules/` is `plugin-crates/`. M13: Rig 2D runtime files sit in `modules/rig2d/` under their old module names.
- 17 and 30 done (owner: "remove all that's deprecated"): old start page and `hosted()` gone; split build gone (`plugin-crates/`, module loader and download, `dylib`, `libloading`, `profile.dyn`, `install.sh --split`, the `plugins` and per-module `m-*` features; `m-engine` stays).
- Open: none, apart from the parts of 21, 27, 28 left on purpose. Was: 17 and 30 (owner), 18 (skipped: tiny win, and gating the server removes `--serve` from the Kiln edition), 20, 21 (needs golden tests run), 24-29 (splits and shared UI; 26-28 need hand tests), M10-M14.

**2026-11-30: steps 3, 6, 7 done** (both editions compile, no tests run). Step 6: `as_any_mut_` and `MAX_PRIMS` kept (live code uses them).

Safest and most valuable first. One commit per step. "Compile" means `cargo check --all-targets`, also with `--no-default-features --features kiln`. Line numbers saved are estimates.

| # | Step | Lines removed | Risk | Verify |
|---|---|---|---|---|
| 0 | Commit the current tree (owner) | 0 | none | git |
| 1 | Delete `./\` and `builds/`; ignore them; sandbox the test's working directory | 0 | none | git status after test run |
| 2 | Delete worktree `target/` folders, then merged worktrees (owner OK; check dirty) | 0 (~200 GB) | low | `git worktree list` |
| 3 | Move test blocks out of `shell.rs` (M1) | 0, `shell.rs` -35% | none | compile tests |
| 4 | Delete 1a: class-doc window and traits tables | ~160 (12.6 KB) | low | compile |
| 5 | Delete rest of 1a | ~240 (~17 KB) | low | compile |
| 6 | Move/delete 1c test-only items | ~50 | low | compile tests |
| 7 | Clear non-deprecation warnings (unused imports, mut, per-frame clones) | ~25 | low | compile; check Undo buttons |
| 8 | Fix: `hex_color` ASCII check; 39 x `total_cmp` | 0 | low | compile + tiny test |
| 9 | Shared `platform/open.rs` (fixes Windows URL bug) | ~40 | low | compile; Windows check by hand |
| 10 | Wire `purge_old_trash` and C# rename (or owner says delete: -15) | 0 | low | tests |
| 11 | Remove `allow(dead_code)` in `lib.rs`; triage the new list in batches | unknown, likely hundreds | low per batch | compile (all features) |
| 12 | `util`: b64, XML escape, crc32, PNG, block_on, home dir (golden tests) | ~70 | low | tests |
| 13 | `test_support/gpu.rs` | ~60 | none | compile tests |
| 14 | `util/fs::files` walker (start with 5 in `ide_ui.rs`) | ~60 | low | tests |
| 15 | README, ARCHITECTURE, CONTRIBUTING, tools/README; archive old docs; fix commit-rule conflict | -600 doc lines moved | none | links |
| 16 | `rustfmt.toml` (wide `max_width`, e.g. 140) + one format-only commit. Do it when no branch is open | 0 (lines go **up**) | low, big diff | compile + tests |
| 17 | Remove old start page and `hosted()` | ~240 (18 KB) | medium | engine e2e |
| 18 | Dependencies: engine-only optional deps; measure `dylib` removal | ~0 | low-medium | both editions, release link |
| 19 | GDScript strings from `export.rs` into `assets/godot/` | ~350 from Rust | low | `fx_script_lint`, byte compare |
| 20 | Time, size, colour, maths helpers | ~90 | low | tests |
| 21 | Slug rules (golden tests first) | ~30 | medium | golden tests |
| 22 | Atomic writes for user documents | ~0 | medium | tests |
| 23 | Folder moves M2-M10 | 0 | low | compile + tests |
| 24 | Split `theme`, `shell`, `engine`, `pose`, `export`; group `engine/` (M11) | 0 | low-medium | tests |
| 25 | One module table in `suite.rs` | ~60 | medium | `suite` tests, both editions |
| 26 | `History<T>`, one module per commit | ~250 | medium-high | undo audit tests + hand test |
| 27 | Confirm dialog, waveform, texture upload, JSON entry helpers | ~200 | medium | screenshots, overlap tests |
| 28 | `View2d`, then timeline ruler/transport, one module per commit | ~300 | high | hand test |
| 29 | `scene3d` + rig moves (M12-M14), with the Plan3D decision | 0 | medium | everything |
| 30 | Split-build decision (keep or retire) | ~250 if retired | owner | both editions |

Estimated code removed: about **800 lines from steps 4-14**, **~2000 or more** over the whole plan, before whatever step 11 reveals.

## Not verified

- Nothing was compiled, run or tested. Warning data comes from the 2026-11-30 02:41 test build; some files changed after it.
- Dead-code results miss same-named methods, unused fields and enum variants (step 11).
- Pan/zoom, timeline and layer-list copies were found by searching names and fields, not compared line by line.
- The Windows URL bug and build-time wins are from reading code and file sizes, not measured.
