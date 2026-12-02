# UX audit (2026-12-02, owner order): icons, colour, findable settings and account

## Done
- Top bar (tab_strip.rs): Search, account chip (always visible, avatar circle; "Who are you?" until set), Settings (gear, menu with icons: Looks and storage, Preferences, Team and account, Git Tracker), Help (?). New glyphs in ui/theme/glyphs.rs: gear, user, team, help, search, git, star, check.
- Buttons infer an icon and colour from their label (ui/theme/widgets.rs infer_glyph + glyph_tint): primary_button and quiet_button. Empty states get a big icon badge and icon buttons (ui/theme.rs empty_state).
- Forge: toolbar over the view (colour-coded), colour-coded dock tabs, signal dots, Files previews (waveform, font, docs).
- Code file tree badges widened to 11 pt; bottom bar hides Clear/Input file when narrow.

## Candidates still open
- Segmented controls (Board/List/Calendar..., Record/Edit/...) have no icons.
- Forge's own "Settings" workspace shares its name with the global Settings (renaming breaks e2e labels).
- Menus (File, Edit) items without icons.

## Added later (2026-12-02)
- Menus: theme::menu_item gives every Forge/shell/stage/layout menu entry an icon and colour from its label (infer_glyph).
- Toolbars: Forge view toolbar is colour-coded; Layout, Mesh, Sprite, Bones, View, Arrange are icons with picture popups. Debug toolbar is coloured icon buttons. Nodes panel header has instance-scene and new-script icons.
- Segmented controls: the active segment takes the colour of what it names.
- Settings and account: Ctrl+, opens Preferences; Ctrl+K finds Settings, Account and team, Looks and storage, Git Tracker.
- Forge Home shows a banner with Install now when a package is missing on this computer.
- Open: Forge's own "Settings" workspace shares a name with the global Settings (renaming breaks e2e labels).
