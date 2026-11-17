# Rig

- Tab ids: `rig2d`
- Source: src/tabs/rig2d.rs + src/tabs/rig2d/*
- Reference apps: Spine, Moho, Live2D
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Tools left/top, layers left, inspector right, timeline bottom. Has Simple mode (0.12) and an Export window (0.13). Light pass only: keep.

## Code map
- `Rig2d` in rig2d.rs; `ui` lays out: top toolbar (`chrome.rs` `toolbar()`), optional tool options bar, timeline bottom, layers left, inspector right, canvas centre.
- `chrome.rs`: `toolbar()` = clustered icon row (Level / Tools / Scene / Mode / View / Edit / File) in a sideways-scrolling area, plus Export pinned right-most outside it (`theme::primary_button`, disabled until a file is open). Also `sec()` inspector headers, `coach()`, the empty state.
- Export window: `exportui.rs` (`open_export()`), formats and settings in one place.

## Status
- 2026-11-17: light pass. Export became the ember primary, pinned right of the scrolling toolbar so it never scrolls away; the Import options button is icon-only to make room; cluster renamed "File"; labelled/compact switch at 1255 px. Hand-test: toolbar at 1280 and narrower, Export enabled after opening a file.
- 2026-11-17: new bones are named after their parent's chain (arm -> arm_2 -> arm_3); root bones boneN (create_bone).
- 2026-11-17: bone list 'Groups' section (bonesui.rs): bones sharing a base name (penis, penis_2… / tail1, tail2) get a collapsible folder; click selects all, Skin binds the selected layers to the whole group.
