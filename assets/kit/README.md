# Kiln Kit

Game systems made by Kiln, written in plain GDScript. They live in your project, so it still opens in Godot.

| Autoload | What it does |
|---|---|
| KilnSave | save slots with thumbnails, autosave, migrations, settings, and the shared game state (switches, variables, items) |
| KilnUI | text box with typewriter, name and portrait, choices, backlog, auto/skip, fades, shake, toasts |
| KilnEvents | runs command lists (text, choices, switches, variables, conditions, loops, warps, sounds...) |
| KilnMaps | map changes with fade, spawn points, camera limits |
| KilnHub | cast, moments, the unlock ledger, build profile (content filters, censor variants) |

Nodes: `KilnEvent` (Area2D), `KilnPlayer`, `KilnWarp`, `KilnSpawn`, `KilnGallery`.
Edit cast, moments, events and build profiles in Kiln (Engine > Kits & Hub). Data is stored as JSON in `res://kiln/` and `res://events/`.
