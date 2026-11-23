# Kiln Engine UX: its own engine, not a Godot skin (2026-11-23)

The user's order: 100% coverage of the ORIGINAL plan ([[Engine]]), and Kiln must be appealing for its own features and workflow. Godot is hidden machinery.

## Rule for every screen
Ask: would this screen exist if Godot did not? If it is Godot's panel with a new colour, replace it with a Kiln idea (Cast · Moments · Flow · Ledger · Fire · Anvil, heat = state).

## The shell: a rail of stations (no Godot docks on the home screen)
| Station | What it is | Replaces (Godot) |
|---|---|---|
| **Forge** | project home: heat gauge, Fire button, what is hot, cards for every station | Project manager + nothing |
| **Cast** | character cards: portrait, outfits, expressions, voice bank, stats | scripts/resources you wire by hand |
| **Moments** | CGs, H-scenes, cutscenes as cards with variants, tags, tier, censor class | scenes + AnimationPlayer glue |
| **Flow** | story map: events, moments, maps, dialogues as a graph you click into | nothing (no equivalent) |
| **Ledger** | the Wall: every moment lit or dark, filters, problems; generates gallery, filters, builds | nothing |
| **Fire** | crucibles (build profiles) + gauge + history + store art checks | Export dialog |
| **Stage** | scene workshop: Parts (tree), Traits (inspector), Library (files), Timeline | Scene/Inspector/FileSystem docks |
| **Code** | Ember IDE: files, editor, problems, debugger | Script editor |
| **Systems** | kits (saves, dialogue, maps, VN, gacha, online, achievements, touch, i18n), input, autoloads, layers | Project settings, add-ons |
| **Anvil** | the live game; hot reload keeps state; hammer pulse on reload | Play button + remote tree |

## Heat = state
A file changed after the last Fire is *hot*: its station glows on the rail, it is listed on the Forge, tiles on the Wall show it. Fire cools everything. The header gauge fills with how much is hot.

## Words
Parts not Nodes, Traits not Inspector, Library not FileSystem, Wiring not Node tab, Anvil not Play, Fire not Export, Cast not Resources. No UI text says Godot.

## Always-open rule
Every station works without the others; Stage and Code are for people who want to go deep, the rest is the daily loop.
