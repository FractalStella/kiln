# Engine: Kiln as a full game engine (2026-11-23)

> **Superseded in part (2026-11-23 evening):** the owner wants a general-purpose engine, an alternative to Godot and Unity, blank by default. The Cast, Moments, Flow, Ledger, Fire, Anvil workflow below is no longer the core product; those features are optional packages. See [[Instructions]] "The point". The route (D, Godot inside, own panels, own language) and the feature checklist still stand.

Status: user wants a general-purpose engine (Godot/Unity breadth), genre tools as extras. That rules C out as the main path. New recommendation: **D · Kiln with Godot inside (LibGodot)**, awaiting confirmation.

## What the user wants
- Kiln becomes a complete game engine: everything needed to make a game from start to finish.
- No outside software: anything you would normally open another program for becomes a Kiln module (next up: ProjMan).
- Modules work on the project's assets directly: save a 2D rig and it is in the game.
- Web (WebGL) is first-class; shaders, 2D and 3D all matter.
- Built for NSFW game work: VNs, CG scenes, galleries, rigs, gacha, made fast and repeatably.
- Two editions: **Kiln Studio** (modules only) and **Kiln Engine** (modules + engine).
- Hot forge / sci-fi smithy look, with a more creative UX.
- C# preferred (the user knows C# and GDScript); Rust is open for consideration.

## Facts behind the choice (checked 2026-11-23)
- Godot 4.7 (stable): C# **cannot** export to web yet. There is a prototype; 4.8 is a guess with no date. Godot web builds use the WebGL 2 Compatibility renderer.
- Bevy 0.20 (Oct 2026): no official editor yet. Breaking release about every 4 months. Rust only.
- Fyrox 1.0 (Mar 2026): stable, has an editor, exports to wasm. Small team with little funding.
- Outside Unity, no engine gives you C# on the web today.
- Kiln today: 57k lines of Rust in about 30 modules, wgpu (can target WebGPU and WebGL 2), and a split build (`modules/*`) that already makes editions cheap. Game-side pieces exist as authoring tools: Scenes (VN player), Story (dialogue + runner), UI, Level, Tiles, Rooms, Database, Playtest, Audio/DAW/Studio, Shaders, Particles, Rig. Today they export to Godot or Unity; nothing runs games on its own yet.

## The three routes

### A · Kiln on Godot (fork)
Fork Godot (MIT) as "Kiln Engine". The game runtime, physics, UI, export templates and debugger all come from Godot. Kiln modules become editor screens inside it.
- Game code: GDScript; C# on desktop only until Godot ships C# web export.
- Web: Godot's web export, WebGL 2 only.
- Big cost: Kiln's module screens are egui (Rust) and Godot's editor is its own UI, so every module screen has to be rebuilt in Godot's UI. That is roughly the whole user-facing half of Kiln. The forge look is also limited by Godot's theming.
- Editions: Studio stays the Rust app and Engine becomes the Godot fork, so two codebases that drift apart.
- Upkeep: merge every Godot release into the fork.
- Credits: Godot's MIT notice plus its third-party list in About (Godot already ships that screen).
- Fastest route to "every engine feature exists". Slowest route to "Kiln feels like one program".

