# Kiln file formats: audit and proposal

Status: proposal (2026-12-12), waiting for Zirk's pick. Replaces task 10 in docs/status/tasks.md. No backward compatibility: old files are not read once this lands.

Goals (Zirk): every Kiln file says it is a Kiln file and which module wrote it; git diff and merge work; the repository does not grow much per commit. Rejected already: one folder per layer (too many files), SQLite (binary churn, no merges).

## 1. Audit

Sizes are estimates from the code (no real projects in the repository), for a mid-sized document.

| File | Written by | Contents | Typical size | Problems |
|---|---|---|---|---|
| Module documents (.kpaint .krig .kmodel .klevel .ktex .kstory .kfont .kaudio .kassets .kscribe .kslides .kcut .kpixel .kboard .knotes .kmind .kfx .kbrushes .kref .ktiles .kphoto .kvector .kplay .kui .kscenes .kdata; aliases .kbuild .kfoley .ksfx .kanim .kpose .kroom) | `project::write_zip` via shell/project_io.rs `save_to` | Stored zip: `<tab>/<doc>.json` per tab, binary entries (PNG, WAV, mesh .bin), `shared.json` + `shared/<id>.png`, `sounds.json` + `sounds/<key>.<ext>`, `manifest.json` `{"format":2,"kiln":ver}` | Text-only modules 10-500 KB; Paint/Photo/Pixel 2-50 MB; Model/Level 1-30 MB | See A to F below |
| Autosave `.kiln` | shell/saving.rs `autosave_now` | Same zip, whole session, plus `copy/<module>/...` | Sum of every open document | Rewritten whole on every autosave, re-encoding every shared texture each time |
| .kbrush | gfx/brush/model.rs `to_zip`, library.rs | Deflated zip: `brush.json`, `pic0..2.png` | 5-200 KB | Own zip writer, no manifest, deflated (no git delta), not `save_with` |
| .kbrushes | Brushes `save_entries` | Module zip holding `brush_NNN.kbrush`, each a deflated zip | 0.1-5 MB | Zip inside zip: merge and diff see one opaque blob per brush |
| .kchar | pose/look/library.rs `keep` | Pretty JSON `{"kiln_character":1,...}` + a sibling .png | 2-10 KB | Plain `std::fs::write` (not crash-safe), own version key |
| .kdlg | Story export (dialogue/addon.rs), read by Godot's kiln_dialogue importer | JSON `{"format":"kiln_dialogue",...}` | 5-200 KB | Own marker; `formats::dialogue::script_lines` reads every non-.ink file as a zip, so a .kdlg there fails |
| Dialogue add-on zip | dialogue/addon.rs `write_zip` | Deflated zip of the add-on | small | Second zip writer, `File::create` (not crash-safe) |
| project.kproject | project/workspace.rs | Pretty JSON `About` (name, jam, folders, kinds, kiln_version) | < 2 KB | No Kiln/format marker; only the file name says what it is |
| workspace.json (Kiln data dir) | workspace.rs | Pretty JSON | < 50 KB | Not in git; fine, only needs the marker for consistency |
| .kasset | Forge parts.rs | Deflated zip of part files + part.json; history `v<N>.zip` | 10 KB-10 MB | Third zip writer, `File::create`, deflated |
| .khm / .rig (bundled in assets/humans) | build-time | Raw zlib stream | 200-700 KB | Internal, never in a user's repo; out of scope apart from the shared reader |
| game.kgame | Godot (patched, godot/patches/project.patch) and Forge (by hand, about 15 files) | Godot text config (`ConfigFile`), Godot's own `; Engine configuration file.` header | 1-20 KB | Text, diffs and merges fine. Forge parses it by hand in many places; any first line we add is lost when the engine saves, because `_save_settings_text` writes its own header |

### Problems with today's module documents

A. **Every document carries the whole shared library.** `collect_for` (shell/saving.rs) adds every texture in `self.shared` and every sound in the sfx bank to every save. `shared` is one per window, not per module, so a .kpixel saved after opening a painting holds that painting's flattened image too. Each texture is also re-encoded to PNG on every save and autosave.

B. **Pictures are stored twice.** Paint writes each layer as `layers/<id>_<k>.png` and pushes the flattened image into the shared library, which is then saved as `shared/<id>.png` too.

C. **One brush dab rewrites a whole layer.** A layer is one PNG (deflate-compressed). Any pixel change makes a new PNG whose bytes share nothing with the old one, so git stores the whole layer again (MBs per commit for a 4K layer).

