# Overnight 2026-11-25 (owner away, work non-stop, notify via ntfy)
Rules from the owner: finish everything mentioned, find new issues, run a Godot game and a Kiln game and make them look and behave the same (input too), make the engine light and fast (low-end PCs), UI must stop looking AI-made (no side panel for everything, Apple-like clarity), Home bricks alignment (some left, some centred), use agents sparingly, vault as shared brain, ntfy progress, DONE ping at the end.

## Queue (tick when done; add findings below)
- [ ] A. Game in its OWN process (Godot semantics): kiln_host game mode. Fixes autoload/edit-scene mixing, looks, input offset, freezes, perf isolation.
- [ ] B. Parity harness: same project run plain (reference) vs Kiln game process, compare frames and input responses.
- [ ] C. Scene view performance: adaptive resolution while flying, cheaper editor view settings, capture pacing, low-end profile (see forks: Redot, Blazium).
- [ ] D. UI redesign pass: de-AI the look (home bricks alignment first), fewer side panels.
- [ ] E. Resize responsiveness checks (800x560 to 2560x1440) on every screen.
- [ ] F. Find missing editor features (workflow audit), fix.
- [ ] G. Wallpapers: 10 slots + PSD done (tools/wallpaper_psd.py), customize module done.

## Findings
