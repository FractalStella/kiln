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

## KilnText (text templates)
Lines that adapt to the game's state. Dialogue and choices fill them in by themselves; call `KilnText.render(text, ctx)` anywhere else.
- `{gold}` a value: the call's own `ctx` first, then KilnSave variables, flags and switches.
- `{they:hero}` `{them:hero}` `{their:hero}` `{theirs:hero}` `{themself:hero}` pronouns of whoever the variable `hero` holds (`she`, `he`, `they`, `it`); `{They:hero}` capitalises.
- `{is:hero}` `{are:hero}` `{was:hero}` `{has:hero}` `{does:hero}` verbs that agree; `{s:hero}` gives "s" for she/he/it and nothing for they: `run{s:hero}`.
- `{if gold >= 10}..{elif met}..{else}..{end}` blocks, nested as deep as needed. Conditions: `name`, `not name`, `==`, `!=`, `>`, `>=`, `<`, `<=`, `item:key >= 2`, joined with `and` / `or`.
- `{#coins:coin|coins}` plural by the number in a variable (uses KilnI18n.tn when installed).
- `{~red|green|blue}` one of the options at random. `\{` and `\}` are literal braces.
- `KilnText.lint(text, ctx)` lists unclosed blocks, stray `{end}` and unknown values. Unknown tags stay in the text as they were written.
