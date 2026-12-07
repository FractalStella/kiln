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

## Editions
- **Kiln Studio**: every module plus the game engine (a patched Godot 4.7, see `engine/patches/`).
- **Kiln**: the same modules without the engine.

## Build and install

```bash
tools/install.sh
```

`tools/install.sh --kiln` builds the edition without the engine. The other options are listed at the top of the script.

## Working on Kiln (people and AI assistants)
1. `CLAUDE.md`: the working rules of this repository.
2. `docs/status/`: what is open: `tasks.md` (next work, in order), `broken.md`, `untested.md`, `questions.md`.
3. `docs/README.md` lists every document. The guides: `docs/coding.md` (how code is written), `docs/architecture.md` (where code goes, and every folder), `docs/design.md` (how the interface looks and behaves), `docs/testing.md` (test commands), `docs/tools.md` (scripts).
4. Before editing a module, read its note in `docs/modules/<Name>.md`.

If a document contradicts the code, the code is right: fix the document.

## Licence
Closed source, all rights reserved: see `LICENCE.md`. The only exception is the scripts in `tools/blender/`, which are GPL-3.0-or-later.
