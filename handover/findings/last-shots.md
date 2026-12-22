# Last window shots: judged 22 Dec 2026

15 new findings from the 30 windows in `screens/shell-art/forced/` and two in `screens/shell-art/modals/`. The rest of what these shots show is already in the other review files.

### NEW-02 · High · All · Two looks for one small question
- Shot: rename-win, invite-win, reset-win, rmcsharp-win, itch-win, delclip-win, markername-win
- Wrong: Rename, invite, Discard and Remove have a small left-aligned title and no title strip. The itch.io key, Delete clip and Marker name have a strip with a centred title. Git Tracker uses both. The main button is on the left everywhere, is filled in some and plain in others, and Marker name still says OK.
- Fix: The shared dialog (2.5).

### NEW-03 · Medium · Board · A card's picture opens over the top bar
- Shot: boardpic-win
- Wrong: The Picture window opens in the top left corner, over the tabs and the menu button, with a resize corner and no zoom.
- Fix: Open centred over the board, fit to the space, Esc closes.

### NEW-04 · Medium · Rig · Drive controls hides Export
- Shot: drive-win
- Wrong: The window opens over the Export button and the top half of the Inspector. It has a stock fold triangle.
- Fix: A panel that can dock or float (2.7).

### NEW-05 · Medium · Code · Breakpoint window covers the code it is about
- Shot: bp-win
- Wrong: It opens over the bar, the tabs and the end of the error line. "Only when" and "After hits" have no example text.
- Fix: A small card beside the line, with a hint in each field.

### NEW-06 · Medium · Home · Older project question has four choices in four colours
- Shot: modal_pinned_version
- Wrong: The main button is solid green, the only one in Kiln. Below it are amber, blue and grey text choices, and a fold arrow stands in for a warning icon.
- Fix: One filled button in the normal colour, one plain one, the rest under More.

### NEW-07 · Medium · Project settings · Taking a project off the list makes the window grow
- Shot: modal_confirm_off
- Wrong: The question appears under the Done button and adds two rows, so the window gets taller.
- Fix: A separate confirm dialog, or a row that is always there.

### NEW-08 · Low · Shell · The feature counting question covers the work
- Shot: usage-win
- Wrong: It opens over the Board card panel, with no close button and no main choice.
- Fix: Ask in Settings or on Home, not over a module.

### NEW-09 · Low · Model · Move to collection covers the object
- Shot: movecoll-win
- Wrong: The card opens on top of the chosen cube and its arrows.
- Fix: Open beside the object, or in the outliner.

### NEW-10 · Low · Model · A marker's name is printed over the track names
- Shot: marker-win
- Wrong: The label sits half on the ruler and half on the first track, in the same colour as the playhead.
- Fix: A marker row of its own.

### NEW-11 · High · Audio · Arrange cuts its mixer values
- Shot: aud-daw-song-win
- Wrong: With a song open, every value in the mixer is cut at the right edge (0.55, -0.1, 0.40). The hint in the bar is cut too.
- Fix: Fit the panel, and move the hint to a tooltip.

### NEW-12 · Medium · Audio · Compose shows test text and ten word buttons
- Shot: aud-music-win
- Wrong: A notice says "29.4s in 0.27s (109x realtime, 4 cores) peak 0.75 finite=true". The pattern list has nine text buttons such as "Pat -" and "Pat +".
- Fix: Drop the test text. Use the list's icon footer.

### NEW-13 · Medium · Audio · A notice covers the levels in Record
- Shot: aud-studio-win
- Wrong: With a session open, "Script: 4 lines" lies over the Levels values.
- Fix: Notices never cover values (2.14).

### NEW-14 · Medium · Audio · Edit is a wall of orange
- Shot: aud-wavedit-win
- Wrong: The whole wave is bright orange, so the selection and playhead are hard to see. Four rows of controls stand above it.
- Fix: A quiet wave colour, orange for the playhead only, one bar.

### NEW-15 · Medium · Tiles · Grid is on but no grid shows
- Shot: tiles-win
- Wrong: Grid is a filled orange button, yet no lines show on the map at 200%. The position text lies on the map and is hard to read.
- Fix: Check by hand. Lines that show on any tile, and position in the status bar.

### NEW-16 · Medium · Mind · The line's tool bar covers the line
- Shot: mindconn-selected
- Wrong: Choosing a connector opens a bar on top of the line and both cards it joins.
- Fix: Open it above or below the things it edits.
