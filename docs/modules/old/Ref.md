# Ref
A board of reference pictures and notes to keep beside (or over) the program you draw in.
Modelled on: PureRef.

## Design
- Each action has one place (UI plan 5.8). The bar: Add pictures, Arrange, the selected item's settings (lock, greyscale, opacity; greyed with the reason when nothing is picked or a note has none), Show, Keep on top, zoom. A right click (on the board or in the list): only the commands of that item. The empty board's right click: Paste. The list's top: Add a note.
- The empty board shows Add pictures in its middle, so the bar leaves it out until there is a picture.
- The status bar holds facts only; keys are in tooltips and F1, all from `refboard/actions.rs`.
- A new note is one line high and grows with its text; it never shrinks by itself.
- A picture is named by its file, then its comment, then its number. The comment shows when the pointer rests on it. In the list each row is tall, with a wide thumbnail of the picture.

## Architecture
- `refboard.rs`: the document (`Doc`: items, picked colours), the board and what each action does (`run`). `actions.rs`: keys. `docks.rs`: the panels on `ui::dock::host` and the status bar. `pur.rs`: PureRef files.
- An `Item` without a width is a note (`is_note`): its size is `NOTE_SIZE` x scale x stretch.
- Still on the shell's snapshot undo (docs/refactor.md, "One undo").

## PureRef boards (.pur)
- Reads PureRef 2.x (a SQLite database behind a header; the first bytes were moved to the end of the file, spec: FyorDev/pur-2-file-format): pictures, notes, place, rotation, mirror, scale, crop, order, opacity, lock, greyscale, name and comment. Groups are flattened.
- Not imported: drawings and missing linked pictures (both reported), note colours and fonts, animation state. PureRef 1.x is refused with the reason.
