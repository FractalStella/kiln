# Overnight 2026-11-25 (owner away, work non-stop, notify via ntfy)
Rules from the owner: finish everything mentioned, find new issues, run a Godot game and a Kiln game and make them look and behave the same (input too), make the engine light and fast (low-end PCs), UI must stop looking AI-made (no side panel for everything, Apple-like clarity), Home bricks alignment (some left, some centred), use agents sparingly, vault as shared brain, ntfy progress, DONE ping at the end.

## Queue (tick when done; add findings below)
- [x] A. Game in its OWN process (Godot semantics): kiln_host game mode. Fixes autoload/edit-scene mixing, looks, input offset, freezes, perf isolation.
- [x] B. Parity harness (e2e_kiln_runs_a_game_exactly_like_plain_godot): same project run plain (reference) vs Kiln game process, compare frames and input responses.
- [ ] C. Scene view performance: adaptive resolution while flying, cheaper editor view settings, capture pacing, low-end profile (see forks: Redot, Blazium).
- [ ] D. UI redesign pass: de-AI the look (home bricks alignment first), fewer side panels.
- [ ] E. Resize responsiveness checks (800x560 to 2560x1440) on every screen.
- [ ] F. Find missing editor features (workflow audit), fix.
- [ ] G. Wallpapers: 10 slots + PSD done (tools/wallpaper_psd.py), customize module done.

## Findings
- 2026-11-25 Root cause of "most projects do not launch / freeze / previously freed": the game ran inside the editor process. Autoloads were created by the engine at host start and kept running in edit mode; group lookups found edit-scene nodes (scripts off). Fix: KILN_GAME=1 game mode in kiln_host.cpp (plain Main::start, root window captured, stdin input via Input.parse_input_event, gsize/gpause commands), Host::start_game, Engine.game_host. In-process play remains behind KILN_GAME_INPROC=1.
- With a live remote debugger the engine does NOT print script errors to stderr (routed to the debugger channel); the game now attaches the debugger only when breakpoints or "break on errors" are set; script syntax is checked with the plain engine (--check-only) before Play (check_scripts).
- Dbg listener now accepts every new game connection (it accepted only the first before).
- Input in game mode must go through Input::parse_input_event (viewport push_input does not update polling state).
- Perf: scene view pixel budget (Fast 0.6M / Balanced 1.8M / Sharp), 3D scale 0.6 while the camera moves (host), cheaper view settings (no MSAA/TAA/debanding, LOD bias, small shadow atlas). Customize > Speed.
- Parallel `cargo test -- --ignored` runs interfere (engine processes + shm); always use tools/e2e.sh (test-threads=1).
