# Now (2026-11-29)

- 2026-11-29 0.29.2 released: pen fix in Fonts and Brushes pad, Ctrl+K crash.
- 2026-11-29 0.29.1 released: Paint pen dot fix, Ctrl+K small-window crash, long project path overlap, tools/test.sh.
- 2026-11-29 0.29.0 released (redesign, per-project work, freeze fix). Next: make the tests much faster (owner asked).
Goal: Kiln = free, closed-source, general-purpose game engine (Godot 4.7 inside, our patches in `engine-patch/`), blank by default. Plan: [[Engine]], [[Instructions]], [[EngineAudit]]. Language + IDE: [[Ember]].

## State
- Branch: master only. Released: **0.25.8**. A large unreleased sweep sits in the working tree (all board cards, 2026-11-27): installed locally, **not committed, pushed or deployed** until the owner says.
- Engine patch now also has `engine-patch/editor_guard.patch`. godot-src is already patched and built.
- Open: KLN-1 (launch page H3 is built, waits for owner QA in Review), KLN-91 (fixed, in Review). Everything else is in the board's Review column for QA.
- What is untested or partial: end of [[Gaps]].
- Earlier handovers: `docs/HANDOVER_2026-11-27.md`, then `docs/HANDOVER_2026-11-27_B.md`.
- Rule: owner mentions a change or bug → add a card, reply "done", do not fix unless told.

## Standing rules
- Never launch the GUI. No multi-agent runs. Low-CPU builds. Concise answers. Keep Kiln's own warm look; no text overlap.
- Every push: bump `Cargo.toml` + site `VERSION` + new `CHANGES` block, `./install.sh`, push, deploy kiln-site.
- After engine-patch changes: sync into godot-src, apply all patches, scons, then `./install.sh` (see top of [[Gotchas]]).
- Owner memory index: `~/.claude/projects/-home-fractal-Projects-base/memory/MEMORY.md`.

## History
Full older Now notes (2026-11-23 to 2026-11-27: engine branch R1-R9, direction change, overnight, lint parity): `Log/NowArchive-2026-11.md`. Per-change log: `Log/2026-11.md`.
- 2026-11-28: lost-work and Play fixes are installed, not released; owner QA needed (see Plans/Gaps.md, Solidness pass).
- 2026-11-28: 0.26.1 released (full audit; Linux and Windows, Windows built by hand while GitHub Actions budget is out).
- 2026-11-28 0.27.0: QA board sweep (129 of 130; KLN-225 tentative), module patterns, example files, C# extra download. Nothing tried by hand.
- 2026-11-29: panel redesign built and installed, not committed or released (nor is the by-type save folder layout). The owner asked for a continuing QA and writing audit of every module after it.
- 2026-11-29 (morning): redesign plus two audit passes are installed, nothing committed or released. Owner QA needed; open items in Plans/Gaps.md.
