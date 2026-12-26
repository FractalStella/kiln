# Ref
A board of reference pictures and notes to keep beside (or over) the program you draw in.
Modelled on: PureRef.

## Design
- Each action has one place (UI plan 5.8). The bar: Add pictures, Arrange, Show, Keep on top, zoom. The column at the left: Select, Hand, Note, Text, Arrow, Pencil, Eyedropper (Note and Text go back to Select once placed; Esc does too). The picked item's settings are in Properties, greyed with the reason where they do not apply. A right click (on the board or in the list): only the commands of that item. The empty board's right click: Paste.
- Export (top bar): the whole board or the picked item as a PNG.
- The empty board shows Add pictures in its middle, so the bar leaves it out until there is a picture.
- The status bar holds facts only; keys are in tooltips and F1, all from `refboard/actions.rs`.
- A new note is one line high and grows with its text; it never shrinks by itself.
- A picture is named by its file, then its comment, then its number. The comment shows when the pointer rests on it. In the list each row is tall, with a wide thumbnail of the picture.

## Architecture
- `refboard.rs`: the document (`Doc`: items, picked colours), undo and what each action does (`run`). `board.rs`: the canvas: drawing the items, and the pointer's work (select, move, resize, eyedropper). `coming.rs`: what comes from outside (files, links, clipboard, PureRef boards), read in the background and placed at the pointer or in the middle of the view. `pictures.rs`: the pictures. `actions.rs`: keys. `docks.rs`: the panels on `ui::dock::host` and the status bar. `props.rs`: the Properties panel. `tools.rs`: the tool column, drawings, and the geometry the board and the export share. `export.rs`: the Export card and the PNG, drawn by the processor. `pur.rs`: PureRef files.
- An item holds its picture as the file it came from (`Packed`, shared, never packed again); it is saved as `img/<id>.png` whatever its kind. `Pictures` makes the textures from it in background threads (four at once) and keeps a 512 px copy, which stands in while Contrast is pulled and gives the main colours. The full pixels are unpacked only for the eyedropper and the export.
- A picture that cannot be read keeps its bytes and its place, shown as a box that says so.
- Undo: `ui::history::Steps` with whole copies of `Doc`; the pictures in them are shared. A step is made when the pointer is up and no text is being written; `step_name` says what it did.
- Keep on top belongs to the window (kept in egui's data), not to the open file, and goes off when Ref is left.
- An `Item` without a width or a `drawing` is a note (`is_note`): its size is `NOTE_SIZE` x scale x stretch. A `bare` one is text without paper. A `drawing` is an arrow or a line. A drawing is picked only near its lines, and Arrange leaves it where it is.
- A layout saved before Properties gets it in front of the palette (`adopt_properties`).
- Palette: a click copies a colour, a right-click opens a menu to take it off (with undo).

## PureRef boards (.pur)
- Reads PureRef 2.x (a SQLite database behind a header; the first bytes were moved to the end of the file, spec: FyorDev/pur-2-file-format): pictures, notes, place, rotation, mirror, scale, crop, order, opacity, lock, greyscale, name and comment. Groups are flattened.
- Linked pictures: looked for in the board's own folder. Those elsewhere on this computer are read only after a question; network places never.
- Not imported: drawings and missing linked pictures (both reported), note colours and fonts, animation state. PureRef 1.x is refused with the reason.
- 2026-12-24 (UI plan 9.2): open files stand as tabs over the bar (`ui::open_items::files`), each a copy of the module kept by the shell (`suite::file_tabs`). State shared by all copies (egui ids, statics) is shared by the open files. After a restart only the last file comes back.
