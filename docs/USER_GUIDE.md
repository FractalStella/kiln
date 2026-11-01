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
| Studio | Record voice lines from a script, clean them up and cut clips |
| Tracker | Write chiptune music in a pattern grid |
| DAW | Arrange instrument and audio tracks, with a mixer |
| Library | Everything you made, in folders, ready to drag into other workspaces |

## Exporting to a game engine
Choose **Export for** at the bottom of the rail: Godot, Unity URP or Unity Built-in. Exports then include the matching shaders, scripts and settings.

- **Godot:** copy the exported files into your project. Build can keep a folder in sync on every save with **Sync with Godot**.
- **Unity:** add the exported files to your Assets folder. Models use glTFast for `.glb`, and Kiln's editor scripts build the prefabs.

Rig 2D also exports `.glb`, sprite sheets, PNG frames, GIF and APNG. Video export (MP4, WebM, MOV) needs `ffmpeg` installed.

## Your files
- **Settings and autosaves:** `~/.local/share/kiln-native` on Linux, `%APPDATA%\Kiln` on Windows.
- **Updates:** Kiln checks for a new version at start and shows **Update** under the rail. It only installs when you click it.
- **Damaged projects:** Kiln reports a damaged `.kiln` file and will not save over it. Use Save as to keep what loaded.

## Third-party software
See File > About Kiln for open source licenses.
