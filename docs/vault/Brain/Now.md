# Now (2026-11-27)

Goal: Kiln = free, closed-source, general-purpose game engine (Godot 4.7 inside, our patches in `engine-patch/`), blank by default. Plan: [[Engine]], [[Instructions]], [[EngineAudit]]. Language + IDE: [[Ember]].

## State
- Branch: master only (the engine branch is gone). Release: **0.25.8**, pushed; website deployed.
- Handover: `docs/HANDOVER_2026-11-27.md` then `docs/HANDOVER_2026-11-27_B.md` (account switch, open questions) (build, release routine, engine rebuild, what 0.25.x added, not done, things to watch). Read it first.
- 0.25.x was compiled and run windowless only; nothing used in the real GUI. QA is the owner's, from the board QA card.
- Open work lives on the board `~/Documents/Kiln/KilnBoard.kboard` (about 41 open cards). Rule: owner mentions a change or bug → add a card, reply "done", do not fix unless told.
- Open gaps: [[Gaps]]. Unit tests written but never run: `pot.rs`, `find_replace.rs`.
- C# is tentative: do not start.

## Standing rules
- Never launch the GUI. No multi-agent runs. Low-CPU builds. Concise answers. Keep Kiln's own warm look; no text overlap.
- Every push: bump `Cargo.toml` + site `VERSION` + new `CHANGES` block, `./install.sh`, push, deploy kiln-site.
- After engine-patch changes: sync into godot-src, apply all patches, scons, then `./install.sh` (see top of [[Gotchas]]).
- Owner memory index: `~/.claude/projects/-home-fractal-Projects-base/memory/MEMORY.md`.

## History
Full older Now notes (2026-11-23 to 2026-11-27: engine branch R1-R9, direction change, overnight, lint parity): `Log/NowArchive-2026-11.md`. Per-change log: `Log/2026-11.md`.
