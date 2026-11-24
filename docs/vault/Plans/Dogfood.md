# Dogfood: make a small game in Kiln through the real UI (2026-11-24)

Owner brief: make a simple game from scratch using the modules and the Engine, driving the real UI (not the harness). Report every hiccup. Game-breaking hiccup: fix it. Anything else: write it here.

## The game: "Kiln Keeper"
2D top-down. Move the keeper with WASD, collect 5 embers, avoid one wandering slag blob, talk to an old smith (dialogue) who explains the goal, win screen when all embers are in the furnace.
Modules touched: Pixel (keeper, ember, slag, smith sprites), Tiles (floor/wall tileset), Level (the room), Audio/Foley (pickup + hit sounds), Story (smith dialogue), Fonts (UI font, optional), Engine (scene, Ember scripts, play), Fire/Build (export).

## Method
- Drive the real Kiln window with synthetic input; screenshots with `grim`; windows with `hyprctl`. Needs `ydotool` (see Tooling). Run Kiln on DP-2 (1920x1080) only; check `hyprctl monitors` first; never disturb fullscreen apps on DP-3.
- Rule: game-breaking = cannot continue, data lost, crash, game does not run. Fix it in the same turn, rebuild, reinstall, continue. Everything else goes in the table.
- Each row: step, module, what happened, severity (breaker / major / minor / polish), suggested fix, status.

## Tooling status
- `grim`, `slurp`, `hyprctl`, `wl-copy` present. `/dev/uinput` already grants user rw (ACL).
- MISSING: an input injector. `sudo pacman -S ydotool`, then `ydotoold &` as the user (no root needed because of the ACL). Fallback: dotool (AUR).

## Hiccup log
| # | Step | Module | What happened | Severity | Fix idea / done | Status |
|---|---|---|---|---|---|---|
