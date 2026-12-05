# Kiln

A set of creative tools for making games, in one native program (Rust, wgpu, egui): 3D modelling and levels, 2D rigging, paint and pixel art, textures and shaders, audio, story, UI, writing and planning.

There are two editions:
- **Kiln Studio**: every module plus the game engine (a patched Godot 4.7, see `engine/patches/`).
- **Kiln**: the same modules without the engine.

## Build and install

```bash
./install.sh
```

`./install.sh --kiln` builds the edition without the engine. The other options are listed at the top of `install.sh`.

## While you work

```bash
tools/check.sh
```

That compiles everything, tests included, and prints errors only. `tools/test.sh` runs the tests. Tests open no window.

## Where things are

| Path | What it holds |
|---|---|
| `src/` | the app |
| `tests/unit/` | all test code, in the same layout as `src/` |
| `tests/` (other folders) | test data and checks against real Godot and Unity |
| `assets/` | fonts, icons, shaders, and the scripts Kiln writes into games |
| `tools/` | scripts, listed in `tools/README.md` |
| `docs/user/` | for people using Kiln, shown inside the app: `USER_GUIDE.md` (Forge help), `ember.txt` (Ember guide) |
| `docs/vault/` | notes for people and AI assistants working on Kiln |

## Start here if you are going to change the code (people and AI assistants)
1. `CLAUDE.md`: the working rules of this repository.
2. `docs/vault/Brain/Now.md`: the one handover note: rules, current state, open tasks, release recipe. It is always up to date; nothing else in `docs/` is a task list.
3. `ARCHITECTURE.md`: how the program fits together. `CONTRIBUTING.md`: how to change it.
4. Before editing a module read its note in `docs/vault/Modules/<Name>.md`. The index is `docs/vault/Kiln.md`.
If a document contradicts the code, the code is right: fix the document.
Detailed notes per feature, and the developer test hooks, are in `docs/vault/Developer notes.md`.

## Licence
Closed source, all rights reserved: see `EULA.md`. The only exception is the scripts in `tools/blender/`, which are GPL-3.0-or-later.
