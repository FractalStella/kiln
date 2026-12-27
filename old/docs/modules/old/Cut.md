# Cut

- Tab ids: `cut`
- Source: src/modules/cut.rs (also built as the `modules/cut` plugin crate: keep it self-contained, only `kiln_rs` public items)
- Reference apps: iMovie, DaVinci Resolve Cut page
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Media bin top-left, viewer top-right, timeline bottom; primary Export MP4. Uses crate::ffmpeg.

## Code map
- `Cut` (`impl Tab`), data `Doc { media, clips, titles, w, h, fps }`; `Doc::ffmpeg_args` builds the render graph; `probe` = ffprobe.
- `ui` (one function, panels in this order): `theme::module_bar` (Add media…, + Title; close gaps and format are in ☰ | **Export**) → bottom
  timeline panel (full width: Split / Delete / Close gaps, zoom; ruler + Video, Sound 1, Sound 2, Titles rows; row height follows the
  panel) → left media bin (cards with kind badge, + / double-click to add) → right inspector (only while a clip or title is selected)
  → centre viewer (still frame via ffmpeg `preview`, titles drawn on top) with a step transport + gold timecode + format label.
- Keys: S split, Delete, ←/→ one frame, Home/End.
- Export: `export_sheet` modal (size, frame rate, Export MP4…) → `run("export")` (background ffmpeg). `sample()` = screenshot scenario.

## Status
- 2026-11-17: redesigned (iMovie layout, inspector only on selection, format moved into the Export sheet). Hand-test with real
  media + ffmpeg: preview frames, MP4 export.
- 2026-11-17 (effects): cut.rs split into cut/model.rs (Clip: fx, xf + keys, Keyer, masks, transition, speed/reverse/opacity/layer; FX/TRANSITIONS/ANIMS catalogues), cut/render.rs (one ffmpeg graph for export and viewer: fx → key → mask PNGs → crop → opacity → fades → transform; xfade runs; overlay V1..Vn), cut/panels.rs (timeline with V layers + keyframe diamonds + drop targets; bin tabs Media/Effects/Transitions/Animate with drag-onto-clip; inspector tabs Clip/Effects/Motion/Key/Masks; viewer tools Move/Crop/Mask/Zoom in on…/Pick key colour). K = keyframe. Hand-test with real media: each effect in preview + export, chroma key over V1, mask draw/edit/keys, Ken Burns, transitions.

- 2026-11-28: Undo, trimming, snapping, FX row (Doc.adjust), animated previews (cut/thumbs.rs).
- 2026-12-23 (plan 2.23): ruler, playhead and play buttons come from `ui::timeline`; the clips are still Cut's own.
