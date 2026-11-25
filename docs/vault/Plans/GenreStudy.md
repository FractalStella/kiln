# Genre study (2026-11-25): could Kiln make ten popular adult games?

Purpose: find engine gaps against Unity and Godot. Feature-level only. Engine facts marked (v) were confirmed by a web search, (m) are from memory and unverified. Kiln state comes from [[Gaps]], [[Kit]], [[Characters]], [[Rig]].
Verdict key: yes = buildable now with the kits and Ember; mostly = buildable, a few systems to write; partly = a core system is missing; no = a headline feature cannot be done.

| # | Game | Engine | What it is built from | Verdict | Blocked by |
|---|---|---|---|---|---|
| 1 | Summertime Saga | Ren'Py (v) | Branching VN plus a sandbox town map, many characters, quests, inventory, stats, free builds with Patreon-funded updates | mostly | G7 time and schedules, G6 inventory/shop, G9 branch graph, G11 gallery |
| 2 | Being a DIK | Ren'Py or Unity (sources disagree) | Long branching VN, love-point variables, many choices, rendered sprites, voice-less | yes | G9 branch graph, G11 gallery |
| 3 | HuniePop / HuniePop 2 | Unity (v, first game) | Match-3 puzzle fused with a dating sim, gifts and shops, stamina, layered 2D characters with expressions | mostly | G10 puzzle kit, G6 inventory/shop, G4 lip-sync |
| 4 | Honey Select 2 / Koikatsu | Unity, C# plugin modding via BepInEx (v) | Deep 3D character creator, clothing and hair, posing and animation scenes, physics, a large mod ecosystem | no | G1 character depth, G2 secondary motion, G12 mod loading, G16 sequencer |
| 5 | Corruption of Champions / Trials in Tainted Space | Flash then web (m) | Text RPG, enormous flag state, templated text that adapts to the player's body and choices, turn-based combat | partly | G8 text engine, G5 battle kit, G7 time |
| 6 | Lilith's Throne | Java (m) | Text RPG, procedural NPC generation, inventory and equipment, adaptive descriptions, combat | partly | G8 text engine, G5 battle kit, G6 inventory |
| 7 | Monster Girl Quest | RPG Maker (m) | RPG with a story, turn-based battles with status effects, scenes on defeat | partly | G5 battle kit, G11 replay |
| 8 | Rance series | Custom Alicesoft engine (m) | Strategy map plus dungeon RPG plus CG-heavy VN, big gallery | partly | G5 battle kit, G7 schedules, G11 gallery |
| 9 | Subverse | Unity (m, unconfirmed) | Fleet management plus action combat, animated 3D scenes with voice and cameras | partly | G1, G4 lip-sync, G16 sequencer, G5 |
| 10 | A Nutaku-style gacha | Unity with Live2D or Spine (m) | Collect-and-level gacha, animated 2D characters, banners and pity, online shop, mobile | no | G3 Live2D/Spine, G14 live-ops, G15 mobile, G13 platform |

## The gaps, by how many games need them

| ID | Gap | Games | Unity / Godot today | Size |
|---|---|---|---|---|
| G5 | Battle and RPG kit: troops, skills, status effects, defeat events, enemy database | 5,6,7,8,9,10 | Both: plugins and asset store kits; RPG Maker has it built in | L |
| G11 | Gallery and replay: music room, scene replay with outfit choice, locked silhouettes, unlock-all | 1,2,7,8 | Plugins; Ren'Py has a gallery | M |
| G6 | Inventory, equipment, shop and crafting UI plus event commands | 1,3,6 | Plugins on both | M |
| G7 | Calendar, time of day, NPC schedules, quest journal, relationship stats | 1,5,8 | Plugins on both | M |
| G8 | Text engine: templates with variables, pronouns, plurals, conditionals; flag explorer, coverage report, dead-branch finder, search by text | 2,5,6 | Ink, Yarn Spinner, Dialogic on both | M |
| G9 | Narrative graph: one overview of Story and Event branches, shared variables between Story and Save | 1,2 | Dialogic, Ink editors on both; Ren'Py via flowchart tools | M |
| G4 | Lip-sync and expression driven by voice lines, for 2D layers and 3D blendshapes | 3,9 (and every voiced game) | Live2D and 3D plugins, Unity and Godot addons | M |
| G16 | Cutscene sequencer with camera, voice, subtitles and poses on a timeline | 4,8,9 | Unity Timeline; Godot AnimationPlayer | M |
| G1 | Character creator depth: face morphs, fingers, layered clothing, accessories, textures, presets, hair beyond six blocks | 4,9 | Unity asset store creators; Godot addons | L |
| G2 | Secondary motion: spring bones, jiggle, cloth for 3D and 2D | 4,9 | Godot 4.4 has a spring-bone node (m); Unity asset store | M |
| G3 | Live2D and Spine runtimes (import and play) | 10 (and many VNs) | Unity: official Live2D SDK and Spine runtime; Godot: official Spine runtime, community Live2D | L |
| G14 | Live-ops for gacha: banner schedules, shared pity, shop and purchase flow, websockets, TLS, admin UI | 10 | Unity IAP and live services; Godot via addons | L |
| G15 | Mobile: Android signing and export tested, iOS, touch on a real phone, low-end performance | 10 | Both ship mobile | M |
| G10 | Puzzle and board kit: grid, swaps, cascades, scoring | 3 | Plugins | S |
| G12 | Mod loading: runtime packs from a folder or zip, a mod API, Workshop | 4 (and 1,6 communities) | Godot loads packs; Unity asset bundles; both need glue | M |
| G13 | Platform: Steamworks (achievements, cloud, workshop), Patreon posting, store packaging beyond a zip, code signing | all that ship on stores | GodotSteam and Steamworks.NET | L |
| G17 | Localisation at scale: export and import for translators, UI and .kdlg strings, machine translation | 2,5,6 | Both have translation systems | M |
| G18 | Asset pipeline for hundreds of CGs: batch import presets, atlas packing, streaming, compression | 1,2,8 | Both | M |

