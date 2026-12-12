# Kiln file formats: audit and proposal

Status: proposal v2 (2026-12-12), project store design, under review. Replaces task 10 in docs/status/tasks.md. No backward compatibility: old files are not read once this lands.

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

## 2. Proposal: Kiln packs, canonical JSON and a project store

### 2.0 Constraints this design answers

- C1. Every Kiln file says, in its first bytes, that it is a Kiln file and which module/kind made it.
- C2. `git diff` shows real changes; merges of two people's work succeed whenever they did not change the same thing.
- C3. A commit adds roughly what changed, not whole documents again.
- C4. **No file over 50 MB in a repository** (GitHub warns at 50 MB, refuses at 100 MB). Git LFS is not an answer: too many setup steps, and project files must stay plainly tracked. A fully painted CG (4K, 40 layers) is 600 MB+ even losslessly compressed, so big art must span several files.
- C5. Not one file per layer or per document part (Zirk: too heavy).
- C6. Saving and autosaving stay fast; a crash never leaves a broken document.
- C7. Works for one person without git, and for teams with plain git (no Kiln-only git setup required for correctness).

### 2.1 Overview

- A **document** (`hero.kpaint`, `level1.klevel`...) is a *pack*: a 32-byte Kiln header followed by a Stored zip holding canonical JSON and references (hashes) to binary data.
- Inside a Kiln project, the binary data (picture tiles, meshes, recorded sounds) lives once in the **project store**, `kiln-store/`, in write-once *store packs* of at most 50 MB.
- Outside a project (or with File > Save as single file), a document keeps its binary data inside its own zip, so it is self-contained.
- Text files (.kchar, .kdlg, project.kproject) are canonical JSON whose first key names the kind. game.kgame keeps Godot's format with a Kiln header line.

```
MyProject/
  project.kproject             text, canonical JSON
  art/hero.kpaint              pack: header + zip(kiln.json, paint/doc.json)  ~100 KB-1 MB
  art/bg_forest.kpaint
  levels/level1.klevel
  kiln-store/                  committed
    .gdignore                  so Godot never scans it
    3f9a21c0-0001.kblob        store pack, sealed, 50 MB
    3f9a21c0-0002.kblob        store pack, sealed, 8 MB (from one commit)
    b71e0d44-0001.kblob        a teammate's
  .kiln/                       private, git-ignored (exists today)
    store.lock                 one writer per pack
    store-index.cache          rebuilt any time
```

### 2.2 The header (every binary Kiln file)

```
offset  size  field
0       8     magic 89 4B 49 4C 4E 0D 0A 1A  ("\x89KILN\r\n\x1a", PNG-style: not text; catches text-mode copies and truncation)
8       2     format, u16 LE, starts at 3
10      2     flags, u16 LE, 0
12      20    kind, ASCII, NUL-padded: "paint", "story/dialogue", "brushes/brush", "forge/asset", "store/pack", "session/autosave"
32      ...   body
```

For documents the body is a Stored zip (readers find a zip from its end, so the prefix is the same trick as self-extracting archives; unzip and 7-Zip still open it). For store packs the body is a record stream (2.5).

