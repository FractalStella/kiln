---
tags: [plan, audit]
---
# Duplicate systems audit (KLN-190, 2026-11-28)

Looked for systems that exist more than once across modules.

## Merged now
| Was | Now |
|---|---|
| Dialogue written twice (Story graph, Scenes step text) | Story is where dialogue is written; Scenes > From Story… reads a .kstory or .ink |
| Two sound shelves (Audio, Foley) | Foley is the Sounds tab in Audio |
| Point-to-segment distance written 10 times | `src/geom.rs` |
| Point-in-polygon written 3 times | `src/geom.rs` |
| Picture format lists in ~40 places | `src/imgfmt.rs` |
| Playtest's own bug board beside Board | reports are sent to Board |
| Customize and no settings page | Settings (Look, Storage) |
| People's names typed per card | Team module, used by Board and commits |

## Left apart on purpose
- Paint, Pixel, Photo, Vector: textures and layers; indexed frame animation; fixing up pictures and screenshots; shapes. They share picture loading.
- Audio Edit, Record, Sounds, Mix: one sound; takes against a script; a shelf; many tracks. All in one module.
- Level and Rooms floor plan: 3D brushes against a 2D planning drawing. Rooms exports OBJ.
- Mind, Story canvas, Anim nodes: free diagrams, a dialogue language, a GPU effect graph.
- File-name cleaners (12): each decides the names of exported files, so merging would rename people's exports.

## Worth merging later (risk of breaking things, so not rushed)
1. **Undo history**: about 20 modules keep their own list. Most are "snapshot the document when the mouse is up". One `History<T>` would remove them; each module needs its own check.
2. **Waveform drawing**: Sound FX, Sounds, Record, Edit, Mix and Assets each draw one. One widget over cached peaks.
3. **Scenes dialogue box and the Story runtime**: the export could use the Kiln dialogue add-on, so choices work in Scenes too.
4. **Colour pickers with swatches and recents**: Paint, Pixel, Photo, Vector and Mind each have a row of swatches. One shared palette.
