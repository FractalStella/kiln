# Overnight 2026-11-25 (owner away, work non-stop, notify via ntfy)
Rules from the owner: finish everything mentioned, find new issues, run a Godot game and a Kiln game and make them look and behave the same (input too), make the engine light and fast (low-end PCs), UI must stop looking AI-made (no side panel for everything, Apple-like clarity), Home bricks alignment (some left, some centred), use agents sparingly, vault as shared brain, ntfy progress, DONE ping at the end.

## Queue (tick when done; add findings below)
- [x] A. Game in its OWN process (Godot semantics): kiln_host game mode. Fixes autoload/edit-scene mixing, looks, input offset, freezes, perf isolation.
- [x] B. Parity harness (e2e_kiln_runs_a_game_exactly_like_plain_godot): same project run plain (reference) vs Kiln game process, compare frames and input responses.
- [x] C. Scene view performance: adaptive resolution while flying, cheaper editor view settings, capture pacing at display refresh (flying 50-66 -> 105 fps), low-end profile, Play starts in 0.8 s.
- [~] D. UI redesign pass: Home bricks aligned, smaller default docks (bigger viewport), slimmer grips, even Home cards, tighter tabs, Play button on empty Game tab, build-profile empty state. Not done: stacked tab docks, summoned inspector.
- [x] E. Resize responsiveness checks (800x560 to 2560x1440) on Home and the Engine stations (overlap and usability tests).
- [~] F. Missing features found and fixed: wiring pickers, folder move, script hot reload, remote tree/inspector/edit of the running game, Select mode, conditional breakpoints, evaluate while paused, bracket auto-close, cursor shapes and images, game focus events, display server parity, missing-file warning.
- [ ] G. Wallpapers: 10 slots + PSD done (tools/wallpaper_psd.py), customize module done.

## Findings
- 2026-11-25 Root cause of "most projects do not launch / freeze / previously freed": the game ran inside the editor process. Autoloads were created by the engine at host start and kept running in edit mode; group lookups found edit-scene nodes (scripts off). Fix: KILN_GAME=1 game mode in kiln_host.cpp (plain Main::start, root window captured, stdin input via Input.parse_input_event, gsize/gpause commands), Host::start_game, Engine.game_host. In-process play remains behind KILN_GAME_INPROC=1.
- With a live remote debugger the engine does NOT print script errors to stderr (routed to the debugger channel); the game now always attaches the debugger (errors are forwarded to the Output; the editor engine no longer takes the connection); script syntax is checked with the plain engine (--check-only) before Play (check_scripts).
- Dbg listener now accepts every new game connection (it accepted only the first before).
- Input in game mode must go through Input::parse_input_event (viewport push_input does not update polling state).
- Perf: scene view pixel budget (Fast 0.6M / Balanced 1.8M / Sharp), 3D scale 0.6 while the camera moves (host), cheaper view settings (no MSAA/TAA/debanding, LOD bias, small shadow atlas). Customize > Speed.
- Parallel `cargo test -- --ignored` runs interfere (engine processes + shm); always use tools/e2e.sh (test-threads=1).


## Godot vs Kiln audit (2026-11-25)
- Pixels: tools/parity.sh 2d and 3d give 0 differing pixels at the same window size (2D canvas draw + text + polygon; 3D with sun shadows, MSAA, sky, glow, tonemap).
- Timing: 4 s of play = 240 physics ticks in both; process frames 577 (Kiln) vs 573 (Godot, 144 Hz screen) after the pacing fix (host gfps, display refresh from hyprctl or KILN_GAME_HZ).
- Audio: same driver (PulseAudio), same devices and mix rate. DisplayServer.get_name() is "kiln" (Godot: X11/Wayland), dpi reported as 96.
- Logs: StickAndBees, LowEffortJam26, KilnKeeper print no errors or warnings in Kiln or headless Godot.
- Scripts hot reload while playing works in process mode (greload). Remote scene tree and inspector of the running game now work in process mode through the debugger.
- DisplayServer parity (2026-11-25): the Kiln display server used to report window mode MINIMIZED, no screens (0x0, refresh -1), no clipboard, constant 1280x720 window size and ignored fullscreen. Now: windowed, one screen sized like the game window, real refresh rate (KILN_HZ), working in-game clipboard, correct window_get_size (follows the pane), and a game's fullscreen request maximises the Game pane (marker WINDOWMODE). Still different: screen is the pane not the monitor; custom cursors, touch, IME, multi-window.
- Frame time parity (3D lit scene, 5 s): Kiln avg 6.96 ms p99 6.95 max 19; plain Godot avg 7.04 p99 8.73 max 65
