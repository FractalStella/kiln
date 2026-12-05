# Kiln user guide

Kiln is one app for making games and game assets: 2D rigs, 3D models and levels, textures, pixel art, dialogue, voice and music, planning and a game engine (Forge). It is made of modules; each module saves its own file type, and a project is a folder that holds them.

## Getting started
1. Pick a module on Home. Modules sit on shelves (Art, Planning, 3D, Levels, Game, Sound, Writing, Kiln); **IN THIS PROJECT** shows the modules your project already uses.
2. Press **F1** at any time for that module's help and shortcuts, or **Ctrl+K** to find a module, file or command.
3. Save with **Ctrl+S**. Kiln also autosaves, and offers to restore your work after a crash.

Drop a file on the window to import it. Change the interface size with **Ctrl +** and **Ctrl -**, or in File > Preferences.

## Modules
| Shelf | Module (file) | What it is for |
|---|---|---|
| Art | Rig (`.krig`) | Import PSD, CLIP or PNG, add bones and meshes, animate, add effects and liquids |
| Art | Paint (`.kpaint`) | Textures and sprites |
| Art | Pixel (`.kpixel`) | Pixel art with layers, frames, onion skin and palettes |
| Art | Texture (`.ktex`) | Tiling textures: Build (layered), Generate, Patterns, Shaders, Anim nodes |
| Art | Fonts (`.kfont`) | Draw each character, or fill in a printed template; exports `.ttf` |
| Art | Particles (`.kfx`) | Fire, smoke and magic effects |
| Art | Brushes (`.kbrushes`) | Brushes for three paint apps |
| Art | Ref (`.kref`) | Reference board |
| Art | Photo (`.kphoto`) | Crop, resize, mark up |
| Art | Vector (`.kvector`) | SVG drawing |
| 3D | Model (`.kmodel`) | Model, rig and animate; its tabs are Model, Pose and Rooms |
| 3D | Assets (`.kassets`) | Everything you made, ready to export |
| Levels | Level (`.klevel`) | Brush level editor |
| Levels | Tiles (`.ktiles`) | 2D tile maps |
| Game | Forge | The game engine for 2D and 3D games |
| Game | Code | Write and run code |
| Game | UI (`.kui`) | Menus for Godot |
| Game | Scenes (`.kscenes`) | Click-through scenes |
| Sound | Audio (`.kaudio`) | Voice, music and mixing; its tabs are Record, Edit, Foley, Compose, Arrange and Sound FX |
| Sound | Cut (`.kcut`) | Trailers and cutscenes |
| Writing | Story (`.kstory`) | Branching dialogue you can playtest |
| Writing | Scribe (`.kscribe`) | Documents |
| Writing | Present (`.kslides`) | Slide decks |
| Planning | Board (`.kboard`), Notes (`.knotes`), Mind (`.kmind`) | Tasks, lore and design notes, maps and flowcharts |
| Planning | Playtest (`.kplay`), Jams, Database (`.kdata`) | Bugs and feedback, game jams, tables and formulas |
| Planning / Kiln | Git Tracker, Team, Settings | Panels that open over your work (see below) |

Older files still open: `.kbuild` in Level; `.kanim`, `.kpose` and `.kroom` in Model; `.kfoley` in Audio; old `.kiln` projects in any module.

## Exporting to a game engine
Exports are made for Godot (Forge is built on it). Copy the exported files into your project, or let Model and Level keep a folder in sync with **Sync with Forge on save**.

Rig also exports `.glb`, sprite sheets, PNG frames, GIF and APNG. Video export (MP4, WebM, MOV) needs `ffmpeg` installed.

## Building a game with Forge
Forge, the Kiln game engine, is a general-purpose game engine for 2D and 3D. A new project is blank; features are added as required.
- **Start page.** **Forge** opens on a list of projects and the New project options: **2D**, **3D** or **empty**. Nothing else is added.
- **Home** shows the project at a glance: recent scenes, what changed since the last build, and shortcuts. **Stage** is the scene editor: Parts (what is in the scene), Properties (cards for placing, looking and behaviour), a Library of every file, and a view with fly-through navigation (hold the right mouse button and use W A S D; Q W E R T select tools). **Code** is the script editor (Ember or GDScript). **Play** runs the game, with the scene and the game side by side. **Build** exports for each platform. **Project** holds input, layers, autoloads and **Packages**.
- **Packages** (Project page) are optional components that can be added to a project: saves, dialogue boxes, maps, a visual novel kit, gacha, achievements, touch controls and online services. They are never added automatically, and installed packages add their own pages. The Content package adds the Cast, Moments, Flow and Ledger pages for people who want that way of organising a story game.
- **Build** exports your game: profiles choose the export preset, which content to leave out, the censor mode, languages, a changelog, zip/itch.io/Steam files and an uncensored patch.
- Panels at the bottom: Files, Animate (Timeline, States, Sprite frames), Tiles (make a tile set from a picture and paint tiles), Audio (buses and effects), Output (Messages, Problems, Debugger, Speed), Changes (changes and commits).
- **Git Tracker** has full git (stage, diff, stash, tags, merge, conflicts), GitHub issues and pull requests, builds and publishing. Signed in to GitHub, the list also shows repositories that are not on this computer (filter **Not cloned**); select one and choose **Clone**.
- Other editors can use the Ember language server: `kiln-native --lsp`.
- Two editions: **Kiln Studio** (with the engine) and **Kiln** (every creative module, no engine). See the licence in EULA.md.

