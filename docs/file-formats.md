# Kiln file formats: audit and proposal

Status: v3 (2026-12-12), approved by the owner and being built: what is built and what is left is in docs/status/tasks.md (task 11). Section 7 lists the review fixes. Replaces task 10 in docs/status/tasks.md. No backward compatibility: old files are not read once this lands.

Goals (owner): every Kiln file says it is a Kiln file and which module wrote it; git diff and merge work; the repository does not grow much per commit. Rejected already: one folder per layer (too many files), SQLite (binary churn, no merges).

## 1. Audit

Sizes are estimates from the code (no real projects in the repository), for a mid-sized document.

| File | Written by | Contents | Typical size | Problems |
|---|---|---|---|---|
| Module documents (.kpaint .krig .kmodel .klevel .ktex .kstory .kfont .kaudio .kassets .kscribe .kslides .kcut .kpixel .kboard .knotes .kmind .kfx .kbrushes .kref .ktiles .kphoto .kvector .kplay .kui .kscenes .kdata; aliases .kbuild .kfoley .ksfx .kanim .kpose .kroom) | `project::write_zip` via shell/project_io.rs `save_to` | Stored zip: `<tab>/<doc>.json` per tab, binary entries (PNG, WAV, mesh .bin), `shared.json` + `shared/<id>.png`, `sounds.json` + `sounds/<key>.<ext>`, `manifest.json` `{"format":2,"kiln":ver}` | Text-only modules 10-500 KB; Paint/Photo/Pixel 2-50 MB; Model/Level 1-30 MB | See A to F below |
| Autosave `.kiln` | shell/saving.rs `autosave_now` | Same zip, whole session, plus `copy/<module>/...` | Sum of every open document | Rewritten whole on every autosave, re-encoding every shared texture each time |
| .kbrush | gfx/brush/model.rs `to_zip`, library.rs | Deflated zip: `brush.json`, `pic0..2.png` | 5-200 KB | Own zip writer, no manifest, deflated (no git delta), not `save_with` |
| .kbrushes | Brushes `save_entries` | Module zip holding `brush_NNN.kbrush`, each a deflated zip | 0.1-5 MB | Zip inside zip: merge and diff see one opaque blob per brush |
| .kchar | modules/model/tabs/pose/look/library.rs `keep` | Pretty JSON `{"kiln_character":1,...}` + a sibling .png | 2-10 KB | Plain `std::fs::write` (not crash-safe), own version key |
| .kdlg | Story export (dialogue/addon.rs), read by Godot's kiln_dialogue importer | JSON `{"format":"kiln_dialogue",...}` | 5-200 KB | Own marker; `formats::dialogue::script_lines` reads every non-.ink file as a zip, so a .kdlg there fails |
| Dialogue add-on zip | dialogue/addon.rs `write_zip` | Deflated zip of the add-on | small | Second zip writer, `File::create` (not crash-safe) |
| project.kproject | project/workspace.rs | Pretty JSON `About` (name, jam, folders, kinds, kiln_version) | < 2 KB | No Kiln/format marker; only the file name says what it is |
| workspace.json (Kiln data dir) | workspace.rs | Pretty JSON | < 50 KB | Not in git; fine, only needs the marker for consistency |
| .kasset | Forge parts.rs | Deflated zip of part files + part.json; history `v<N>.zip` | 10 KB-10 MB | Third zip writer, `File::create`, deflated |
| .khm / .rig (bundled in assets/humans) | build-time | Raw zlib stream | 200-700 KB | Internal, never in a user's repo; out of scope apart from the shared reader |
| game.kgame | Godot (patched, godot/patches/project.patch) and Forge (by hand, about 15 files) | Godot text config (`ConfigFile`), Godot's own `; Engine configuration file.` header | 1-20 KB | Text, diffs and merges fine. Forge parses it by hand in many places; any first line we add is lost when the engine saves, because `_save_settings_text` writes its own header |

### Problems with today's module documents

A. **Every document carries the whole shared texture library and sfx bank.** `collect_for` (shell/saving.rs) adds every texture in `self.shared` and the sfx bank to every save (shared *files* such as sounds and meshes go only into saves that include the Library). `shared` is one per window, not per module, so a .kpixel saved after opening a painting holds that painting's flattened image too. Each texture is also re-encoded to PNG on every save and autosave.

