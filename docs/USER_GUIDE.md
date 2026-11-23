# Kiln user guide

Kiln is one app for making game assets: 2D rigs, 3D models and levels, textures, shaders, dialogue, voice and music. A project is a single `.kiln` file holding every workspace and the shared library.

## Getting started
1. Pick a workspace in the rail on the left.
2. Press **F1** at any time for that workspace's help, or **Ctrl+K** to search every command.
3. Save with **Ctrl+S**. Kiln also autosaves, and offers to restore your work after a crash.

Drop a file on the window to import it. Change the interface size with **Ctrl +** and **Ctrl -**, or in File > Preferences.

## Workspaces
| Workspace | What it is for |
|---|---|
| Build | Model low-poly meshes, block out levels, paint on models, add colliders and fog |
| World | Fog, sky, sun, tone mapping and the engine's environment settings |
| Animate | Keyframe poses and objects from Build |
| Rig 2D | Import PSD, CLIP or PNG, add bones and meshes, animate, add effects and liquids |
| Paint | Draw pixel art and textures |
| Generate | Make textures from procedural generators |
| Patterns | Make seamless patterns and motifs |
| Shaders | Stack shader effects, or build full-screen effects with Screen FX |
| Anim nodes | Animate a texture with a node graph |
| Dialogue | Write branching conversations and playtest them |
| Font | Make a font: draw each character with the brushes, or export a template, fill it in on paper or in a paint program and import it. Exports `.ttf` |
| Studio | Record voice lines from a script, clean them up and cut clips |
| Tracker | Write chiptune music in a pattern grid |
| DAW | Arrange instrument and audio tracks, with a mixer |
| Library | Everything you made, in folders, ready to drag into other workspaces |

## Exporting to a game engine
Choose **Export for** at the bottom of the rail: Godot, Unity URP or Unity Built-in. Exports then include the matching shaders, scripts and settings.

- **Godot:** copy the exported files into your project. Build can keep a folder in sync on every save with **Sync with Godot**.
- **Unity:** add the exported files to your Assets folder. Models use glTFast for `.glb`, and Kiln's editor scripts build the prefabs.

Rig 2D also exports `.glb`, sprite sheets, PNG frames, GIF and APNG. Video export (MP4, WebM, MOV) needs `ffmpeg` installed.

## Building a game with the Engine
Kiln Engine is its own way of making games. You do not start from nodes and scripts: you start from **characters and moments** and Kiln builds the machinery around them.
- **Start page.** Open the **Engine** tab. Your games are on the right; on the left you start a new one: a visual novel, a dating sim, a story RPG, a 3D explorer, a collection game or a blank game. Each template creates the game folder, installs the systems it needs and writes a little starter content.
- **The way it works:** **Cast** (your characters) · **Moments** (the pieces of content) · **Flow** (how the story moves) · **Ledger** (what the player can unlock, tracked for you) · **Fire** (one press builds for each store) · **Anvil** (play it live while you work). The **Forge** home tells you what to do next and glows where things changed since the last Fire.
- **Stage** is where you build scenes: Parts (what is in the scene), Traits (cards for placing, looking and behaviour), a Library of everything in the game, and a view you fly around in (hold the right mouse button and use W A S D). Q W E R T pick tools. **Code** is the Ember editor, **Systems** holds saves, dialogue, maps, gacha, translations and input.
- **Kits & Hub** installs game systems into your project (saves, dialogue UI, events, maps, visual novel, gacha, achievements, touch controls, online) and holds your Cast, Moments, Ledger, Text (translations), Goals, Gacha, Online and Project settings.
- **Fire** builds your game: profiles choose the export preset, which content to leave out, the censor mode, languages, a changelog, zip/itch.io/Steam files and an uncensored patch.
- Panels at the bottom: Output, Problems, Animation, Tiles (paint maps from a sprite sheet), Frames (sprite animations), Audio (buses and effects), Debugger, Source control.
- **Projects** has full git (stage, diff, stash, tags, merge, conflicts), GitHub issues and pull requests, builds and publishing.
- Other editors can use the Ember language server: `kiln-native --lsp`.
- Two editions: **Full** (with the engine) and **Studio** (every creative module, no engine). See the licence in EULA.md.

## Your files
- **Settings and autosaves:** `~/.local/share/kiln-native` on Linux, `%APPDATA%\Kiln` on Windows.
- **Updates:** Kiln checks for a new version at start and shows **Update** under the rail. It only installs when you click it.
- **Damaged projects:** Kiln reports a damaged `.kiln` file and will not save over it. Use Save as to keep what loaded.

## Third-party software
See File > About Kiln for open source licenses.

## The suite: launcher and modules
`kiln-native` opens the launcher. It lists the modules you have, each with its recent files, and a "Download modules" list for the
rest. Every module is its own program with its own file type: Rig `.krig`, Build `.kbuild`, Animate `.kanim`, Paint `.kpaint`,
Texture `.ktex`, Story `.kstory`, Fonts `.kfont`, Audio `.kaudio`, Assets `.kassets`, Scribe `.kscribe`, Present `.kslides`,
Database `.kdata`. Older `.kiln` projects open in any module, which takes its own part.

- **Scribe**: documents in Markdown with a live page, page header and footer, export to Markdown or a printable web page.
- **Present**: Markdown slides, four colour themes, F5 to present, export as one web page.
- **Database**: sheets of cells, formulas (`=SUM(A1:A9)`, `=B2*1.2`, AVG, MIN, MAX, COUNT), sort, filter, CSV in and out.
- **Board** (`.kboard`): task columns, drag cards, labels, due dates, checklists, list view, CSV export.
- **Notes** (`.knotes`): Markdown notes linked with `[[Name]]`, backlinks, `#tags`, search, folder import / export.
- **Mind** (`.kmind`): endless canvas of notes and shapes with arrows; Tab adds a child, Enter a sibling, Tidy lays it out; SVG and outline export.
- **Pixel** (`.kpixel`): pixel art with layers, frames, onion skin, palettes, mirror; PNG, sprite sheet and GIF export.
- **Cut** (`.kcut`): video timeline with one video track, two sound tracks and titles; split, fade, volume; MP4 export. Needs `ffmpeg` installed.

### 3D split, and new modules (2026-11-14)
- **Model** (`.kmodel`): the 3D modeller (meshes, vertex / edge / face editing, UVs, bones, painting). Animate animates what you model here.
- **Level** (`.klevel`, opens old `.kbuild`): the brush level editor (blocks, rooms, face textures, colliders, fog, lights), with World for lighting.
- **Particles** (`.kfx`): 2D effects from layered emitters, presets, live preview; export to Godot CPUParticles2D, sprite sheet, GIF.
- **Tiles** (`.ktiles`): tile maps with layers, stamps, fill, box, solid tiles; export to Godot TileMapLayer, PNG, JSON, CSV.
- **Ref** (`.kref`): reference board with paste, flip, turn, greyscale, notes, colour picking and "Keep Kiln on top".
- **Rooms** (`.kroom`): furnish a room and render a visual novel background (camera angles, day / evening / night, lamps).
- **Pose** (`.kpose`): a posing stage. Scenes (posing corner, grid floor, white void, room), a jointed mannequin with body proportions and pose presets, props, imported meshes; fly with right-drag + WASD; shaded or line art with perspective guides.
- **Foley** (`.kfoley`): sound library with import, recording, trim, fades, tags, ratings; export WAV or send to the sound bank.
- **Playtest** (`.kplay`): bug and feedback reports with screenshots; send them to the Board as cards; export Markdown or CSV.
