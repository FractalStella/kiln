# Fonts

- Tab ids: `font`
- Source: src/modules/fonts/tabs/font.rs + font/
- Reference apps: Glyphs, FontForge, Calligraphr
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Must-keeps (UI plan 5.7, picture fonts.png)
- One character grid (the Characters panel). The Sets panel picks what it shows (one set, or only the characters marked To redraw, Checked or still Empty) and what the font covers; the sets stay.
- Panels are on `ui::dock::host` (`font/docks.rs`). Sets (230) and Characters (380, seven wide) stand side by side from 1600 wide; narrower they share one column of 270. Fonts asks the host for a smaller work area (`Content::work_share`), because the grid is a place of work too.
- The bar is one line: with less than `size::LAPTOP` of room the stroke settings are in its ☰, and under 520 the two views are icons alone.
- Kerning pairs are in the document (`Doc::kern`, `font/kern.rs`): edited in Properties for the character that comes first, used by the type test, written as a `kern` table (format 0, no GPOS) by `ttf::build`. The .ttf is the only export that can hold them; the template pages are pictures.
- Marks (`Doc::marks`, `font/marks.rs`) are the picture's: To redraw and Checked, a note on a drawn character that is not exported. Empty is worked out, not saved. Accents are placed by `compose` from the ink's box; there are no anchors.
- The search over the grid (`font/find.rs`) looks through what the Sets panel shows, by letter, name (`font/names.rs`), set or code. Emoji and most symbols have no name of their own; accented Vietnamese and some other Latin letters are named by the letter itself, without its accent.
- Glyphs are 512x512 coverage masks (`font/ink.rs` `Drawing`, shared as `Arc`), traced to outlines only on export. They are in `Doc::drawings`, so undo (`ui::history::Recorder`) covers the whole font: drawings, spacing, kerning, marks, sets, ligatures. The saved template pages (`Pages`) are not undone: the printed paper stays what it is.
- `font/`: `doc.rs` the document, `ink.rs` a drawing, `pen.rs` strokes, `build.rs` the font file (`Making`, runs in the background; it returns what to tell, only an export says it), `pages.rs` template pages out and in (background, results through `done`).
- A ligature is in the font only when it and all its letters are (drawn or borrowed): `Doc::lig_lacks`, the same rule in the type test and the export, which names those left out.
- A template page is read any way up by the code at its foot. When the code cannot be read, only a file with Kiln's own page name is placed; anything else is refused, never guessed.
- Line height is the Ascender and Descender that were set; only the Windows clipping numbers follow the drawings.
- The font file carries the licence notices of the fonts it borrowed from (`fallback::builtin`, name record 13).
- Drawings or settings that cannot be read stay in the project as they are (`unread`) and are reported.
- Undrawn characters in the type test show faint in the interface font: the test does not draw the fallback font, the export does.
- The tool keys run through `key_lists::FONTS` (the user's own keys).
- Screenshot of the other view: `KILN_SHOT_FONT_VIEW=paper` with `tools/shots.sh`.
- 2026-12-24 (UI plan 9.2): open files stand as tabs over the bar (`ui::open_items::files`), each a copy of the module kept by the shell (`suite::file_tabs`). State shared by all copies (egui ids, statics) is shared by the open files. After a restart only the last file comes back.