B. **Pictures are stored twice.** Paint writes each layer as `layers/<id>_<k>.png` and pushes the flattened image into the shared library, which is then saved as `shared/<id>.png` too.

C. **One brush dab rewrites a whole layer.** A layer is one PNG (deflate-compressed). Any pixel change makes a new PNG whose bytes share nothing with the old one, so git stores the whole layer again (MBs per commit for a 4K layer).

D. **JSON that git cannot diff by line.** Most tabs write compact JSON (`serde_json::to_vec`: scene.json, room.json, mesh/*.json, ...): one line per document. A one-value change is a one-line diff of the entire document; text merges never work. About 20 saved types contain `HashMap`, whose key order changes between runs, so saving an unchanged document can still change bytes.

E. **No identity up front.** The only markers are `manifest.json` (format, Kiln version) and a `kiln.json` (`{"version"}`) inside the zip; no module id, nothing in the first bytes. Kiln picks the module by extension (`suite::module_for`).

F. **Four zip writers**, three of them deflated and not crash-safe (brush, dialogue add-on, parts). Only `project::write_zip` goes through `util::files::save_with` (temp file, fsync, rename); `project::keep_backup` adds a `.bak` hard link for one caller (project_io.rs).

Out of scope (foreign or export formats, stay as they are): music export zip, game release zip, web export zip, .docx, mod zips read by kiln_mods.

### What already works

- `util::files::save_with`: crash-safe writes (temp file, fsync, rename, folder fsync).
- Zips are **Stored** (no compression). That is right for git: git compresses objects itself and delta-compresses similar blobs in packs, which only works when the bytes are not already deflated.
- The zip crate is built without the `time` feature, so entry timestamps are fixed: an unchanged entry gives the same bytes.
- **A Kiln merge driver exists**: git module `kiln_merge.rs` merges zips entry by entry, JSON by ids (with renumbering of clashing new ids), PNGs pixel by pixel against the base, text through `git merge-file`. `install_driver_once` registers it in `.git/config` and `.git/info/attributes` (`* merge=kiln`), only on the machine that ran Kiln.
- There is **no diff driver**: `git diff` on any Kiln document says "Binary files differ".

## 2. Proposal: text documents, a write-once project store, single-file packs

### 2.0 Constraints

- C1. Every Kiln file says, in its first bytes, that it is a Kiln file and which module/kind made it.
- C2. `git diff` shows real changes, also on GitHub; merges succeed whenever two people did not change the same thing.
- C3. A commit adds roughly what changed, not whole documents again, and not every intermediate save.
- C4. **No file over 48 MiB** in a repository (GitHub warns at 50 MB, refuses at 100 MB). Git LFS is not an answer (setup steps; project files must stay plainly tracked). A fully painted CG (4K, 40 layers) is 600 MB+ losslessly, so big art must span several files.
- C5. Not one file per layer or per document part.
- C6. Saving and autosaving stay fast; a crash or power loss never leaves a broken document or a corrupt shared record.
- C7. Works without git, and with plain git as long as people commit with `git add -A` (or Kiln's optional pre-commit hook); Kiln's git module handles everything itself.

Performance rule (owner, 2026-12-12): safety features must never slow saving or cause lag. Saves and autosaves encode and write on a worker thread (as autosave does today); the UI thread only takes the dirty-tile snapshot. Anything that would add visible time to a save is cut or moved off the save path.

### 2.1 Overview

Two forms of a document, chosen by where it lives:

| Form | When | Bytes |
|---|---|---|
| **Project document** | inside a Kiln project | canonical JSON text, first key `"kiln": "<kind>"`; binary data referenced by hash, stored in `kiln-store/` |
| **Single-file document** | outside a project, File > Save as single file, autosaves of untitled work | 32-byte `\x89KILN` header + Stored zip with the JSON and every blob it needs |

Why project documents are text, not a zip (review 5): they only hold JSON and hashes, so as plain text git's own diff and merge work everywhere (GitHub, teammates who never ran Kiln), and no textconv driver is needed. The first bytes `{"kiln": "paint"` still identify them (C1).

```
MyProject/
  project.kproject             canonical JSON, "kiln": "kiln/project", "id": <project uuid>
  .gitattributes               Kiln block (2.8)
  art/hero.kpaint              text, 100 KB-1 MB
  kiln-store/                  committed, add-only
    .gdignore
    0f/0f3a...e1.kblob         store pack, name = random 128-bit id, grouped by first 2 hex
  .kiln/                       private, git-ignored (exists today)
    store/sealed.json          packs this install has sealed (forever)
    store/lock                 pid + start time of the Kiln that owns the open pack
    store/index.cache          hash -> (pack, offset, length), rebuilt any time
    autosave/                  autosaved project documents + their private pack
    thumbs/                    document thumbnails for Home
```

### 2.2 The binary header (single-file documents, store packs, .kbrush, .kasset, session autosave)

```
offset  size  field
0       8     magic 89 4B 49 4C 4E 0D 0A 1A  ("\x89KILN\r\n\x1a", PNG-style)
8       2     format, u16 LE, starts at 3
10      2     flags, u16 LE, 0
12      20    kind, ASCII, NUL-padded: "paint", "store/pack", "brushes/brush", "forge/asset", "session/autosave"
32      ...   body: a Stored zip (documents) or a record stream (store packs)
```

`project::pack::peek(path)` tells the three cases apart from the first bytes: `\x89KILN` (binary Kiln), `{` + `"kiln"` first key (text Kiln), anything else (not Kiln, refused). Another module's kind opens in that module; a newer format opens read-only; today's files (no identity) are refused, no migration.

Step 1 of the work includes a test that the zip crate writes correct absolute offsets after the 32-byte prefix and reads the result back, and that `unzip` opens it.

### 2.3 Inside a document

Top level of the JSON (text form; the same JSON is `doc.json` in the single-file zip):

```
{
  "kiln": "paint",
  "format": 3,
  "version": "<Kiln version>",
  "project": "<project uuid>",
  "tabs": { "paint": { ... }, ... }
}
```

- Binary data is a **blob reference**: `{"blob": "<32 hex>", "kind": "tile", "w": 256, "h": 256, "fmt": "rgba8"}`. Data over 8 MiB (long audio, big meshes) is a list of chunk references, each at most 8 MiB.
- Pictures are tile tables (2.6).
- The shared texture library and the sfx bank are no longer copied into each document (2.7). Paint no longer saves a flattened copy.
- Single-file form only: `blob/<32 hex>` entries in the zip, and `thumb.png` (small) for Home.

### 2.4 Canonical JSON

- Pretty, two spaces, one value per line, `\n`, final newline. `kiln`, `format`, `version`, `project` first, then keys sorted. serde_json is built with `preserve_order`, so sorting is an explicit pass over `Value` (in `project::canonical`), not something serde does.
- `f32` fields are written as `f32` (shortest form that reads back), never widened through `json!` (`0.85`, not `0.8500000238418579`).
- No `HashMap` or `HashSet` in saved types (BTreeMap/BTreeSet or sorted Vec).
- Big numeric arrays (vertices, indices, samples) are blobs.
- Tests per module: saving twice gives identical bytes; load-save-load is lossless.
- Text merges can produce duplicate ids; every load validates and reports through `project::note_damage` (exists).

### 2.5 The project store

**Where.** `kiln-store/` at the Kiln project root, committed, with `.gdignore`. Never under `.kiln/` (git-ignored).

**Pack file.** `<2 hex>/<32 hex>.kblob`: the name is a fresh random 128-bit id (review 1), so two packs can never share a name, whatever the branches, machines, copied settings or resets. The binary header's flags are followed by a 16-byte writer id (debugging only). Then records:

```
record = magic "KR" (2) | crc32 of the rest (4) | hash (16) | encoding (1) | length (u32 LE) | bytes
```

- `hash` = first 16 bytes of SHA-256 over `(encoding, kind, w, h, pixel format, bytes of the decoded content)` (review 13). For tiles that is raw RGBA, so a newer PNG encoder never duplicates a tile and two different shapes never collide.
- Encodings: PNG for tiles, raw, mesh, WAV/FLAC chunk.

**Pack size.** At most 48 MiB including header. Records are at most 8 MiB, so a pack is sealed when the next record would not fit.

**Add-only.** No normal operation ever deletes or rewrites a sealed pack (review 2): no automatic small-pack merging (review 12). The file count is about (art size / 48 MiB) + one small pack per commit that added art; the `<2 hex>/` folders keep any one folder short.

**Open pack and sealing** (review 3, 15).
- Each running Kiln owns one open pack, made on the first save that needs it. `.kiln/store/lock` holds pid and process start time; a lock whose process is gone is taken over.
- On creation Kiln runs `git add --intent-to-add` on it (when the project is in git), so `git commit -a` and GUIs include it, and `git clean` leaves it alone.
- **Sealed** means never appended to again. A pack is sealed, and recorded in `.kiln/store/sealed.json` forever, when: it is full; Kiln's git module stages or commits it; or before Kiln runs stash, checkout, reset, revert, cherry-pick, pull or merge. No `git ls-files` per save; without git, packs seal only when full.
- **Seal-time compaction** (review 4): an open pack was never shared, so just before sealing Kiln rewrites it keeping only records referenced by the project's documents in the working tree. Intermediate tiles from repeated Ctrl+S between commits never reach history.

**Saving a project document** (C6).
1. Take the dirty tiles from the editor's own tracking (2.6); encode and hash only those.
2. Records the store lacks go to the end of the open pack; fsync the pack (and its folder when the pack is new).
3. Write the document through `util::files::save_with`.
A crash before 3 leaves the old document and unused records. On indexing, the *open* pack's unindexed tail is verified record by record (magic, CRC; then decode and check the hash), and the file is cut at the first bad record, so a power loss with a zero-filled tail can never be deduplicated against (review 9).

**Reading.** Short-lived file handles and positioned reads, no memory maps (review 8): on Windows a mapped file blocks git's unlink during checkout and reset; on Linux a replaced mapped file gives SIGBUS. The index comes from `.kiln/store/index.cache`, keyed by pack name and size; new packs are walked by record headers.

**Pulls and checkouts while Kiln is open** (review 16). A hash not in the index triggers a rescan of `kiln-store/` before it counts as missing. The existing "changed outside Kiln" handling (`live_seen`, project_io.rs) also rescans.

**Missing data** (review 3, 17). Kiln looks for a missing hash, in order: the index after a rescan; the autosave pack; other open projects' stores; **git history** (`git log --all` over `kiln-store/`, read with `git cat-file --batch`). What it finds is copied into the open pack. Only then does the tile show a checkerboard and Kiln names the document and project (from the `project` uuid). Saving keeps missing hashes as they are, never the checkerboard.

**Rewrite store** (Project menu, destructive, review 2). Collects every hash referenced by documents at every branch and tag tip (`git for-each-ref`) plus the working tree and autosaves, writes new full packs, deletes the old ones, and warns that other people's unpushed branches may still need old packs (they are recovered from history by the step above as long as history keeps them). Never automatic.

**What goes in the store.** Data Kiln makes: picture tiles, meshes, recorded or edited sounds, brush tips. Files the person imported (WAV, PNG, GLB) stay normal project files referenced by path.

### 2.6 Pictures as tiles; change tracking

- Store tiles are 256x256 (a multiple of Paint's 64 px edit tiles, `paint/buf.rs` TILE). Fully transparent tiles are not stored.
- JSON per layer: `"tiles": [[x, y, "<hash>"], ...]` sorted by y then x.
- **No full re-hash on save** (review 10). Paint already marks touched 64 px tiles; a store tile is dirty when any of its 16 edit tiles is. Photo, Pixel, Tiles, Fonts and UI design get the same dirty marking (step in the work list); until a module has it, it hashes only layers whose revision changed.
- A tile cache keeps (layer, tile) -> (hash, encoded bytes) so unchanged tiles are never encoded again.

### 2.7 Shared textures and sounds across documents (review 6)

Today modules point at shared textures by a window-local `u32` id (Rig 2D `shared_tex`, `next_id` in shared.json). That ends:
- A **texture reference** is `{"source": "art/hero.kpaint", "part": "layer:3" | "flat", "pixels": <tile table>}`. The consumer keeps the tile table it last used (free, thanks to dedup), so it opens even if the source is gone or not loaded.
- References **always follow their source** (owner, 2026-12-12): on open, and when the source is saved in the same window, a consumer whose source has newer pixels updates; no per-reference switch. The kept tile table is only a fallback for a missing source; it costs a list of hashes in the consumer's JSON, nothing at save time. A source's "flat" image is computed on demand from its layers, never stored.
- Kiln-made textures with no source document (generated, imported then edited) live in the Library document (.kassets), referenced the same way with `source` = the Library.
- The sfx bank is saved only in the Library document; sounds are referenced by Library path + sound id.

### 2.8 git

Kiln writes a `.gitattributes` in the **Kiln project root** (attributes apply to everything below it, so a monorepo or a nested git root works), one Kiln-owned block:

```
# Kiln (written by Kiln, do not edit this block)
*.kpaint *.kpixel ... (every document extension)  text eol=lf merge=kiln
kiln-store/**  binary
```

- Documents are text, so git and GitHub diff and merge them with no setup. `merge=kiln` adds id-aware merging (and pixel merging of a tile changed on both sides) where Kiln has registered its driver; elsewhere git's text merge applies, and the load-time validation catches duplicate ids.
- Today's `* merge=kiln` line in `.git/info/attributes` (`install_driver_once`) is removed: it routed every file through Kiln. The driver flag stays `--git-merge-driver`.
- **The merge driver reads the other side's tiles** (review 7): git only passes three document blobs, so records missing from the working tree are read with `git cat-file --batch` from the packs at `MERGE_HEAD`, `REBASE_HEAD` or `CHERRY_PICK_HEAD` and the merge base, then added to the open pack.
- No textconv driver needed. Kiln's own Changes view draws changed tiles as pictures.

**Kiln's git module.**
- Every commit path (including the per-file `add -- <file>` ones in vcs.rs) first checks that every hash in the staged documents is in a staged or committed pack, fetches it from history if not (2.5 Missing data), and stages the packs.
- Seals the open pack before stash, checkout, reset, revert, cherry-pick, pull, merge. Stash runs with `-- ':(exclude)kiln-store'`: packs are add-only, leaving them in place is always safe.
- After a revert, restores `kiln-store/` from HEAD (`git checkout HEAD -- kiln-store/`), so a revert never removes a pack others now dedup against.
- "Restore this version" of a document also fetches its tiles from that commit.
- Warns before a push with any file over 48 MiB; pushes a first big upload in batches (GitHub caps one push at 2 GB).
- Optional pre-commit hook (offered once in the git module, also documented for plain-git teammates): runs `kiln --check-commit`, which does the hash check above.

### 2.9 Autosave (review 4, 18)

- **Project documents**: autosave writes only changed documents, as text, into `.kiln/autosave/`, and their new tiles into a private autosave pack there, never into `kiln-store/`. A real save moves the records it needs into the open store pack. The autosave pack is deleted when nothing autosaved references it.
- **Untitled documents, documents outside a project, `copy/<module>` instances**: the per-session autosave in Kiln's data folder stays, as a single-file pack (kind `session/autosave`), written only when something in it changed.
- Recover lists both: the session file (as today) and each project's `.kiln/autosave/` newer than its document.

### 2.10 Moving, copying, sending

- Moving or renaming documents inside the project: fine.
- File > **Save as single file**: header + zip with every blob and a thumbnail. To send a document or take it out of the project.
- Opening a single-file document inside a project: its blobs go to the store on the next save, and it becomes a project document.
- Importing or dropping a project document from another project through Kiln copies its records into this store.
- Home thumbnails come from `.kiln/thumbs/` (written on save), or `thumb.png` in single files.

### 2.11 One reader and writer

`project::pack` replaces `project::write_zip`/`read_zip` and the other Kiln zip writers (brush, dialogue add-on, Forge parts). Every reader goes through it: shell, Home, overview, auto-export, `formats::dialogue::script_lines`, git module. Sketch: `peek`, `read(path, store) -> Doc`, `write(path, doc, Form::Project | Form::SingleFile)`, `Store::{open, get, put, seal, rescan, find_missing, rewrite}`.

### 2.12 Other files

- **.kbrush**: single-file pack (`brushes/brush`), it travels alone. **.kbrushes**: brushes as entries, not zips in a zip.
- **.kasset**: single-file pack (`forge/asset`).
- **.kchar, .kdlg, project.kproject**: canonical JSON, `"kiln"` first (`pose/character`, `story/dialogue`, `kiln/project`). The Godot dialogue importer checks `kiln == "story/dialogue"`; `script_lines` reads .kdlg as JSON. Written through `save_with`.
- **game.kgame**: Godot text config. Engine patch: `_save_settings_text` writes `; Kiln game settings (game.kgame), format 1` as its header, so the marker survives engine saves (engine rebuild, task 6). `project::kgame` reads and writes it (sections, keys, Godot-text values, order); Godot drops other comments on its next save, so Kiln does not rely on them. Exported games use `project.binary`, where no header applies.

## 3. Options considered

| Option | Verdict |
|---|---|
| Today (zip with everything in each document) | Fails C1, C3, C4 |
| One self-contained file per document | Fails C4 for full CGs |
| Splitting big documents into `.2`, `.3` parts | Breaks on file-manager moves, crash safety, merges |
| Git LFS | Fails C7 (setup, quotas) |
| Folder per document or layer | Fails C5 |
| SQLite | Binary churn, no merges |
| Project documents as header + zip (v2) | Binary to everyone without Kiln's driver (fails C2 on GitHub) |
| Growing store packs; automatic small-pack merging (v2) | Clashes across branches; history inflation; deleting packs loses data on other branches |
| **Text project documents + add-only write-once store + single-file packs** | **Recommended** |

## 4. Known costs and risks

- History keeps every tile ever committed; Rewrite store only cleans the working tree. Gigabytes of art strain any git host; this keeps each commit to what changed.
- Plain-git teammates must commit new `kiln-store/` files (`git add -A`, intent-to-add makes `commit -a` work too, or the hook).
- File count grows by one small pack per art commit; no automatic merging (by choice, see review 2 and 12).
- A document copied out by hand loses its pictures until found again (history, other projects) or saved as a single file.
- With Dropbox/Syncthing and no git, the open pack grows until full and the sync tool re-sends it on each save.

## 5. Work, in order (after the owner's yes)

1. `project::pack`: binary header, peek, single-file read/write, the prefix-zip test; `project::canonical` (sorted pass, f32), text documents.
2. HashMap/HashSet/`json!` sweep in saved types; save-twice and round-trip tests per module.
3. Every reader and writer on `project::pack` (shell, Home, overview, auto-export, dialogue, git, brush, parts, add-on).
4. Shared textures and sfx as references (2.7); Paint without the flattened copy; imported media as project files.
5. `Store`: records with CRC, random pack names, index cache, lock, sealing + seal-time compaction, tail verification, rescan, missing-data search (incl. git history); tests: crash mid-append, zero-filled tail, two processes, missing tiles, branch switch.
6. Tiles and dirty tracking: Paint (64 px marks), then Photo, Pixel, Tiles, Fonts, UI design; tile cache; blob chunking.
7. Autosave split (project `.kiln/autosave/` + session file), Recover.
8. git: `.gitattributes` block, drop `* merge=kiln`, merge driver with other-side records, commit checks on every path, seal before git operations, stash exclusion, revert restore, restore with tiles, 48 MiB push warning, batched first push, optional pre-commit hook, Rewrite store.
9. Text files' identity (.kchar, .kdlg + Godot importer, project.kproject with project uuid).
10. game.kgame header patch (engine rebuild) and `project::kgame`.

## 6. Open questions

1. Tile size 256 (aligned to Paint's 64)?
2. Kind names as listed?
3. Folder name `kiln-store/`?

## 7. Review log (2026-12-12)

An independent review of v2 found 28 points. Taken: 1 random pack names; 2 no pack deletion except the explicit Rewrite store, revert restores the store; 3 intent-to-add, commit checks, seal before git operations, stash exclusion, history search, optional hook, C7 reworded; 4 private autosave pack + seal-time compaction; 5 project documents as text; 6 reference scheme (2.7), audit A corrected; 7 merge driver reads other-side records; 8 no memory maps; 9 CRC + tail verification + folder fsync; 10 dirty tracking; 11 chunks of 8 MiB, 48 MiB packs, 2 GB push; 12 no small-pack merging; 13 hash includes shape; 14 lock with pid and start time, sync tools noted; 15 seal record in `.kiln/`; 16 rescan on miss; 17 project uuid, record copy on import, keep missing hashes, thumbnails; 18 autosave split; 19 attributes in project root, old line removed, flag name, no textconv; 20 canonical pass, f32, HashSet; 21 prefix-zip test; 22-26 audit corrections. Not taken: 3e (mirroring unsealed records into `.kiln/`): intent-to-add already protects the open pack from `git clean`, and saved records are recoverable from autosave or history.
