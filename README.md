# Kiln

One program where a small team makes a whole game, without having to think about the tool.

Make something in any module, save once, and it is already in the game: no export step, no copying files around. Press Play and it runs. Teammates pull and have the same thing; getting a teammate's project takes an address and one click. Export for Windows, Linux or the web with one button.

The modules cover 3D modelling and levels, 2D rigging, paint and pixel art, textures and shaders, audio, story, UI, writing and planning. Their tools stay neutral and generic: nothing is built for one kind of game.

## Who it is for
- A small team making games together.
- Some are new to making games; others know VS Code, Chrome or Excel well and expect Kiln to behave the same way.

## What Kiln is
- Cross-platform: Windows and Linux, with the same experience on both.
- One program: no outside program is needed for normal work.
- Not an exporter for other engines: the destination is Kiln's own engine (Forge) or your computer.
- Not a set of separate apps that share a window: modules hand work to each other on their own.

## This branch: the architecture rework
Kiln is being rebuilt piece by piece on the `architecture` branch. `old/` holds all of Kiln as it was, its README included. It is only a source to move from: nothing builds, checks or fixes it here. Each piece leaves it for a clean folder in `crates/`, with new tests, once the owner has reviewed it.
- Every path in `CLAUDE.md` and in `.claude/agents` (`src/`, `docs/`, `tools/`...) is inside `old/` until its piece has moved.
- Betas and releases are made from the `release` branch only. All workflows are parked in `old/.github/`, where GitHub does not run them; the new folders bring their own.
- Fixes made on `release` come over with `git -c merge.directoryRenames=true merge origin/release`: git follows the files into `old/`. A folder that is new on `release` lands at the root: move it into `old/` before committing the merge. `Cargo.toml`, `Cargo.lock`, `README.md`, `CLAUDE.md` and `rustfmt.toml` at the root belong to the new folders: keep ours. A fix to a piece that has already left `old/` shows up as a conflict and is made by hand in the new folder.

