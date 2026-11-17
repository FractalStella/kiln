# Cut

- Tab ids: `cut`
- Source: src/tabs/cut.rs (also built as the `modules/cut` plugin crate: keep it self-contained, only `kiln_rs` public items)
- Reference apps: iMovie, DaVinci Resolve Cut page
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Media bin top-left, viewer top-right, timeline bottom; primary Export MP4. Uses crate::ffmpeg.

## Code map
- `Cut` (`impl Tab`), data `Doc { media, clips, titles, w, h, fps }`; `Doc::ffmpeg_args` builds the render graph; `probe` = ffprobe.
- `ui` (one function, panels in this order): `theme::top_bar` (Add media…, + Title | ⋯ close gaps / format, **Export**) → bottom
  timeline panel (full width: Split / Delete / Close gaps, zoom; ruler + Video, Sound 1, Sound 2, Titles rows; row height follows the
  panel) → left media bin (cards with kind badge, + / double-click to add) → right inspector (only while a clip or title is selected)
  → centre viewer (still frame via ffmpeg `preview`, titles drawn on top) with a step transport + gold timecode + format label.
- Keys: S split, Delete, ←/→ one frame, Home/End.
- Export: `export_sheet` modal (size, frame rate, Export MP4…) → `run("export")` (background ffmpeg). `sample()` = screenshot scenario.

## Status
- 2026-11-17: redesigned (iMovie layout, inspector only on selection, format moved into the Export sheet). Hand-test with real
  media + ffmpeg: preview frames, MP4 export.
