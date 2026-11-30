# Handover B, 27 November 2026 (after the first handover)

Read `docs/HANDOVER_2026-11-27.md` first. This is only what changed after it.

## How to talk to the owner
- Short sentences. Bullets. Key point first.
- No long paragraphs. Bold only the one thing that matters.
- Concise answers. Ask one question at a time.

## Account switch
- The owner is moving to another Claude account.
- That account does not share memory with the old one.
- Owner rules live in `~/.claude/projects/-home-fractal-Projects-base/memory/MEMORY.md` (a local file on this machine). Read it first.
- Key rules: no multi-agent runs, low-CPU builds, never launch the GUI, bump the version on every push, keep Kiln's warm look, no text overlap.

## What was done after the first handover
- `docs/vault/Brain/Now.md` rewritten short. Old notes are in `docs/vault/Brain/Log/NowArchive-2026-11.md`.
- Memory index fixed: `kiln-roadmap-2` and `kiln-native-port` are marked historical (the `engine` branch is gone).
- Board card **KLN-88** added in Done (housekeeping only). No product code changed. Version is still **0.25.8**.
- Board file: `~/Documents/Kiln/KilnBoard.kboard`. It is the file the Board module is linked to (see `~/.local/share/kiln-native/prefs.json`). I edited the zip with Python (`zip` is not installed). Backup of the earlier copy was in the old session scratchpad and may be gone.

## Open questions for the owner
- They said "you have to also update the board". I only added the KLN-88 card. They did not say what else they wanted on the board (new cards from the handover? moving cards?). Ask.
- The `no-testing` memory says skip verification runs. CLAUDE.md and the handover describe a windowless harness. Working reading: never launch the GUI, do not run extra verification unprompted. Confirm with the owner.

## Next steps
- Owner QAs 0.25.x in the real GUI (QA card on the board).
- Add a card for every change or bug the owner mentions. Reply "done". Do not fix unless told.
- Open work is on the board. C# is tentative: do not start.
