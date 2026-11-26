# Making a game in Kiln (Engine guide)

Every step here is covered by an automated end-to-end test (`tools/e2e.sh`) or by the two sample games, **Kiln Keeper** (2D) and **Ember Run** (3D), which are rebuilt from the modules' own code by `src/shell/dogfood.rs`.

## 1. Start a project
Engine tab > **2D project**, **3D project** or **Empty project** > name, folder > **Create the project**. A blank project has one scene and a camera, nothing else. The engine starts by itself; the first start also imports the project (a few seconds).

## 2. Make your assets in the modules
Use the module that fits the job. Each one saves its own document and can send its result to the game:

| Need | Module | Notes |
|---|---|---|
| Sprites, animated | **Pixel** | frames, sprite sheet and a ready SpriteFrames resource go to the Library |
| Tile sets and maps | **Tiles** | Export > Godot scene writes a TileMapLayer, a TileSet with solid tiles as collisions, and the pictures, with project-relative paths |
| Seamless textures | **Texture** (Generate, Patterns) | stone, brick, cobble, noise and more, on the GPU |
| 3D meshes, levels, mazes | **Model** / **Level** | brushes, rooms, the level generator, then glTF + a Godot scene bundle |
| Sound effects | **Foley** | every sound goes to the Library |
| Effects | **Particles** | scene plus textures |
| Dialogue and choices | **Story** | exports a Godot addon (`addons/kiln_dialogue`) and `dialogue/*.kdlg` |
| Menus | **UI** | screens and scripts |
| Design doc, item tables | **Scribe** (opens Markdown), **Database** (opens CSV) | |

## 3. Send everything to the game
Open the game in the Engine tab, then in **Library** press **Send to game**. All modules' assets are written to `assets/kiln/` (no dialogs) with `res://` paths already correct. Pictures, sounds and models are imported automatically when you press Play.

## 3b. Move around fast
- **Workspace strip** under the top bar: Scene, Art, Motion, Audio, Story, Code, Test, Ship. One click sets the station, the bottom panel and the Library filter for that job.
- **Library folders**: the Library is a file browser: folder tree on the left (toggle Folders), breadcrumb on top, folders first. Double-click a folder to open it; drag a file onto a folder, a tree row or a breadcrumb to move it (scenes that use it are updated). Right-click a folder to give it a colour and an icon.
- **Move the panels**: every panel (Parts, Traits, Library) has a dotted handle at its top. Drag it to the left, right or bottom edge to dock it there, or drop it in the middle to float it; Esc cancels, right-click the handle for a menu, Layout > Reset the layout restores the classic arrangement.
- **Content drawer**: Ctrl+Space slides the Library over the viewport; drag an asset out and it closes (Esc or the Close button too).
- **Edit an asset where it lives**: double-click a picture, a dialogue (`.kdlg`) or a Kiln document in the Library. Its module (Pixel for PNGs, Story for dialogues, the owning module for `.k*` documents) opens as a tab right in the Engine and saves back to the file a moment after you stop. Sounds open read-only.
- **Quick Open**: Ctrl+P or Ctrl+K anywhere in Kiln, type part of a name: recent documents of every module are listed beside the commands.
- **Shelf** (Home screen): switch Recent to Shelf to see every Kiln document, from all modules, inside a folder or your open game; Add folder... makes more collections.

## 4. Build scenes
Stage station: **+ Part** (Flat for 2D, World/Shapes for 3D), drag assets in from the Library, move/rotate/scale with **Q W E R T**, **Save**. The Stage never runs your game's scripts while you edit (just like a normal editor); **Play** does. A new scene is framed on open (**F** frames the selection).

## 5. Script it
Code station > **+ New** > GDScript or **Ember** (C#-style or GDScript-style; `.kn` files compile to GDScript on Play). Edit, press Play: changed scripts are always reloaded, and a mistake shows an error toast and the Output tab instead of silently running old code. Attach with **+ New script** on a part, or by writing `script = ExtResource(...)` in the scene.

## 6. Play and test
**Play** works from any station and shows the game filling the stage (**Esc** stops, **Shift+Space** restores the side-by-side view). Keyboard, mouse, text fields, tweens, threads, user data (`user://`), window and mouse-mode calls, scene changes and `get_tree().quit()` all behave as in a normal game. If the engine ever dies it restarts itself.

## 7. Content for story games
Project station > **Packages** > **Select all** > **Install / update selected** adds the game systems (saves, dialogue UI, events, gallery, censor modes, gacha, i18n, online). **Cast**, **Moments**, **Flow** and **Ledger** stations appear: characters, scenes and CGs with tags, the story map, and what the player can unlock. Content tags and censor variants decide what a build contains.

## 8. Ship
The **Budget** card at the top of the Build station shows what the game weighs by kind of file, the biggest files, and warnings (oversized pictures, uncompressed sound, a web build over about 200 MB). Then Build station > **+ Profile** (platform, languages, store, tags) > Fire. Kiln exports with its own engine. If only another patch release of the export templates is installed (4.7.2 for 4.7) it is reused, otherwise Kiln offers the download (about 1 GB). Both sample games export to a 73 MB standalone Linux program that starts cleanly.

## If something is wrong
- Game pane says "No picture from the game yet": the engine program is older than Kiln (run `./install.sh`) or the scene failed (see Output).
- A game that played audio when it closed can make the engine report resources still in use. This is a harmless Godot shutdown notice, hidden by default; Editor settings > Output > Show known Godot messages lists it.
- Completion, call hints, hover information and Go to definition also come from Godot's own analyzer when the engine is running; Kiln's own versions answer when it is not. The Problems tab says which checker answered and offers Ignore on a warning.
- Script problems are Godot's own: Kiln asks the engine to check each script, so errors and warnings are identical to the Godot editor and follow the project's GDScript warning settings (Project Settings > Debug > GDScript) and `@warning_ignore`. The warning code is shown in brackets, for example (UNUSED_VARIABLE); use it in `@warning_ignore("unused_variable")`.
- A game printed errors: Output tab; the E2E suite fails on any engine error line for the sample games.
- Run the suite yourself: `tools/e2e.sh` (about 3 minutes, needs the installed engine or `KILN_GODOT=...`).