## Where Kiln is already ahead or level
- Content filters, censor variants per moment and a Fire profile that leaves tagged content out of a build (Kit: KilnHub, Fire). Not common in other engines.
- Cast, Moments and Ledger make an unlock registry with a warning for content nobody can reach.
- Saves with slots, thumbnails, migrations and encryption; localisation with CLDR plurals, RTL and pseudo-language.
- RPG-Maker-style events with conditions, loops and labels; VN commands with rollback and skip-read.
- Because Kiln runs Godot, a game can drop to GDScript or Ember for anything the kits do not cover.

## Suggested order
1. G5 battle kit, G6 inventory/shop, G7 time and schedules: the three that unblock the most games.
2. G8 text engine and G9 narrative graph: the writers' tools, and they make VN and text games comfortable.
3. G11 gallery, G4 lip-sync, G10 puzzle kit: smaller, high visibility.
4. G3 Live2D/Spine, G16 sequencer, G1/G2: the big ones for 3D and gacha.
5. G12, G13, G14, G15, G17, G18: platform and scale work.

## Status after the build pass (2026-11-25, evening)
Everything that Unity, Godot or RPG Maker/Ren'Py ship built in was done as kits or editor tools; see the gap lines in [[Gaps]] for what is left in each.

| ID | What was built | Where |
|---|---|---|
| G5 | KilnBattle | assets/kit/battle.gd |
| G6 | KilnItems | assets/kit/items.gd |
| G7 | KilnTime, KilnQuests, KilnRelations | assets/kit/time.gd, quests.gd, relations.gd |
| G8 | KilnText | assets/kit/text.gd |
| G9 | Story variables shared with the save; variables and search panel | events.gd, engine/flags.rs |
| G11 | Gallery silhouettes, options, image viewer, unlock-all, music room | gallery.gd, music_room.gd, hub.gd |
| G4 | KilnLipSync, VN speaking portraits | lipsync.gd, vn.gd |
| G16 | KilnCutscene | cutscene.gd |
| G2 | KilnJiggle (wobble node and spring-bone chains) | jiggle.gd |
| G12 | KilnMods | mods.gd |
| G17 | PO/POT, more extraction, coverage | engine/po.rs, studio.rs |
| G18 | Pictures tool | engine/pictures.rs |

## Future ideas: plugins and third-party runtimes (not built, on purpose)
Other engines get these from plugins, the asset store or paid SDKs, so they are saved here for later rather than built into Kiln now.
- G1 Character creator depth (face morphs, fingers, layered clothing, accessories, hair strands): Unity asset-store creators and Godot add-ons. Candidate: a Characters "parts pack" format that mods and plugins can add to.
- G3 Live2D and Spine runtimes: official SDKs with their own licences (Live2D Cubism SDK, Spine runtime). Candidate: a plugin slot in Kiln that loads a runtime and exposes a node.
- G10 Puzzle and board kit (match-3 grid, swaps, cascades, scoring): only plugins in Unity and Godot. Candidate: a template pack of mini-game kits.
- G13 Steamworks (achievements, cloud, workshop), Patreon posting, store packaging, code signing: GodotSteam and Steamworks.NET are plugins. Candidate: a platform plugin interface with Steam first.
- G14 Gacha live-ops (banner schedules from a server, shared pity, purchase flow, admin UI): Unity IAP and live services are packages. Candidate: extend KilnOnline into a live-ops plugin.
- Also from this pass: a Workshop client for KilnMods, machine translation for the Text tab, Live2D-style mesh deformation without the SDK, an asset-store style marketplace for kit data packs.