Reading: `project::pack::peek(path)` reads 32 bytes. Not Kiln: "This is not a Kiln file". Other kind: opened in the module that owns it. Newer format: read-only with "saved by a newer Kiln". No header (today's files): refused, no migration (no backward compatibility).

### 2.3 Inside a document

- `kiln.json` (first entry): `{"kiln": "paint", "format": 3, "version": "<Kiln version>", "store": "project" | "inline"}`.
- `<tab>/doc.json` per tab: canonical JSON (2.4). Binary data is referenced as `{"blob": "<32 hex>", "w": 256, "h": 256}` or, for tiled pictures, a tile table (2.6).
- `blob/<32 hex>.<ext>`: only when `"store": "inline"` (outside a project, or saved as a single file).
- Nothing else. The window's shared library and sound bank are no longer copied into every document (fixes A); Paint no longer saves a flattened copy (fixes B).

### 2.4 Canonical JSON (documents and text files)

- Pretty-printed, two spaces, one value per line, object keys sorted, floats in the shortest form that reads back exactly, `\n` line ends, final newline.
- No `HashMap` in saved types (BTreeMap or sorted Vec). A test saves each module's sample twice and checks the bytes are identical, and load-save-load is lossless.
- Large numeric arrays (vertices, indices, curve samples, audio) are blobs, never JSON.
- Text files put their identity first: `{"kiln": "pose/character", "format": 1, ...}` (serializer writes `kiln` and `format` before the sorted rest).

### 2.5 The project store

**Where.** `kiln-store/` at the Kiln project root (the folder with project.kproject), committed. `.kiln/` cannot be used: it is git-ignored on purpose. A `.gdignore` keeps Godot's importer out.

**Store pack file** (`<writer>-<seq>.kblob`): header (kind `store/pack`), then records until the end of the file:

```
record = hash (16 bytes) | encoding (1 byte: 1 PNG, 2 raw, 3 mesh, 4 WAV...) | length (u32 LE) | bytes
```

- `hash` is the first 16 bytes of SHA-256 of the *decoded content* (raw RGBA pixels for a tile, not the PNG bytes), so a newer PNG encoder never duplicates a tile.
- `writer` is a random 8-hex id made per Kiln install (in Kiln's settings, nothing personal). `seq` counts up.
- No index inside the file: records are self-describing. Kiln builds a map hash -> (pack, offset, length) by walking record headers (seeks only; a 50 MB pack of 64 KB tiles is ~800 seeks), cached in `.kiln/store-index.cache` keyed by each pack's name and size.

**Write-once rule.** A pack can be appended to only while it is *open*: written by this Kiln, not yet committed, under 50 MB. It becomes *sealed* when it reaches 50 MB or when it appears in a commit (Kiln checks `git ls-files` before appending, and Kiln's git module seals on commit). A sealed pack is never modified again. Consequences:
- No merge can ever conflict on a pack: two branches only ever add different new files.
- Plain git, GitHub web merges, and people who never ran Kiln are all fine.
- Git stores each pack's bytes once (no growing-file churn of loose objects).
- One open pack per running Kiln: `.kiln/store.lock` names the pack each process owns, so two Kiln windows never append to the same file.

**Saving a document** (store mode):
1. Encode only tiles whose pixels changed (cache: tile pixels hash -> encoded bytes); hash them.
2. Hashes the store does not have yet are appended to the open pack; then `fsync`.
3. The document (JSON + hashes) is written with `util::files::save_with` (temp file, fsync, rename, `.bak`).
A crash before step 3 leaves the old document intact plus unused records. A crash in the middle of step 2 leaves a cut-off last record: readers ignore a record whose length runs past the end, and the next append truncates it first.

**Opening a document.** Read the JSON, look each hash up in the index map, read the bytes from the pack (memory-mapped). A hash found nowhere: that tile shows a checkerboard, and Kiln says which document lost data and offers to find it (2.9) instead of failing to open.

**Small packs.** Sealing on commit leaves one small pack per commit that touched art. When there are more than 16 sealed packs under 50 MB from any writer, Kiln merges them into one (a new file by this writer; the old ones are deleted in the same commit). Full packs are never rewritten. Total files stay about (art size / 50 MB) + 16.

**Compact store** (Project menu, on demand): walks every document in the working tree, keeps referenced records, writes new full packs, deletes the old ones. Git history keeps the old bytes (true of any tracked art). Suggested only when unreferenced data passes, say, 30% of the store.

**What goes in the store.** Data Kiln makes: picture tiles, meshes, recorded or edited sounds, brush tips. **Not** files the person imported (WAV, PNG, GLB...): those stay normal project files, referenced by path, because Godot and other tools use them as they are. The Library (.kassets) becomes an index of those files.

### 2.6 Pictures as tiles

- Layers, textures and canvases larger than 256x256 are cut into 256x256 tiles; each tile is a record in the store (or a `blob/` entry inline). Fully transparent tiles are not stored.
- The JSON lists `"tiles": [[x, y, "<hash>"], ...]` per layer.
- A brush stroke changes a few tiles, so a commit adds tens of KB, not the layer. Identical tiles (copied layers, the same picture in two documents) are stored once.
- 256 is a starting guess, to tune on a real CG (128: finer deltas, more records; 512: fewer records).

### 2.7 git

Kiln writes a committed `.gitattributes` at the project root (one Kiln-owned block, refreshed when Kiln adds a pack extension):

```
# Kiln
*.kpaint *.kpixel *.kphoto ... (every document extension)  binary diff=kiln merge=kiln
kiln-store/*.kblob  binary -diff
```

In `.git/config` (as `kiln_merge::install_driver_once` does today, extended):
- `merge.kiln.driver = "<kiln>" --merge-driver %O %A %B %P`: exists. Documents are small zips of JSON, so its entry-by-entry JSON merge applies directly; tile tables merge per layer.
- `diff.kiln.textconv = "<kiln>" --textconv`, `diff.kiln.cachetextconv = true`: new. Prints the header line, each JSON entry as it is (already canonical), then one line per tile (`tile Lineart (2,5) 8c1f02ab 14 KB`). Example:

```diff
--- a/art/hero.kpaint
+++ b/art/hero.kpaint
@@ kiln: paint, format 3 @@
       "name": "Lineart",
-      "opacity": 1.0,
+      "opacity": 0.85,
@@ pictures @@
-tile Lineart (2,5)   8c1f02ab  14 KB
+tile Lineart (2,5)   e41d9a70  15 KB
+tile Lineart (3,5)   07bb12fe   9 KB
```

Without the drivers (teammate without Kiln, GitHub): documents show as binary and git's merge marks a clash, as today; nothing breaks, and packs never clash.

Kiln's git module: commits `kiln-store/` together with documents (a document is never committed without its new packs), seals the open pack on commit, warns before pushing if any file is over 50 MB, and can run `git gc --auto` after commits.

### 2.8 Autosave

Autosave writes only documents changed since the last autosave, one pack each, in `.kiln/autosave/` (git-ignored), header kind `session/autosave`. New tiles go to the open store pack like a normal save (they are needed anyway), so an autosave is only JSON + new tiles. If measured slow later: append to the autosave zip and compact on a real save.

### 2.9 Moving, copying, sending documents

- Moving or renaming a document inside the project (Kiln or a file manager): fine, the store does not care where documents are.
- File > **Save as single file**: writes a copy with `"store": "inline"` and every blob it needs inside. Used to send a document to someone or take it out of the project.
- Opening an inline document inside a project: its blobs move to the store on the next save.
- Opening a store document whose tiles are missing (copied out of its project, or restored with plain git after a Compact): Kiln names the missing data, shows checkerboards, and searches other open projects' stores for it.
- Kiln's own "restore this version" (git module) restores the old document *and* re-adds any tiles it needs from that commit's packs.

### 2.10 One reader and writer

`project::pack` replaces `project::write_zip` / `read_zip` and the three other zip writers (brush, dialogue add-on, Forge parts). Everything that reads a document goes through it: the shell, Home thumbnails and recent files, the overview, auto-export, `formats::dialogue::script_lines`, the git module. API sketch:
- `peek(path) -> Header`
- `read(path, store: Option<&Store>) -> Doc { kind, format, entries, blobs: lazy }`
- `write(path, kind, entries, blobs, mode: Store | Inline)`
- `Store::open(project_root)`, `Store::get(hash)`, `Store::put(hash, encoding, bytes)`, `Store::seal()`, `Store::compact()`.

### 2.11 Other files

- **.kbrush**: a pack (`brushes/brush`) with inline blobs; it travels alone, so always inline. **.kbrushes**: brushes as entries, not zips inside the zip.
- **.kasset** (Forge parts): a pack (`forge/asset`), inline.
- **.kchar, .kdlg, project.kproject**: canonical JSON with `"kiln"` first (`pose/character`, `story/dialogue`, `kiln/project`); the Godot dialogue importer checks `kiln == "story/dialogue"`; `script_lines` reads .kdlg as JSON. Written through `save_with`.
- **game.kgame**: stays Godot's text config. Engine patch: `_save_settings_text` writes `; Kiln game settings (game.kgame), format 1` instead of Godot's "Engine configuration file" header, so the marker survives every engine save (needs an engine rebuild, task 6). One Rust reader/writer `project::kgame` (sections, keys, Godot-text values, order and comments kept) replaces Forge's hand parsing.

## 3. Options considered

| Option | Verdict |
|---|---|
| Today (Stored zip + manifest, everything inside each document) | Fails C1, C3, C4 |
| One self-contained file per document, tiles inside | Fails C4: a full CG exceeds 100 MB |
| Split big documents into `x.kpaint`, `x.kpaint.2`... | Breaks on file-manager moves, multi-file crash safety, per-part merges, re-sharding |
| Git LFS for big files | Fails C7: setup steps, quotas |
| Folder per document or per layer | Fails C5 |
| SQLite | Binary churn, no merges |
| Fully own container instead of a zip body | More work, loses unzip, no gain |
| Growing (append-forever) store packs | Merge clashes on a pack across branches, loose-object churn, Compact conflicts |
| **Header + Stored zip documents, write-once project store** | **Recommended** |

## 4. Known costs and risks

- A document copied out of its project by hand has no pictures until "Save as single file" (2.9). Clear message, but people will hit it.
- History keeps every tile ever committed; Compact only cleans the working tree. A repository with gigabytes of art strains any git host; this design only keeps each commit to what changed.
- Opening a project reads every pack's record headers once (cached afterwards).
- More moving parts than one-zip-per-document: the store, sealing, the lock, Compact. Each is small and testable without a UI.
- Godot export and any tool that wants a flattened picture must go through Kiln (auto-export already does).

## 5. Work, in order (after Zirk's yes)

1. `project::pack`: header, peek, read/write of document packs (inline mode), tests.
2. Canonical JSON serializer and the HashMap sweep; save-twice and round-trip tests per module.
3. Move every reader and writer to `project::pack` (shell, Home, overview, auto-export, dialogue, git, brush, parts, add-on zip).
4. Stop copying the shared library and sound bank into every document; Paint without the flattened copy; imported media as project files, Library as an index.
5. `Store`: packs, records, index cache, lock, sealing, missing-data handling; store mode in `project::pack`; tests (crash mid-append, two writers, missing tiles).
6. Tiles for Paint, Photo, Pixel, Tiles, Fonts, UI images; tile cache.
7. Autosave per changed document.
8. git: committed `.gitattributes`, `--textconv`, commit store with documents, seal on commit, 50 MB push warning, small-pack merging, Compact, restore with tiles.
9. Text files' identity (.kchar, .kdlg + Godot importer, project.kproject).
10. game.kgame header patch (engine rebuild) and `project::kgame`.

## 6. Open questions

1. Tile size 256 to start?
2. Kind names as listed (module ids, `story/dialogue`...)?
3. Folder name `kiln-store/`?
4. Small-pack merge threshold 16, Compact suggestion at 30% unused?
