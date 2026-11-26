# Can a Unity, Godot or Unreal developer finish a game in Kiln? (2026-11-25)

## Tested with a real game (OOTDream, a 3D action game with a custom controller, music and 3D sound, 259 MB)
Test: `e2e_a_real_3d_game_loads_walks_plays_audio_and_reports_problems` (set `KILN_REAL_GAME` for another project).

| Check | Result |
|---|---|
| Open to engine ready (first import of all assets) | 13 s (same work Godot does) |
| Play to first frame | 0.78 s |
| Game frame rate in the Game view | 144 fps |
| W held in the Game view | reached `Input` ("Forward" true) and the player walked 17.6 units |
| Music and 3D sound | BGM and a 3D player playing, bus peaks move (-35 dB to -30 dB) |
| Assets (models, textures, 36 scenes) | all loaded; no load errors |
| Messages | 4 GDScript warnings only (shadowed names, unused variable), shown like Godot shows them |

More engine-level checks: `e2e_game_colours_reach_the_screen_unchanged_and_3d_renders` (a colour drawn by the game arrives on screen as the same pixel value; the 3D template renders lit), `e2e_a_captured_mouse_gives_the_game_relative_motion_for_mouse_look` (captured mouse delivers motion; sensitivity follows the Game view's scale, as Godot's stretch does).

Not testable here and still open: real gamepads, IME/clipboard keys, a popped-out game window, speakers (we see the audio bus, not sound), Android/iOS.

## What developers say about the engines (sources below) against Kiln
| Complaint | Engine | Kiln today | Action |
|---|---|---|---|
| Long freeze after every script edit (domain reload, 10 s and more) | Unity | Scripts hot reload in the running game; Play 0.5 s; no assembly step | none needed |
| Editor unresponsive while shaders compile; hitches the first time a material is seen | Unreal, Godot | Godot 4.7 precompiles pipelines at load; the editor never waits on it | done: Profiler chart and stall list of shader pipelines compiled while playing; KilnGraphics.warm_up |
| Heavy install, slow start, laggy on low-end machines | Unity, Unreal | Kiln idle frame 0.8 ms; project scans now off the UI thread (Perf.md) | slim export template (open) |
| Must reload the project to refresh caches | Godot | Watcher re-imports, reloads scenes and scripts by itself (Perf.md) | done |
| No crash reporting, analytics, remote config for shipped games | Godot (live ops gap) | New KilnReport plugin writes error reports (message, line, stack, log, system) and sends them to a server you run; Kiln server stores them at /report | done (reports); analytics and remote config stay plugin territory |
| Scene files merge badly in version control | Godot, Unity | Three-way scene merge for saved assets (merge.rs); git tab exists | extend the merge to the git tab (open) |
| No higher-level render pipelines (URP/HDRP style) | Godot | Same Forward+/Mobile/Compatibility as Godot; a Look preset editor does not exist | done: Project > Graphics presets and the KilnGraphics plugin |
| Limited inspector for advanced cases, no C# profiler | Godot | Inspector, debugger, profiler exist; Ember compiles to GDScript | none |
| Unintuitive, too many packages | Unity | Plugins are opt-in and a new project has none | done |

## Biggest remaining risks for finishing a complex game (ordered)
1. Mobile: Android export is built but was never run on a phone; touch is tested only as pointer events.
2. Gamepad, IME and clipboard input were not verified with real devices.
3. No built-in lighting bake / occlusion / LOD workflow UI beyond Godot's nodes (they work, they are just nodes).
4. ~~No global undo across scene, inspector, scripts and assets.~~ Done 2026-11-26: Edit > Undo / Ctrl+Z walks back through scene edits, saved scripts, moved and renamed files, created files and deleted files in the order you did them (src/tabs/engine/history.rs; deleted files go to .kiln/trash for 14 days). Not covered: import settings, project settings, parts/assets in the Library saved list, edits inside a code buffer before they are saved (the editor keeps its own typing undo).
5. (done 2026-11-25) graphics presets and the pipeline-compilation monitor.
6. Exports ship the full Godot template (10 MB for web, more on desktop).

## Sources
- Godot vs Unity complaints: https://popcar.bearblog.dev/unity-to-godot-what-to-expect/ and https://www.gamedeveloper.com/programming/godot-adoption-is-rising-what-are-devs-enjoying-about-the-engine-
- Unity domain reload and script compile times: https://discussions.unity.com/t/why-is-domain-reload-sooo-slow-and-will-this-ever-be-fixed/798176 and https://discussions.unity.com/t/long-time-stuck-on-completing-domain-after-any-code-change/896012
- Unreal shader compilation and editor stalls: https://forums.unrealengine.com/t/editor-ui-unresponsive-to-input-during-certain-shader-compile-situations/559022 and https://www.unrealengine.com/en-US/tech-blog/game-engines-and-shader-stuttering-unreal-engines-solution-to-the-problem
- Godot pipeline compilation stutter: https://docs.godotengine.org/en/stable/tutorials/performance/pipeline_compilations.html