## Working as a team with git
- **Settings**, **Git Tracker** and **Team** are not modules: they open on top of your work from the top bar (the **Settings** menu, the **Git** button that shows your branch and changed files, and your name).
- **Merging is automatic, for every module.** When you pull or merge and a teammate changed the same file, Kiln combines both: board cards, story lines, notes, data and settings item by item, pictures pixel by pixel, text line by line. Things you both added are both kept. Only where you both changed the very same value does Kiln keep yours, and it says so; both versions are kept in `.git/kiln-rescue`.
- **You do not have to commit before pulling.** Kiln sets your unfinished work aside, pulls, and merges it back in.
- A project made with an older Kiln asks what to do: back it up and move on, or **open it in that older Kiln**, which Kiln downloads once and keeps apart.

## Node editors
In Model's material and geometry nodes, Texture's animation nodes and Forge's visual shaders: **Shift+drag** selects several nodes, **Ctrl+click** adds one, **Ctrl+G** puts them in a named group you can drag by its title, and **double-click a line** adds a bend point you can drag (double-click it again to remove it).

## Your files
- **Settings and autosaves:** `~/.local/share/kiln-native` on Linux, `%APPDATA%\Kiln` on Windows.
- **Updates:** Kiln checks for a new version at start and shows **Update** under the rail. It only installs when you click it.
- **Damaged projects:** Kiln reports a damaged `.kiln` file and will not save over it. Use Save as to keep what loaded.

## Third-party software
See File > About Kiln for open source licenses.

## More about some modules
- **Scribe**: a word processor: menu bar, formatting bar and ruler, page setup (header, footer, page numbers), spell check, find and replace; opens and exports Word (.docx), web page (print it to PDF), Markdown and plain text.
- **Present**: slides with text boxes, shapes, lines and pictures; layouts, themes, transitions and presenter notes; Play (F5) or play from any slide; export PDF, PowerPoint, one PNG per slide or a web page. A Markdown file opens as slides.
- **Database**: sheets of cells, formulas (`=SUM(A1:A9)`, `=B2*1.2`, AVG, MIN, MAX, COUNT), sort, filter, CSV in and out.
- **Board** (`.kboard`): task columns, drag cards, labels, due dates, checklists, list view, CSV export.
- **Notes** (`.knotes`): Markdown notes linked with `[[Name]]`, backlinks, `#tags`, search, folder import / export.
- **Mind** (`.kmind`): endless canvas of notes and shapes with arrows; Tab adds a child, Enter a sibling, Tidy lays it out; SVG and outline export.
- **Pixel** (`.kpixel`): pixel art with layers, frames, onion skin, palettes, mirror; PNG, sprite sheet and GIF export.
- **Cut** (`.kcut`): video timeline with one video track, two sound tracks and titles; split, fade, volume; MP4 export. Needs `ffmpeg` installed.

- **Model** (`.kmodel`): the 3D modeller (meshes, vertex / edge / face editing, UVs, bones, painting). Switch the top bar to **Animate** to keyframe what you model.
- **Level** (`.klevel`, opens old `.kbuild`): the brush level editor (blocks, rooms, face textures, colliders, fog, lights). Fog, sky, sun and the engine's environment settings are in the Scene tab's Environment section.
- **Particles** (`.kfx`): 2D effects from layered emitters, presets, live preview; export to Godot CPUParticles2D, sprite sheet, GIF.
- **Tiles** (`.ktiles`): tile maps with layers, stamps, fill, box, solid tiles; export to Godot TileMapLayer, PNG, JSON, CSV.
- **Ref** (`.kref`): reference board with paste, flip, turn, greyscale, notes, colour picking and "Keep Kiln on top".
- **Rooms** (a tab in Model): furnish a room and render a visual novel background (camera angles, day / evening / night, lamps).
- **Pose** (a tab in Model): a posing stage. Scenes (posing corner, grid floor, white void, room), a jointed mannequin with body proportions and pose presets, props, imported meshes; fly with right-drag + WASD; shaded or line art with perspective guides.
- **Foley** (a tab in Audio): sound library with import, recording, trim, fades, tags, ratings; export WAV or send to the sound bank.
- **Playtest** (`.kplay`): bug and feedback reports with screenshots; send them to the Board as cards; export Markdown or CSV.