## The new folders
They are in `crates/`. Each is a crate of its own and uses only the ones above it in this list.
- `base/`: small helpers that know nothing about the rest of Kiln (text, comparing texts, spelling, dates, chance, colours and mixing them, files, geometry, JSON).
- `pictures/`: opening every type of picture, saving as PNG, drawing SVG files. A folder of its own because its crates are big.
- `gpu/`: pictures on the graphics card, and the mixer that lays them over each other (`crates/gpu/src/mixer.rs`): blend modes, masks, groups, corrections, and only the part that changed. The processor does the same sums with `base::blend` and `base::correct`, and the tests compare the two. It knows no layers and no module.
- `system/`: everything that talks to the computer. Running other programs, finding and starting the user's code editor, the clipboard, work on threads of its own, pens, the buttons of controllers and tablets (`crates/system/src/controllers.rs`), what is dropped on a window, and Windows shutting down. A window is only a number here (`crates/system/src/window.rs`).
- `auth/`: signing in to GitHub, making a repository there, and keeping the keys of GitHub and itch.io safe. Only what goes online needs it.
- `git/`: runs the `git` program: it reads the state and the history of a project, and does every job on them (commits, undoing, branches, merging, stored changes, pulling and pushing, changing old commits). It knows nothing about the types of files: what is above it says how two versions of one become one (`crates/git/src/repo.rs`, `Files`).
- `downloads/`: downloads that are checked, several at once with the time left, and the programs Kiln downloads, each version in a folder of its own.
- `updates/`: finds new versions of Kiln, changes to one at the next start, and goes back when it does not open. It reads one list of versions, whose form is in `crates/updates/src/list.rs`; the scripts that publish Kiln do not write that list yet. Its address is in `crates/kiln/src/updates.rs`.
- `settings/`: what Kiln keeps on this computer: its five folders (`crates/settings/src/folders.rs`), the one way to read and save a file with choices, the favourites of each module, and taking settings to another computer. A module says itself what is in its file.
- `project/`: a project of the user: its `project.kproject`, what Kiln keeps beside it in `.kiln/`, the people who work on it, and the list of projects on this computer.
- `documents/`: saving and opening the documents of a project, with their pictures and sounds in `project-data/`, and keeping these safe from what git does.
- `godot_files/`: reading and writing Godot's text files, which Kiln's engine uses too: settings, scenes, resources, and merging two versions of one. It has the one reader for all of them (`crates/godot_files/src/text.rs`), and knows nothing about projects.
- `game/`: the game of a project. Its settings, putting in it what the user saves in Kiln, and renames that every file follows.
- `publish/`: building the game for players, and sending the builds to itch.io and Steam.
- `merge/`: makes one file of two versions, when two people changed the same document, scene or JSON file. It asks about a picture that both changed, and never mixes them. A module says what it numbers in its documents and what points at it (`crates/merge/src/items.rs`).
- `undo/`: undo and redo for every module: the names and times of the steps, how many are kept, and how much memory they may use. It knows nothing about the interface.
- `nodes/`: the node system that every module uses: canvases, nodes, groups, the wires between them with every reason to refuse one, working out again what changed, undo, templates, and saving, where each field is checked with one list (`crates/nodes/src/save.rs`). It draws nothing and knows no module: a module describes its kinds of nodes (`Kinds` in `crates/nodes/src/kind.rs`) and answers for what its canvases hold (`Content` in `crates/nodes/src/board.rs`): what goes out, what comes in, which wires are only to look at (guides, which feed nothing), and which nodes its menu adds. A kind can say that a setting keeps what a canvas takes of it (`Setting::keeps`), as a palette does. The project's own board, on which its documents stand in the groups of their modules, is `project.kgrid` (`crates/nodes/src/grid.rs`). `work/` shows all of it.
- `sharing/`: a project that several people work on through git. It gives `git/` what the folders above know: how files are merged, and which drawing data a commit needs. A module that knows its documents better merges them itself (`Kind::merge` in `crates/sharing/src/shared.rs`), and `nodes/` merges the big canvas. It also does the merging for git in a terminal, and puts a project on GitHub.
- `layers/`: the layers of a painted canvas: pixels in squares of 64 that copies share (`crates/layers/src/pixels.rs`), folders, masks, fills, corrections, effects, lines that shake, few colours and old consoles, merging, and mixing it all (`crates/layers/src/mix.rs`, and `card.rs` for the graphics card). A copy of all layers costs almost nothing, which is how undo works. A layer that a wire brings keeps its picture as it came and where it lies (`crates/layers/src/received.rs`), and the few colours of a canvas can follow a palette (`crates/layers/src/few.rs`). Making a picture larger or smaller and turning it is in `crates/layers/src/resample.rs`. It reads no files.
- `filters/`: filters: blurs, grain, halftone, glow and the like, each as one function of a picture or a part of it (`Filter` in `crates/filters/src/lib.rs`). Nodes, brushes and menus run the same ones. A change of colours alone, such as curves, is a correction (`layers/`) instead.
- `brushes/`: brushes and the strokes they draw on a layer, as the pen moves (`crates/brushes/src/stroke.rs`): stamps, wet paint, pigment, smudging, copying. What a brush can do is one list (`crates/brushes/src/settings/table.rs`), which also checks what is in a file. The brushes that Kiln comes with are in `packs/`; the user's own are files in their library (`library.rs`). It knows no interface and no filters: who starts a stroke gives it the pen, the colours and the filters (`Setup`).
- `look/`: how everything looks: colours, sizes, densities, fonts, icons, and what a row or a button looks like in each state. It holds no controls. `docs/design.md` has the rules.
- `controls/`: everything the user works with: buttons, menus, dialogs, windows, fields, sliders, lists, tabs, tips, the colour picker and the calendar. No other folder makes a control (a test checks it).
- `panels/`: the panels around the work of a module: docks that the user moves, folds, floats and puts in windows of their own, workspaces, what happens in a small window, and the bars, the column of tools and the tabs of open documents. A module gives a list of panels and draws what is in them (`Content` in `crates/panels/src/panel.rs`); it saves the layout itself.
- `commands/`: what a module can do, each action described once (`crates/commands/src/action.rs`): menus, buttons, tips, the search and the help read it there. It also has the keys the user gave, the buttons of controllers and tablets that run actions (`crates/commands/src/buttons.rs`), the keys that are the same in all of Kiln, which action a key runs, the search, the help window, and the page of the settings that changes keys.
- `work/`: what the user works in: the canvas, the big canvas with the canvases and nodes of a whole project (`BoardView`), the timeline with its graph, curves, gradients, the history list and the undo buttons. The wheel, a touchpad and a pen are read in one place (`crates/work/src/hand.rs`, `pointer.rs`, `pen.rs`). It keeps no document: a module gives it what to show and gets back what the user did. On the big canvas a module says how its canvases and nodes look and what its tools do in them (`Face` in `crates/work/src/board.rs`). What Kiln draws on the graphics card itself gets on screen through `crates/work/src/card.rs`.
- `code/`: the code editor: the text with its carets and its undo (which work without a screen), the words of each language (one table each, `crates/code/src/language.rs`), finding, folding, the small map, and how mistakes, tips and suggestions look. It reads no file, runs no git and knows no language server: a module gives it what to show (`crates/code/src/marks.rs`).
- `saving/`: where files go: the system's own window to choose or save a file, the question where in the project something goes, and the Export button with its card. A module says what it saves and which kinds of folder suit it (`crates/saving/src/save_into.rs`). It also makes files of pictures and links that are dropped or pasted (`brought.rs`).
- `window/`: the window of Kiln: the top bar, the big canvas of the open project, more windows on that same canvas, reading and saving the project's files, what is not saved yet and the copies kept of it, and the messages. There is one open project (`OpenProject` in `crates/window/src/open.rs`; `open/` has what makes new documents, saves, and follows what other programs change), and every view shows it, so two views never disagree. A file that is in no project opens in the same way, without a big canvas around it (`OpenProject::alone`). It knows no module: each one says what it is, where its files are, and answers for what is in them (`Kind`, `Files` and `Module` in `crates/window/src/module.rs`). Undo is Kiln's: a module hands over each step, and can show the list of a canvas (`Requests::history`). The panels of a module, in every window and where the user put them, are `Arranged` (`arranged.rs`). A page without a project behind it, such as the settings, is a `Screen`. The program answers the rest (`Program` in `crates/window/src/window.rs`).
- `backdrop/`: what is behind Kiln: the wallpapers (Kiln's in `pictures/`, the user's in their library), which module shows which, and on Home the patterns and the sparks. The choices are in `settings/backdrop.json`.
- `preferences/`: the settings screen: its pages, its search, and the choices for text, size and panels. The page Look changes the choices of `backdrop/`, This computer says where new projects go (kept in the list of projects), and Updates says whether the user hears of betas. The files themselves are in `settings/`. A new page gets a line in `Page` (`crates/preferences/src/page.rs`) and is shown in `screen.rs`. Not there yet: sound, extra tools, the quality of 3D views, the GitHub account, counting of use.
- `home/`: the page Kiln opens on: the modules (pinned, others, hidden; the choice is in `settings/home.json`), the user's projects and the recent files. What it knows from the disk is read on a thread (`crates/home/src/work.rs`). The windows that make a project and that clone one from git are in it too (`new_project.rs`, `clone.rs`), the one that sets up a project (`project_settings.rs`, also in the project's menu in the top bar), and `open_folder.rs` opens a folder and asks about a Godot game in it. Not there yet: the To do cards (each module will give its own), the guide, and the pictures of recent files (left in `old/src/app/home/`).
- `paint_nodes/`: Paint's kinds of nodes, without an interface (`kinds` in `crates/paint_nodes/src/lib.rs`): so far a node for each filter and each correction, for an outline, a shadow and a rim light (`shapes.rs`), for putting pictures together and moving them (`combine.rs`), for what is drawn over a picture, such as a gradient or clouds (`fills.rs`), for masks (`masks.rs`), and for palettes and what gives a picture other colours (`palettes.rs`, which uses `recolour.rs`). Also what their wires carry (`forms.rs`, `mask.rs`, `palette.rs`), and the fields of a correction and of a list of colours (`saved.rs`), the same in a node and on a canvas.
- `paint/`: Paint. So far the drawing itself: its file `.kpaint` (`crates/paint/src/file.rs`), where each field is checked with one list (`fields.rs`, and `paint_nodes/` for corrections and colours) and nothing is saved that would not open the same again; making one drawing of two when two people changed it (`merge.rs`); painting on a canvas with undo (`painting.rs`); and its picture on screen (`view.rs`). It reads the text of a file alone too, without a pixel (`file::look`). It knows nothing of the interface.
- `paint_module/`: Paint as a module of Kiln (`PAINT` in `crates/paint_module/src/lib.rs`): its drawings on the big canvas (`module.rs`), what the threads do with its files (`files.rs`), and the window for a new drawing or canvas (`new_canvas.rs`) with its sizes in pixels and on paper (`size.rs`). In a canvas: what the mouse or the pen did (`points.rs`), the brush, the eraser and the colour picker (`hand.rs`; what they paint with is in `kit.rs`), their own pointer (`cursor.rs`), and the bar and the column of tools (`bars.rs`). Its panels are Colour, Brushes, Layers and History (`panels.rs` and the folder `panels/`); what can be done with layers is one list (`Act` in `layer_acts.rs`), and the user's own brushes, favourites and their order are in `stock.rs`. What is remembered of a project but is in none of its files, such as the tool and the colours, is in `notes.rs`. Everything that has a key is in `actions.rs`. Canvases and wires: what goes in and out of one (`wires.rs`), where a received layer lies (`place.rs`, without a screen, and `moving.rs`), and the pictures that came, kept in `.kiln/cache/paint/results/` (`results.rs`). Nodes: their pictures on the board (`node_faces.rs`) and the form of a correction, such as curves and levels (`correction_form.rs`), or of a palette (`palette_form.rs`). Filters as brushes are in `filter_brush.rs`. More nodes and the rest of Paint come next. The Move tool moves only layers that come from another canvas so far. What still waits in `old/` of these panels: brushes pinned to the tools and Quick access (`brush_panel.rs`, `pinned.rs`), settings of a brush that stay locked (`tool_kit.rs`), new fill and correction layers, and editing masks and effects (`layer_panel.rs`), the palettes of the Colour panel and its indexed canvases, and the panels of `docks.rs` that are not here.
- `gallery/`: every control on one page, every panel and bar on another, the work areas on a third, the big canvas on a fourth, the code editor on a fifth, and the search, the help, the keys, saving and exporting on a sixth, to look at and try. It can also open the whole window, with two pretended modules (`crates/window/tests/common/pretend.rs`); the big canvas shows a pretended project (`crates/work/tests/module/project.rs`). What is new goes there too (a test checks it). `cargo run -p kiln_gallery --example gallery` opens it, and so does Kiln in beta versions.
- `kiln/`: the program. It starts everything in the right order (`crates/kiln/src/start.rs`), writes a report after a crash, gives pens and drops to the window they are for (`input.rs`), shows when there is a new version of Kiln (`updates.rs`), and is the only place that knows every module: a module that moves here gets a line in `crates/kiln/src/modules.rs`. For now that is Paint, still empty. The settings, and the gallery in betas, are screens and no modules (`screens` there).