D. **JSON that git cannot diff by line.** Most tabs write compact JSON (`serde_json::to_vec`: scene.json, room.json, mesh/*.json, ...): one line per document. A one-value change is a one-line diff of the entire document; text merges never work. About 20 saved types contain `HashMap`, whose key order changes between runs, so saving an unchanged document can still change bytes.

E. **No identity up front.** The only marker is `manifest.json` inside the zip (format, Kiln version); no module id, nothing in the first bytes. Kiln picks the module by extension (`suite::module_for`).

F. **Four zip writers**, three of them deflated and not crash-safe (brush, dialogue add-on, parts). Only `project::write_zip` goes through `util::files::save_with` (temp file, fsync, rename, `.bak`).

### What already works

- `util::files::save_with`: crash-safe writes.
- Zips are **Stored** (no compression). That is right for git: git compresses objects itself and delta-compresses similar blobs in packs, which only works when the bytes are not already deflated.
- The zip crate is built without the `time` feature, so entry timestamps are fixed: an unchanged entry gives the same bytes.
- **A Kiln merge driver exists**: git module `kiln_merge.rs` merges zips entry by entry, JSON by ids (with renumbering of clashing new ids), PNGs pixel by pixel against the base, text through `git merge-file`. `install_driver_once` registers it in `.git/config` and `.git/info/attributes` (`* merge=kiln`), only on the machine that ran Kiln.
- There is **no diff driver**: `git diff` on any Kiln document says "Binary files differ".

## 2. Proposal: one Kiln pack format

### 2.1 Pack files (every module document, autosave, .kbrush, .kasset)

A pack is a 32-byte header followed by an ordinary Stored zip.

```
offset  size  field
0       8     magic  89 4B 49 4C 4E 0D 0A 1A   ("\x89KILN\r\n\x1a", PNG-style: catches text-mode and truncation damage)
8       2     format (u16 LE), starts at 3
10      2     flags  (u16 LE), 0 for now
12      20    kind, ASCII, NUL-padded: "<module>" or "<module>/<kind>", e.g. "paint", "brushes/brush", "forge/asset"
32      ...   zip body (Stored, entries written with absolute offsets)
```

Why a prefix plus zip, not our own container: the zip body keeps every existing tool working (unzip, 7-Zip, `kiln_merge`, the zip crate); readers find a zip from its end, so a prefix is the same trick as self-extracting archives. The first 32 bytes are what Zirk asked for: `head -c 32 file` says "Kiln, format 3, paint". A fully custom container would win nothing for git and lose inspection.

Inside the zip:
- `kiln.json`, first entry: `{"kiln": "paint", "format": 3, "version": "<Kiln version>"}` (replaces manifest.json; readable by people who unzip).
- One canonical JSON per tab: `<tab>/doc.json`.
- Binary content as **content-addressed blobs**: `blob/<first 16 hex of SHA-256>.<ext>`, referenced from the JSON by that hash. The same bytes are stored once, whoever uses them.

### 2.2 Canonical JSON

- Pretty-printed, two spaces, one value per line, keys sorted (`BTreeMap`/sorted serializer), floats written the shortest way that reads back exactly.
- No `HashMap` in saved types (a test saves every module's example twice and checks the bytes are identical).
- Big numeric arrays (mesh vertices, curves) go to blobs, not JSON, so the JSON stays readable and small.

This one rule makes git's own deltas small, makes the diff driver output clean, and lets `kiln_merge` fall back to line merges.

### 2.3 Pictures as tiles

Layers and textures above 256x256 are saved as 256x256 tiles, each a PNG blob; fully transparent tiles are omitted. The JSON lists `tiles: [[x, y, hash], ...]`.

- A brush stroke changes a few tiles, so a commit adds tens of KB instead of the whole layer.
- Identical tiles (empty paper, copied layers, duplicates across documents) are stored once.
- Kiln keeps the encoded bytes of each tile with its hash in memory, so a save only encodes tiles that changed. This also fixes autosave re-encoding everything.
- Cost: a few % more bytes than one PNG per layer (PNG headers per tile), more zip entries. 256 is a guess to tune with a real painting (128 smaller deltas, 512 fewer entries).

Sounds, meshes and other binaries are blobs by hash, not tiled.

### 2.4 Shared library: once per project

- Inside a project, shared textures and sounds live only in the project's library document (`.kassets`); other documents store references (hash + name). A document opened outside its project and saved as a single file embeds what it uses (Save as single file).
- Each document saves only the shared items it references, not the whole window's library (fixes A). Paint stops saving the flattened copy; the shared entry points at the layer tiles or is rebuilt on load (fixes B).

### 2.5 Git: diff and merge drivers, committed

Kiln writes a committed `.gitattributes` at the project root (one block, kept up to date):

```
*.kpaint *.kpixel *.kphoto ... (every pack extension)   binary diff=kiln merge=kiln
```

and in `.git/config` (as `install_driver_once` does now, extended):
- `merge.kiln.driver = kiln --merge-driver %O %A %B %P` (exists).
- `diff.kiln.textconv = kiln --textconv` (new): prints the header, then each JSON entry as-is (it is already canonical), then one line per blob (`blob paint/layer 3 tile (2,5) 8c1f…  12 KB`). `git diff`, `git log -p` and Kiln's own changes view then show real changes. `diff.kiln.cachetextconv = true` keeps it fast.

Limits to know: GitHub and other web views do not run local drivers, so pull requests still show "binary". Teammates who never ran Kiln get git's normal binary behaviour (nothing breaks). Kiln's git module can add a picture diff of changed tiles later.

Size in git: Stored zip + canonical JSON + tiles means consecutive versions share most bytes, so `git gc` packs them as small deltas. Loose objects before gc are full copies; Kiln's git module can run `git gc --auto` after commits. Git LFS stays an option for huge source art but is not needed for this.

### 2.6 Autosave

Autosave writes only the documents that changed since the last autosave, one pack each in the session's autosave folder, instead of one zip for the whole session. With the tile cache, an autosave encodes only changed tiles. Later, only if measured slow: append changed entries to the pack (zip allows a new index at the end) and compact on a real save.

### 2.7 Size limit (GitHub refuses files over 100 MB, warns over 50 MB)

Git has no limit, GitHub does. A pack must not hold what makes files big:
- Imported media (sounds, reference pictures, meshes brought in from outside) stay normal files in the project folder, referenced by path; the pack holds only Kiln's own edit data. The shared library (.kassets) becomes an index of those files, not a copy.
- Kiln warns when a pack it saves passes 50 MB, says what is big in it, and offers Git LFS for that file type (opt-in; GitHub's free LFS quota is small).
- Autosaves live in the private, git-ignored folder and are never committed.

### 2.8 One reader and writer

`project::pack` (one module, replacing `write_zip`/`read_zip` and the three other zip writers):
- `write(path, kind, entries)` through `save_with` (temp, fsync, rename, `.bak`), with the tile and blob cache.
- `read(path) -> Pack { kind, format, entries }`, checks the header first:
  - not a Kiln file: refused with "This is not a Kiln file";
  - another module's kind: opened in that module instead;
  - newer format: opened read-only with "saved by a newer Kiln";
  - no header (today's files): refused, no migration (rule: no backward compatibility).
- `peek(path)` reads only 32 bytes, for Home's recent files, the file list and thumbnails.

### 2.9 Text files (.kchar, .kdlg, project.kproject, workspace.json)

They stay JSON (Godot reads .kdlg; people read the others) and get the same identity as their first key, written first and canonical:

```
{
  "kiln": "pose/character",
  "format": 1,
  ...
```

So the first bytes always read `{\n  "kiln": "<kind>"`. Replaces `kiln_character`, `"format": "kiln_dialogue"` (the Godot importer checks `kiln == "story/dialogue"` instead) and adds one to project.kproject. All written through `save_with`. `script_lines` reads .kdlg as JSON.

### 2.10 game.kgame

It must stay Godot's text config (the engine reads it). Two changes:
- Engine patch: `_save_settings_text` writes `; Kiln game settings (game.kgame), format 1` instead of Godot's "Engine configuration file" header, so the marker survives every engine save. Kiln checks that first line on open.
- One Rust reader and writer, `project::kgame` (sections, keys, values kept as Godot text, order and comments preserved), used by every Forge reader instead of the hand parsing. Nothing else changes: it is text, git diffs and merges it already.

## 3. Options considered

| Option | Identity | Git diff | Git size | Merge | Verdict |
|---|---|---|---|---|---|
| Today (Stored zip + manifest) | inside only | binary | whole PNGs per change | driver, local only | baseline |
| **Header + Stored zip + canonical JSON + tiles + drivers** | first 32 bytes | textconv | small deltas | existing driver, committed attributes | **recommended** |
| Own binary container | yes | textconv | same as above | rewrite merge | more work, loses unzip |
| Folder per document / per layer | n/a | native | best | native | rejected (too many files) |
| SQLite | magic | none | churn | none | rejected |
| Deflated zip | as chosen | textconv | bad (no deltas) | ok | no |
| All text (images base64 in JSON) | yes | native | +33%, poor deltas | text | no |

## 4. Work, in order (after Zirk's yes)

1. `project::pack` reader/writer with header, kind check, blob store and tests; switch `write_zip`/`read_zip` callers.
2. Canonical JSON helper in `project::entries` and the HashMap sweep; the save-twice test.
3. Shared library per project, references only, Paint without the flattened copy; imported media as files in the project; 50 MB warning.
3b. Autosave per changed document.
4. Tiles for Paint, Photo, Pixel, Tiles, Fonts glyphs, UI images; tile cache.
5. .kbrush, .kbrushes (brushes as blobs, not nested zips), .kasset, dialogue add-on onto `pack`.
6. JSON identity for .kchar, .kdlg (and the Godot importer), project.kproject.
7. git: committed `.gitattributes`, `--textconv` command, docs/modules note for git.
8. game.kgame: engine header patch (needs an engine rebuild, task 6) and `project::kgame`, Forge readers moved to it.

## 5. Questions for Zirk

1. Header + zip (recommended) or a fully own container?
2. Tile size 256 to start?
3. Kind names: module ids (`paint`, `story/dialogue`), fine?
4. Should Kiln's git module run `git gc --auto` after commits?