### B · Kiln on Bevy (Rust engine underneath, Kiln as its editor)
Bevy (MIT/Apache) runs the games and Kiln becomes the editor Bevy lacks. Both use wgpu, so shader and GPU code carries over.
- Game code: Rust only (Bevy's ECS style). No C#, ever.
- Web: yes (WebGL 2 / WebGPU).
- Cost: Kiln's own renderers (rig, liquid, screen FX) have to be ported into Bevy's render graph. Every Bevy release breaks things, and that bill comes every few months.
- Editions: easy, one codebase with features on or off.
- Saves you writing the ECS, asset loading, input and audio plumbing. Everything NSFW-specific still has to be built.

### C · Kiln Native Engine (own engine, grown from kiln-rs) ← recommended
Add a runtime player (`kiln-play`, desktop + wasm) that runs a Kiln project directly. Proven crates do the commodity parts: Rapier for physics (MIT/Apache, runs on wasm), cpal/web audio, and others listed in third_party.txt. These are libraries compiled in, not outside software.
- Game code: most NSFW game logic is data (Flow, Moments, Ledger, below), so it needs no code. For custom gameplay: **Ember**, a small C#-flavoured script language interpreted by Kiln. It runs on the web and hot-reloads. Rust is for heavy systems. Kiln already has two small languages (dialogue `expr.rs`, screen FX `lang.rs`) to grow from.
- Web: wgpu → WebGPU with a WebGL 2 fallback.
- Editions: Cargo features on the existing split build. Studio = today's Kiln; Engine = Studio + engine screens + runtime.
- No outside software: fits fully, one program with one look.
- UX freedom: total. The forge look carries straight through.
- Risk: the size of the job. Godot took a team ten years. We don't chase Unreal parity; we build in the order your games need (phases below), so you can ship a web VN early and gameplay systems come later.

| | A Godot fork | B Bevy | C Kiln Native |
|---|---|---|---|
| Full engine features on day 1 | ✅ | 🟡 | ❌ grows by phase |
| One program, one look | ❌ two UIs | 🟡 | ✅ |
| Kiln modules inside the engine | rebuild all UIs | ✅ | ✅ |
| Web | WebGL 2 | ✅ | ✅ |
| C#-like game code on web | ❌ (not yet) | ❌ Rust | 🟡 Ember (C#-flavoured) |
| Editions from one codebase | ❌ | ✅ | ✅ |
| Upkeep tax | Godot merges | Bevy breakage | only our own code |
| Time to a shippable web VN/CG game | medium | long | **short** (phase 1) |
| Time to a general 2D/3D action game | **short** | medium | long |

Why C: your requirements are one program, no outside software, two editions, a custom forge UX, web first, and NSFW-specific speed. C meets all of them; A fails three and B fails the C# wish and adds churn. A's big advantage, a ready-made general-purpose runtime, matters least for VN/CG/gallery/gacha games, which is where you'd ship first.
Pick A instead if you mostly want 3D action or physics-heavy games soon and accept two UIs.

## Rust vs C#: what it looks like
Same feature: unlocking a CG while respecting a censored build, then granting a gacha reward.

```csharp
// C#
public record Cg(string Id, HashSet<string> Tags);
public abstract record Reward;
public record CgReward(string Id) : Reward;
public record Gems(int Amount) : Reward;

public class Gallery {
    readonly HashSet<string> unlocked = new();
    public bool Unlock(Cg cg, Settings s) {
        if (cg.Tags.Contains("explicit") && s.Censored) return false;
        return unlocked.Add(cg.Id);
    }
}

void Grant(Reward r) {
    switch (r) {
        case CgReward c: gallery.Unlock(db.Cg(c.Id), settings); break;
        case Gems g: wallet.Gems += g.Amount; break;
    }
}
```

```rust
// Rust
pub struct Cg { pub id: String, pub tags: HashSet<String> }
pub enum Reward { Cg(String), Gems(u32) }

#[derive(Default)]
pub struct Gallery { unlocked: HashSet<String> }
impl Gallery {
    pub fn unlock(&mut self, cg: &Cg, s: &Settings) -> bool {
        if cg.tags.contains("explicit") && s.censored { return false; }
        self.unlocked.insert(cg.id.clone())
    }
}

fn grant(r: Reward, g: &mut Game) {
    match r {
        Reward::Cg(id) => { g.gallery.unlock(&g.db.cg(&id), &g.settings); }
        Reward::Gems(n) => g.wallet.gems += n,
    }
}
```

What feels familiar: structs ≈ classes without inheritance, traits ≈ interfaces, `match` ≈ `switch` expressions, generics, iterators ≈ LINQ (`.iter().filter().map()`), `Option` ≈ nullable, `Result` ≈ exceptions you must handle.
What bites a C# dev:
- **Ownership.** You can't hold a reference to an enemy and change the world at the same time (`player.target.hp -= 5` style graphs). You keep IDs or handles instead and look things up. This is about 80% of the learning curve.
- `&mut` vs `&` everywhere; `.clone()` when you need a copy.
- No null, no exceptions, no GC: memory is freed deterministically.
- Compiling is slower than C#, and there is no easy hot reload.
Verdict: reading Rust will feel close to modern C#. Writing gameplay in it is slower than C# or GDScript. That's why route C gives you Ember for game code, and Rust stays inside Kiln (which AI writes).

## Feature checklist: start → finish
✅ Kiln has it · 🟡 authoring exists, no runtime · ❌ missing.

Project & pipeline
- 🟡 Project folder + asset database with stable IDs, import/reimport on change, dependency tracking, search (Library/Assets)
- ❌ Hot reload into the running game ("edit while playing")
- 🟡 Text-based, git-friendly files; ❌ built-in version control (history, diff, revert)

Scenes & logic
- 🟡 Scene tree with nodes, instancing/prefabs, variants/inheritance, signals/events, groups (Scenes is VN-only today)
- ❌ Script editor with autocomplete, console, breakpoints, profiler
- 🟡 Node/visual logic (Story graph); ❌ state machines / behaviour trees, pathfinding

2D
- ✅ Rig (skinning, mesh, bone physics, liquids, masks), Paint, Pixel, Tiles, Particles
- ❌ Runtime: sprites/atlases, 9-slice, tilemap runtime, 2D lights/shadows, parallax, cameras, 2D physics (Rapier)

3D
- ✅ Model, Animate, Level, Rooms, Pose, Texture/Shaders
- ❌ Runtime renderer for games: PBR, lights/shadows, skinned meshes, blendshapes, IK, LOD, post FX, decals, 3D physics

Animation & cinematics
- ✅ Rig timeline/curves, 🟡 Animate
- ❌ Animation state machines/blend trees, tweens, cutscene timeline driving everything (camera, audio, dialogue, FX)

Audio
- ✅ Authoring: Audio, DAW/Tracker, Studio (voice), Foley
- ❌ Runtime: buses/mixer, spatial, streaming, music transitions, voice per line, web audio unlock

UI, text, input
- ✅ UI designer, Fonts; ❌ UI runtime (focus, gamepad navigation, rich text, themes)
- ❌ Localization (string tables, CJK fonts, CSV round trip), input actions + rebinding + gamepad + touch

Game data & saving
- ✅ Database (tables); ❌ typed game data (items, characters, drop tables), save system (slots, thumbnails, autosave, versioning)

Build & ship
- ❌ Export: web (small wasm, Brotli, loading screen, no-threads mode for itch), Windows/Linux/macOS, Android; icons, splash, version stamping
- ❌ Store bits: Steam achievements/cloud, crash reports, opt-in analytics, patches/DLC, mod folder
- 🟡 Production: Playtest (bug reports), Board, Notes, Mind; ❌ ProjMan module (tasks, milestones, releases)

## NSFW-specific features
Drawn from how these games are usually built: Ren'Py VNs, RPG Maker H-RPGs with recollection rooms, Live2D/Spine animated scenes, Koikatsu/VaM-style 3D posing, Nutaku/Erolabs gacha. This list comes from known genre conventions, not a fresh web crawl (that saved tokens).
- **VN core:** text box, name tags, typewriter, auto, skip-read-only, rollback, backlog with voice replay, save/load with thumbnails, choices/flags/routes, transitions, sprites layered as pose + outfit + expression, blink/lip flap, quick menu, settings (text speed, per-character voice volume).
- **H-scene player:** looping animation stages, speed control, auto-advance, click/drag interaction zones, angle/camera variants, x-ray/cross-section inset, fluids (Rig liquids ✅), overlays (sweat, blush, tears), clothing states, meters, voice banks by intensity with no-repeat randomising, synced SFX, idle breathing.
- **Gallery / recollection:** built automatically from the content list; unlock rules, locked silhouettes, variant picker, scene replay with outfit choice, music room, voice room, completion %, unlock-all for patrons.
- **Content controls:** content tags plus player filters (skip what you don't want), censor modes (mosaic, bars, light) per build, age gate, safe/streamer mode, panic key.
- **Distribution:** build profiles per store. Steam usually needs a censored build plus a separate patch; DLsite/Fanza need mosaics for the Japanese market; itch/web; Patreon/SubscribeStar early-access tiers. Changelogs and demo builds.
- **Gacha:** currencies, banners with published rates, pity/spark, duplicates → upgrades, daily login, stamina, events. Real-money gacha needs a server for anti-cheat and has legal limits (Belgium bans paid loot boxes; Japan bans "kompu gacha"; China requires published odds). Offline gacha is fine for single-player.
- **Characters:** affection/relationship stats, schedules, wardrobe, character creator (sliders, morphs), Pose.
- **Localization:** JP/EN/CN common; CSV export for translators; machine-translation draft pass.

## The Kiln workflow: Cast · Moments · Flow · Ledger · Fire
An original workflow, built around how adult games are actually made. Everything is authored once and used everywhere.
1. **Cast:** every character is one asset, a "character card". It holds the 2D rig and/or 3D model, outfits and states, expressions, voice bank (Studio), name style, and stats (affection and so on). Modules write into the card, and everything else references it.
2. **Moments:** the atomic content piece: a CG with variants, an H-scene (stages, loops, speed, interactions, x-ray, fluids, voice and SFX tracks, camera), or a short cutscene. You author it once on a timeline, and it plays in the story, in the gallery, as a replay, as a gacha reward or as a Patreon preview without extra work.
3. **Flow:** the game's story and logic graph: VN script (text-first, live preview), choices, flags, routes, conditions; it calls Moments and gameplay Scenes (node trees for 2D/3D gameplay, Godot-style). Ember scripts hang off nodes when data isn't enough.
4. **Ledger:** every Moment, CG, outfit, voice line and track is registered automatically with an unlock rule, content tags, censor class, rarity and tier. Gallery, music room, achievements, gacha pools, content filters and censored builds are all generated from the Ledger. You never wire a gallery by hand.
5. **Fire:** build profiles = platform + content-tag filter + languages + tier. One "Fire" press builds web/itch, Steam (censored + patch), DLsite (mosaic), Patreon tier and demo builds, each with a changelog.
- **Anvil:** the game runs live in a window while you edit; any module save hot-reloads into it with game state kept.

## Look: hot forge, sci-fi smithy
Keep the warm forge identity (the grey restyle was rejected) and make the heat mean something:
- **Heat = state.** Changed assets glow ("hot") until a build bakes them, then cool to iron. Errors show as cracks in the metal; warnings as embers.
- **Fire** is the primary action: a temperature gauge climbs while the build runs, and each build profile is a crucible.
- **Ledger wall:** a forge wall of content tiles (locked ones dark, unlocked ones lit) that doubles as a preview of the in-game gallery.
- **Anvil** is the game view; hammer strikes (subtle) confirm a hot reload.
- Sci-fi layer: thin HUD lines, mono numerals, plasma-blue accents only for live/running state, against ember orange for authoring.

## Editions
- **Kiln Studio:** today's modules plus their Godot/Unity exports. For artists and devs who keep their own engine.
- **Kiln Engine:** Studio + Cast/Moments/Flow/Ledger/Fire + Anvil + runtime export.
One codebase with a Cargo feature `engine`, built on the existing split build.

## Phases (if C)
0. Edition split (`engine` feature), Brain ✅, project format v2 (Cast/Moment/Ledger asset types).
1. `kiln-play` runtime (desktop + wasm): VN + Moments + Gallery/Ledger + save/load + settings, and a web export. **First shippable NSFW web game.**
2. Anvil live reload, localization, Fire build profiles + censorship, content filters.
3. Gameplay: 2D node scenes, input actions, Rapier 2D, tilemap + UI runtime, Ember script v1.
4. Gacha kit, 3D runtime scenes, character creator runtime.
5. Production: ProjMan module, version history.
Timelines are rough and depend on your token budget: phase 1 is a handful of focused sessions; phases 3–4 are months.

## Credits
Every crate's licence is already in assets/third_party.txt.gz (tools/third_party.py). Route A would add Godot's MIT notice and Godot's own third-party list to About.

## Sources
- Godot C# web: https://forum.godotengine.org/t/is-there-an-update-on-exporting-c-projects-to-web/128821 · https://godotengine.org/article/live-from-godotcon-boston-web-dotnet-prototype/ · https://godotengine.org/releases/4.7/
- Bevy: https://bevy.org/news/bevy-0-20/ · https://bevy.org/news/bevys-sixth-birthday/
- Fyrox: https://fyrox.rs/blog/post/fyrox-game-engine-1-0-0/

## Interview answers (2026-11-23)
- Base: **D, Godot inside Kiln** (LibGodot). Panels: **all Godot panels replaced by Kiln-made screens before public release**; until then the user keeps using standalone Godot (does not want Godot's panels inside Kiln).
- Game language: Kiln's own, **two styles (C#-like and GDScript-like), chosen per file, with a convert button**; both call each other. Built-in IDE with autocomplete, linting, debugger, refactoring, git, aiming at Visual Studio's feature set.
- Platforms: Web, Windows/Linux/Mac, Android.
- Workflow: Godot scenes underneath + Kiln's Cast/Moments/Flow/Ledger/Fire layer.
- Users: **free public release, closed source**. Branding: general engine, adult-friendly (adult tools included, documented neutrally).
- Next games: 2D RPG/action, VN/dating sim, 3D games, gacha/collection.
- Online: offline + cloud saves/accounts + multiplayer, server decision **later**.
- **First build: ProjMan module** (own tab). Outside tools built in: git library, GitHub web API, butler bundled, Godot bundled. Keep all current features + more stores (Steam, DLsite/Fanza, Patreon drafts) + tasks/milestones/changelogs + team features (PRs, issues, branches).
- Look: heat = state, Fire gauge, sci-fi HUD layer (no sounds/sparks).
- Studio: free, same download; Engine is an optional add-on download.
- Pace: as budget allows (user says per session). Kiln UI: English only.
- Tech risk to test first: showing Godot's rendering inside Kiln on Wayland (no foreign-window embedding); LibGodot in-process rendering to a shared texture is the likely route.
- IDE first: IntelliSense + lint, debugger. 3D: exploration, posing/CG, action, dating rooms. 2D kit: maps + collisions, RPG-style event system.
- Kiln must run on low-end laptops (integrated GPU, 8 GB).
- 3D characters: import (VRM, glTF, FBX) + character creator module; **improve Kiln's existing modelling modules** too.
- Projects always stay normal Godot projects (standalone Godot can open them; Kiln-only data in extra files).
- Genre order: Claude decides; general engine first, genre tools are add-ons on general systems.

## Roadmap (route D)
Public release needs R1–R4. Sessions are rough guesses.
- **R1 ProjMan → Projects tab** (4–8): project list + git state (built-in git library), GitHub via web API (sign-in, clone, repos), new-project templates, commit/push + suggested messages, git graph, Godot export presets → builds with bundled Godot, itch publish with bundled butler. Then: Steam/DLsite/Fanza packaging, Patreon post drafts, tasks/milestones/changelogs from commits, PRs/issues/branches.
- **R2 Engine core** (5–10): bundle Godot; first test = Godot rendering inside Kiln's window on Wayland (LibGodot, shared texture); Play button; modules save straight into res:// with importers (.krig etc.); Engine as optional download.
- **R3 Kiln screens for every Godot panel** (big, 20+): scene tree, inspector (reuse unity/godot_table.rs), 2D/3D viewports with gizmos, filesystem, animation, tilemap, shader, debugger panels. Forge look: heat = state, Fire gauge, sci-fi HUD.
- **R4 Language + IDE** (10+): two styles (C#-like, GDScript-like) per file with convert, compiled to GDScript (runs on web/desktop/Android); IntelliSense, lint, debugger (Godot debug protocol, line maps), refactor, git.
- **R5 General kits**: events/dialogue system (serves VN and RPG events), save system, UI runtime, maps + collisions, Cast/Moments/Flow/Ledger/Fire.
- **R6 3D**: Model module upgrades, character creator, VRM/FBX import, posing.
- **R7 Add-ons**: VN kit, H-scene player, gacha, store builds + censor modes, then cloud saves/multiplayer server.

## Roadmap 2 (R8 to R17): coverage of everything left over (written 2026-11-23)
R1–R7 are done in their core. Every unchecked line in [[Gaps]] belongs to exactly one step below; a step is finished when its Gaps lines are ticked or explicitly moved. Steps are whole tasks (no slices). I can only test windowless, so each step ends with a short by-hand checklist for the user (written to Plans/Handtest.md), and anything I could not verify stays in Gaps.
- **R8 Test rig and stability**: scripted UI driving (egui events from KILN_ENGINE_* hooks) so buttons in Projects/Engine/Hub/IDE are exercised without a human; unit tests for projects/* and engine/*; host crash recovery + auto-restart; Handtest.md checklist. Covers: "Untested by hand", "no automated tests", host restart.
- **R9 Projects and Git completeness** (R1 gaps): merge/rebase/conflict UI, SSH remotes, OAuth device login + token in the keyring, per-file staging, diff, stash, amend, revert, tags, branch delete/rename, PR/issue create+comment+review, .gitignore/licence templates, bundled steamcmd, Patreon API, per-project tool settings, Windows/macOS paths, retire ProjMan.
- **R10 Editor core** (R3 part 1): rotate/scale gizmos 2D+3D, snapping/grid/rulers, local/global, box + multi-select, copy/paste, group, search, scene tabs, instanced + inherited scenes, drag-drop into tree/viewport, anchors/containers/theme editor, inspector array/dict/NodePath/resource pickers, signal connect dialog, groups, project settings (full tree, Input Map, autoloads, layers, plugins), export presets editor, import dock, editor settings/shortcuts/layouts, Godot-style gizmos (lights, cameras, colliders), forge Look + Fire gauge on the Engine tab.
- **R10 leftovers moved into R11**: inspector resource/NodePath pickers + array/dict editors, signal connect dialog, groups manager, anchors/containers/theme editor, import dock, export presets editor, editor settings + shortcuts + layouts, grid/guides/rulers, engine gizmo icons (lights, cameras, colliders), make-root/inherited scenes, Play/Pause/Stop icons.
- **R11 Content editors** (R3 part 2): TileMap/TileSet, SpriteFrames, polygons/collisions, Skeleton2D, particles, navigation; mesh/material editor, shader graph, skeleton, light/probe baking, GridMap, CSG, camera preview; AnimationTree/state machine, curve/easing, method/audio/bezier tracks, onion skin; audio bus layout + sound preview; localisation editor; docs browser.
- **R12 Language and IDE depth** (R4 gaps): Ember type checker, properties/generics/for/lambdas/async/delegates, lossless convert round trip, signature help + snippets + auto-import, scene-aware `$Node` types, multi-cursor/folding/minimap/split/diff/blame, debugger depth (conditions, watches, hover, edit variables, pause, hot reload), source control tab, LSP/DAP server, C# runtime option.
- **R13 Runtime and platforms** (R2 gaps): gamepad/touch/IME/clipboard/mouse-capture forwarding, multiple windows + OS dialogs, hot reload and Anvil (live module saves), modules save straight into res:// with importers, Web/Android/Windows/macOS export from inside Kiln (templates, keystore), engine builds for Windows/macOS + CI, GL fallback, bundled Godot licence file.
- **R14 Kits depth** (R5 gaps): map editor + importer, Y-sort/layers, pathfinding + NPC routes, event editor (preview, undo, copy/paste, variable autocomplete, move routes, shop/inventory/battle commands), dialogue UI (blips, ruby, skins, settings screen), saves (encryption, profile, slot screen), hub (music/voice room, scene replay, wardrobe, relationship/stat tracking), ledger rules + achievements, Flow graph, Android touch/safe areas.
- **R15 Characters and 3D depth** (R6 gaps): face morphs, skin textures, hands/fingers, teeth/tongue, body physics, pose library + timeline + hands + face poses, animation export (VRM expressions, spring bones, LODs, textures), MToon/VRM expressions import, retargeting, sculpt depth (dyntopo, masks, layers, pressure, brushes).
- **R16 Add-on depth** (R7 gaps): VN (NVL, video backgrounds, Live2D-class 2D rig playback, choice timers), scene player (lip-sync, pose-timeline scenes, region painter), gacha (schedules, shared pity, shop UI), online (websockets, password reset, friends, leaderboards, TLS note, persistence of rooms, admin UI), localisation (full extraction, plurals, RTL, font fallback, pseudo-loc), store builds (steamcmd run, signing, notarisation, installer, store-page checks, build history UI).
- **R17 Editions and public release**: Studio / Engine editions (Cargo `engine` feature, optional add-on download), project format v2, installer, EULA/licence, docs/website pages for Engine, credits, crash reporting, low-end laptop performance pass, then merge `engine` into master and release.
Honest limit: "100%" means every tracked item is built or consciously dropped with a reason written in Gaps; matching Unity/Godot's decade of editor features line by line is a moving target, so Gaps stays open for newly found holes.