Some helpers of `old/` have no copy here, because a crate does the job. A piece that needs one uses the crate directly, and adds it to `docs/dependencies.md` then:
- XML: `quick-xml` to write and escape it, `roxmltree` to read it. Hex: `hex`. `*.png` patterns: `wildmatch`.
- Base64: `base64` for what Kiln writes itself, `data-url` for data links and files from other programs.
- `file://` addresses: `url`. `%20` and the like: `percent-encoding`.
- Opening a file, a folder or a link (`open_target`): `opener::open`.
- Hidden files: `name.starts_with('.')`.
- Plurals: `pl(format!("{n} file(s)"))` becomes `count(n, "file")`.

`docs/dependencies.md` lists every crate they use, with its licence and what it is for.

## Commands
On Linux, install `libudev-dev` (Fedora: `systemd-devel`) and `pkg-config` first: Kiln is built with them to hear controllers.

Run them in the root folder of the repository, on the `architecture` branch.

| To | Run |
|---|---|
| open Kiln | `cargo run -p kiln` |
| open Kiln with the gallery on screen, or any module or screen by its id | `cargo run -p kiln -- --module gallery` |
| open Kiln with its settings and files in a folder of their own, to try something | `cargo run -p kiln -- --folder FOLDER` |
| open Kiln on its settings | `cargo run -p kiln -- --module settings` |
| open the gallery, where every control can be tried | `cargo run -p kiln_gallery --example gallery` |
| open its page of panels and bars | `cargo run -p kiln_gallery --example gallery -- panels` |
| open its page of work areas | `cargo run -p kiln_gallery --example gallery -- work` |
| open its page with the big canvas: a pretended project of canvases, nodes and groups | `cargo run -p kiln_gallery --example gallery -- board` |
| open its page with the code editor | `cargo run -p kiln_gallery --example gallery -- code` |
| open its page with the search, the help, the keys, saving and exporting | `cargo run -p kiln_gallery --example gallery -- window` |
| open the whole window of Kiln with its Home, and pretended modules | `cargo run -p kiln_gallery --example gallery -- kiln` |
| write pictures of every blend mode, by the graphics card and by the processor, to compare them | `cargo run -p kiln_gpu --example modes -- FOLDER` |
| time a long change on a large canvas | `cargo run --release -p kiln_layers --example speed` |
| time long strokes of several brushes on a large canvas | `cargo run --release -p kiln_brushes --example speed` |
| write a picture of a stroke of every brush | `cargo run --release -p kiln_brushes --example samples -- FOLDER` |
| run all tests | `cargo test --workspace` |
| run the tests of one folder, here `crates/panels` | `cargo test -p kiln_panels` |
| run one test by its name | `cargo test -p kiln_panels name_of_the_test` |
| look for mistakes that compile | `cargo clippy --workspace --all-targets` |
| put the code in shape | `cargo fmt --all` |

Kiln opens from this branch, but its modules have not moved yet. A Kiln built this way keeps its things in a `development` folder, away from the installed one.

`.github/workflows/rework.yml` runs the tests on Linux and Windows for every push to `architecture`, unless its last commit says `[skip ci]`. Each folder has its own job on each system ("base / Windows"), and the run's page names the tests that failed.

## Licence
Closed source, all rights reserved: see `LICENCE.md`. The only exception is the scripts in `old/tools/blender/`, which are GPL-3.0-or-later.
