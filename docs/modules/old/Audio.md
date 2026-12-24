# Audio

- Tab ids: `studio, wavedit, foley, music, daw, soundfx` (the Audio workspace; Record, Compose and Arrange are shown as **Record · Compose · Arrange** in the module bar: the tab titles are the mode switch)
- Source: src/modules/studio.rs + studio/, src/modules/music.rs + music/ (tracker.rs, arrange.rs, roll.rs...)
- Reference apps: GarageBand, Audacity, Reaper, Renoise
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
OWNER: 'pretty much unusable'. Mode switch Record / Compose (tracker) / Arrange+Mix. Record = script line + big record button + takes + waveform. Arrange = tracks with clips, transport centred. Primary Export.

## Code map
- Shared sound widgets: `src/modules/studio/kit.rs` — `bar3` (top bar with a centred transport zone that drops to a 2nd row instead of
  overlapping), `record_button`, `play_button`, `icon_button`/`icon_toggle` (+ `draw_rewind`, `draw_metronome`), `lcd` (gold time
  display), `mini_meter`, `toggle`, `label_w` (left-aligned form label), `side_w` (panel width relative to the window). Foley uses it too.
- **Record** = `Studio` (studio.rs, `impl Tab`, title "RECORD"). `ui` → `top_bar` (theme::module_bar_slots: segmented Record/Clips/Sound bank + mic
  picker | take clock LCD | Export, ⋯ `more_items`, Effects toggle) then `record_view` / `clips_view` / bank editor (`crate::sfx::ui::Editor`).
  - `record_view`: left `script_panel` (lines list, empty state with "Paste a script"), right `fx_panel` → `chain_panel` (toggle with
    Effects), centre: `prompter`, `transport` (prev line · big round record · next line), `input_strip` (meter, level words, gain,
    room tone), `take_area` (play, take chips, Bypass FX, waveform `wave::show`, clip actions; rare ones in its ⋯).
  - `clips_view`: folders left, list centre with a selection action bar (Send to Arrange, Make instruments, Normalize, Rename/move/tag
    menu, Delete), Effects right.
  - Export: `export_window` (modal: selected / session / every clip, bit depth, lines.csv) → `fd::pick_folder("st_export")` → `export_to`.
  - Mic / recording / display settings: ⋯ menu (`more_items`). `test_scenario` builds a sample session (`KILN_STUDIO_VIEW=clips|export`).
- **Edit** = `WaveEdit` (wavedit.rs, title "EDIT"): one-file wave editor; menus (Sound: Open or add audio… Ctrl+O, Export as WAV… Ctrl+Shift+E, Send to the sound bank; its rows in Kiln's Edit: cut, copy, trim…), `track_bar`, `wave`.
- **Compose / Arrange** = one `Music` core (music.rs) shown by two `MusicTab`s (`Flavor::Tracker` "COMPOSE", `Flavor::Daw` "ARRANGE").
  `ui` → `top_bar` (kit::bar3: song ▾ button → `song_menu_items` popup + segmented views | rewind, play, record (Arrange Tracks
  view: `toggle_track_rec` on the selected track), loop, metronome, LCD (bar/beat or order/row), bpm, meters | Export, ⋯ undo/redo/
  import/SF2/sample/audio device, audio status dot).
  - Views: Compose = Patterns (`song_view` → tracker + order list) · Mixer · Instruments · Sound FX. Arrange = Tracks (`arrange_view`
    in arrange.rs) · Piano roll (`song_view` → roll + `right_panel` song/track settings) · Mixer (`mixer_view`, tracker channels or
    roll tracks + master) · Instruments (`inst_view`) · Sound FX (`music/sfxtab.rs` `sfx_screen`; also its own tab `soundfx`, `Flavor::Sfx`).
  - Left `library_panel`: Arrange Tracks = segmented Sounds (`sound_browser`, drag to tracks) / Instruments; else `instruments_list`
    (+ sound files). Shown for Patterns / Tracks / Piano roll / Instruments.
  - Export: `export_window` (modal: song WAV / MIDI / song file, export everything to folder or zip, instrument / SFX files; progress
    card while a job runs). Audio device: `audio_window`. `KILN_MUSIC_VIEW=roll|mixer|inst|sfx|export` for headless shots.

## Status
- 2026-11-17: redesigned. Record (GarageBand voice booth: script left, prompter + big round record centred, meter strip, takes +
  waveform, effects panel toggle), Clips (Finder-like selection bar), Compose/Arrange share a GarageBand control bar with centred
  transport; Export sheets replace the old Export tabs; songs moved into the song ▾ menu; tracker mixer got its own view.
- Hand-test: live mic (Record view meter, record / stop / Esc, countdown, push-to-talk, room tone), Arrange's new transport record
  button (records onto the selected track, latency compensation), audio device sheet Apply, export folder / zip dialogs.

- 2026-11-28: Edit tab (src/modules/wavedit.rs, Audacity keys). Foley is now the Sounds tab here.

## Changes from the 2026-11-29 sweeps

- Card 255: Sound FX no longer autoplays loudly.
- Card 256: Sound FX play button works.
- Source: the board cards 238-290. Written 2026-11-30 from those lists; each line was not re-checked in the code.
