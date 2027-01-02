# Dependencies

What the new folders use that Kiln did not write. Adding anything here needs the user's yes first. `old/docs/dependencies.md` is the list of the old Kiln: a line comes over when its piece does.

## Rules
- Before writing a helper, look for a well-kept crate. When ours is barely better, take the crate. When the job is one line, write the line where it is needed.
- Check the licence first, that of the crates it brings along too. Never GPL, AGPL or LGPL. A crate that offers a choice of licences is used under MIT or Apache-2.0.
- Each folder lists what it uses itself in its own `Cargo.toml`. The exact versions are in `Cargo.lock`.

## Crates

| Crate | Version | Licence | What it is | What Kiln uses it for |
|---|---|---|---|---|
| arboard | 3.7 | MIT or Apache-2.0 | the system's clipboard | copying and pasting pictures (`system::clipboard`), on Wayland too |
| bytemuck | 1.25 | Zlib, Apache-2.0 or MIT | numbers as the bytes that the graphics card reads | what the mixer and the layers hand to the card (`gpu::mixer`, `layers::card`), and the pixels that `filters` hands to the blur of `base`. Comes with eframe anyway |
| crc32fast | 1.5 | MIT or Apache-2.0 | checksums | finding damaged data in `project-data/` (`documents::data`) |
| data-url | 0.3 | MIT or Apache-2.0 | reads links that hold a file | pictures from a web page (`saving::brought`) |
| dirs | 7.0 | MIT or Apache-2.0 | finds the user's folders on each system | Kiln's own folders (`settings::folders`), the folder for new projects (`project::list`). Brings option-ext (MPL-2.0: changes to that crate itself must be shared, using it is free) |
| eframe | 0.38 | MIT or Apache-2.0 | opens a window for egui | A copy with a repair, see below. Kiln's window (`kiln::start`) and the one of the gallery (`crates/gallery/examples/gallery.rs`). Brings winit and glutin (Apache-2.0), wgpu to draw with the graphics card (MIT or Apache-2.0), arboard and smithay-clipboard to copy and paste (MIT or Apache-2.0, MIT; clipboard-win on Windows is BSL-1.0), and the crates that talk to each system (MIT, Apache-2.0, ISC, Zlib, BSD-3-Clause) |
| egui | 0.38 | MIT or Apache-2.0 | draws interfaces | the whole interface (`look/`, `controls/`, `panels/`, `work/`, `code/`, `commands/`, `saving/`, `window/`, `paint/`, `paint_module/`). A copy with a repair, see below. Brings the fonts reader skrifa and its family (MIT or Apache-2.0) |
| encoding_rs | 0.8 | (MIT or Apache-2.0) and BSD-3-Clause | reads text that is not UTF-8 | dictionaries with old accents (`base::spelling`) |
| flate2 | 1.2 | MIT or Apache-2.0 | gzip | `.tar.gz` archives (`downloads::unpack`), the list of what Kiln is made with (`crates/kiln/build/credits.rs`, `preferences::about`) |
| frizbee | 0.13 | MIT | search that forgives missing letters | search as you type (`base::text::search`) |
| getrandom | 0.4 | MIT or Apache-2.0 | random numbers of the system | the id of a new project (`project::project`), of a canvas, a node or a group (`nodes::id`), names of the files in `project-data/` (`documents::data`, `documents::in_git`) |
| gilrs | 0.11 | Apache-2.0 or MIT | hears game controllers | their buttons, and those of graphics tablets that say they are one, as shortcuts (`system::controllers`). Holds the list of controllers of [SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB) (Zlib). Brings vec_map and fnv (MIT or Apache-2.0); on Linux libudev-sys and nix (MIT) and inotify (ISC); on Windows windows (MIT or Apache-2.0). On Linux Kiln then needs the system's own libudev to start (part of systemd, LGPL-2.1, linked and never shipped, as glibc is), and its headers to be built (`libudev-dev`) |
| gix-url | 0.41 | MIT or Apache-2.0 | reads the addresses of git repositories | `https://`, `ssh://` and `git@host:path` addresses (`git::address`). Brings unicode-normalization (also Unicode-3.0) and tinyvec (Zlib, MIT or Apache-2.0) |
| hex | 0.4 | MIT or Apache-2.0 | bytes as hex and back | the names of pieces in a document (`documents::pieces`) |
| humansize | 2.1 | MIT or Apache-2.0 | file sizes for people | "3.4 kB" (`base::text::size_text`) |
| image | 0.25 | MIT or Apache-2.0 | opens and saves pictures | every picture type Kiln opens, PNG files (`pictures::open`, `pictures::save`), shrinking what is too large for the graphics card (`work::picture`), the wallpapers and their small pictures (`backdrop::pictures`) |
| keyring | 4.2 | MIT or Apache-2.0 | the password store of Windows and Linux | the keys of GitHub and itch.io (`auth::keys`) |
| lzma-rust2 | 0.27 | Apache-2.0 | the xz format | `.tar.xz` archives, such as Blender's for Linux (`downloads::unpack`) |
| moxcms | 0.8 | BSD-3-Clause or Apache-2.0 | colour profiles | right colours for photos from phones and cameras (`pictures::open`). Kept at the version `image` uses, so the program holds only one |
| opener | 0.9 | MIT or Apache-2.0 | opens things in the program the computer uses for them | folders, from the storage page of the settings (`preferences::storage`), and the page with all versions of Kiln (`kiln::updates`), and the folder with the user's brushes (`paint_module::panels::brushes`) |
| percent-encoding | 2.3 | MIT or Apache-2.0 | `%20` in addresses | the name of a picture in its link (`system::drops`) |
| pluralizer | 0.6 | MIT or Apache-2.0 | English plurals | "2 meshes" (`base::text::count`) |
| png | 0.18 | MIT or Apache-2.0 | the PNG format | the print size and kind of a PNG (`pictures::save::png_tagged`) |
| rayon | 1.12 | MIT or Apache-2.0 | work on all processor cores | cutting pictures into squares (`documents::pieces`), mixing layers on the processor and drawing their effects (`layers`), blurring (`base::blur`), the filters (`filters`), masks and recolouring (`paint_nodes`), the strokes of large brushes (`brushes`), the pictures of a drawing (`paint::file`) |
| regex | 1.13 | MIT or Apache-2.0 | patterns in text | find and replace in code (`code::find`) |
| resvg | 0.51 | MIT or Apache-2.0 | draws SVG files | SVG files as pixels (`pictures::svg`) |
| rfd | 0.18 | MIT | the system's own window for files | choosing a file or a folder, and saving anywhere on the computer (`saving::choose`). On Linux it asks the desktop (XDG portal), or runs `zenity` where there is none. Without its `wayland` part, which needs a library of the system to build |
| sanitize-filename | 0.6 | MIT | file names that every system accepts | titles as file names (`base::text::file_name`), names that a file cannot have (`saving::save_into`) |
| semver | 1.0 | MIT or Apache-2.0 | version numbers | which version of Kiln is newer (`updates::list`), the newest one that saved in a project (`project::project`) or a document (`merge::json`), which version this Kiln is (`kiln::version`), which Kiln saved a project on Home (`home::work`) or its big canvas (`nodes::grid`), which one saves a brush (`brushes::file`) or a drawing (`paint::file`), also a deleted canvas (`paint_module::deleted`) |
| serde | 1.0 | MIT or Apache-2.0 | turns data into files and back | what the user picked for the tools that select (`selections`, `paint_module::picks`), data to save (`base::files::save_json`, where the window was (`kiln::place`), `pictures::save::PictureTags`), the list of versions (`updates::list`), the keys the user chose (`commands::keys`), the list of files Kiln made for a game (`game::send`), the people in a project (`project::people`), writing JSON as it was (`merge::json`), files with choices (`settings::kept`), the folders used last (`saving::save_into`), reading the fields of a drawing (`paint::fields`), layouts of panels (`panels::layout`, `panels::workspace`, `panels::tools`), gradients (`base::gradient`), what the window remembers (`window::window`), the choices for the interface (`preferences::interface`), the choices for the wallpaper (`backdrop::choices`), boards of nodes and templates (`nodes::save`, `nodes::templates`), the order of brushes (`brushes::library`), where the panels of a module are (`window::arranged`), what Paint remembers of a project (`paint_module::notes`) |
| serde_json | 1.0 | MIT or Apache-2.0 | JSON | reading and saving JSON (`base::json`, `base::files::save_json`), documents (`documents::document_text`, `documents::document`), merging them (`merge::json`, `nodes::merge`), boards of nodes (`nodes::save`), fields of a layer that this Kiln does not know (`layers`), the settings of a brush (`brushes::file`) and how it was changed while painting (`paint_module::notes`), a drawing (`paint::text`), the settings of nodes on the big canvas (`work::board`), files with choices (`settings::kept`), the list of files Kiln made for a game (`game::send`), the list of safety copies (`window::copies`), the list of what Kiln is made with (`crates/kiln/build/credits.rs`, `preferences::about`) |
| sha2 | 0.10 | MIT or Apache-2.0 | SHA-256 fingerprints | fingerprints of texts and files (`base::text::sha256_hex`), checking downloads while they arrive (`downloads::get`), the names of pieces (`documents::pieces`) |
| similar | 3.3 | Apache-2.0 | compares texts | the lines that changed (`base::diff`) |
| slug | 0.1 | MIT or Apache-2.0 | plain names | "Été" as "ete" (`base::text::slug`). Brings deunicode (BSD-3-Clause) |
| spellbook | 0.4 | MPL-2.0 | spelling with Hunspell dictionaries | checking words and offering corrections (`base::spelling`). Its licence asks to publish changes made to its own files; Kiln makes none. Brings hashbrown (MIT or Apache-2.0) and foldhash (Zlib) |
| tar | 0.4 | MIT or Apache-2.0 | tar archives | unpacking them (`downloads::unpack`) |
| tempfile | 3.27 | MIT or Apache-2.0 | temporary files that clean up after themselves | safe saves (`base::files::save_file`), texts for git to merge (`git::merge`), the list of files for a commit in a larger repository (`git::commit`), downloads that are not whole yet (`downloads::get`), and folders for the tests of every piece, builds that are not finished (`publish::build`) |
| time | 0.3 | MIT or Apache-2.0 | calendar dates | day numbers and dates (`base::time`) |
| timeago | 0.6 | MIT or Apache-2.0 | how long ago, in words | "2 hours ago" (`base::time::ago`) |
| unicode-segmentation | 1.14 | MIT or Apache-2.0 | what people see as one letter | moving past and deleting an accent or an emoji whole (`code::letters`) |
| ureq | 3.6 | MIT or Apache-2.0 | asks things over the internet | signing in to GitHub and making a repository (`auth::github`), downloads (`downloads::get`), the list of versions (`updates::list`). Brings rustls and aws-lc for safe connections (ISC, Apache-2.0, MIT, BSD-3-Clause) and Mozilla's list of trusted sites (CDLA-Permissive-2.0) |
| url | 2.5 | MIT or Apache-2.0 | reads addresses | `file://` addresses and the names in links (`system::drops`). Brings idna and the icu crates (MIT or Apache-2.0, Unicode-3.0) |
| walkdir | 3.1 | MIT or Unlicense | goes through folders | listing and copying folders, and the space they take (`base::files`), old safety copies (`project::private`), the files in `project-data/` (`documents::data`), finding the game of a project (`game::game`) |
| wayland-backend | 0.3 | MIT | the connection to a Wayland desktop | reads the connection of Kiln's own windows (`system::wayland`). Linux only, and egui's window brings it too |
| wayland-client | 0.31 | MIT | talks to a Wayland desktop | pens and drops, which egui's window does not read there (`system::pen`, `system::drops`). Linux only, as above |
| wayland-protocols | 0.32 | MIT | more words for Wayland | graphics tablets (`system::pen`). Linux only, as above |
| wgpu | 30.0 | MIT or Apache-2.0 | draws with the graphics card | mixing pictures on it (`gpu/`), and a card without a window for the tests of `layers/`. Kept at the version of eframe, whose card Kiln draws with |
| which | 8.0 | MIT | finds a program by its name | the user's code editor (`system::programs::editor_command`) |
| windows-sys | 0.61 | MIT or Apache-2.0 | calls Windows | how a pen leans, pictures dragged from a browser, and Windows shutting down (`system::pen`, `system::drops`, `system::shutdown`). Windows only, and egui's window brings it too |
| winresource | 0.1 | MIT | puts an icon in a Windows program | the icon and the name of kiln.exe (`crates/kiln/build/main.rs`). Only while building. Brings toml (MIT or Apache-2.0) and version_check (MIT or Apache-2.0) |
| x11rb | 0.13 | MIT or Apache-2.0 | talks to X11 | how a pen leans (`system::pen`). Linux only, and egui's window brings it too |
| zip | 9.10 | MIT | zip archives | unpacking them (`downloads::unpack`), documents that are one file, brushes too (`documents::document`), builds to share (`publish::build`), taking settings to another computer (`settings::export`) |

## Code that follows another program
| Where | From | Licence |
|---|---|---|
| `crates/system/src/drops/windows.rs`, drops on Windows | `drop_handler.rs` of [winit](https://github.com/rust-windowing/winit), (c) the winit contributors | Apache-2.0 |

## Only for tests
These never end up in Kiln itself.

| Crate | Version | Licence | What it is | What Kiln uses it for |
|---|---|---|---|---|
| egui_kittest | 0.38 | MIT or Apache-2.0 | uses an interface without a window | the tests of the controls: they find a control by its name, click it and type, as a user would |

## egui and eframe with a repair
`vendor/egui` is egui as published on crates.io, with the small changes in `vendor/egui.patch` (marked `KILN PATCH`).
- Why: pressing a scroll bar that is shorter than its handle closes the whole program, for example in a list that just became empty. egui 0.38.1 still has the fault. The test `pressing_the_bar_of_a_list_that_just_shrank_is_safe` (`crates/look/tests/scroll_bar.rs`) says when it is gone.
- It also draws the fold arrow of a window's title as Kiln's own thin arrow (`paint_default_icon`): egui draws it itself and takes no other.

`vendor/eframe` is eframe in the same way, with `vendor/eframe.patch`.
- Why: it says which window of the system is which of Kiln's (`eframe::window_surfaces`). Pens and drops need it, and eframe tells it to nobody.

`tools/vendor.sh update NAME VERSION` puts a newer one there and repairs it. `tools/vendor.sh save NAME` writes the patch again after a change by hand.

## Fonts
In `crates/look/fonts/`, with their licences. All are under the SIL Open Font License 1.1.

| Font | For |
|---|---|
| Inter (Regular, Medium) | text |
| Chakra Petch (Regular, SemiBold) | titles, and the word KILN |
| JetBrains Mono | code |
| Kiln Icons | symbols and emoji. Made by `tools/build_icon_font.py` from Noto Emoji, Noto Sans Symbols, Noto Sans Symbols 2 and Noto Sans Math |

## Chosen for later pieces
The user said yes to these. They come in with the first piece that needs them, and move to the table above then.

| Crate | Licence | For |
|---|---|---|
| base64 | MIT or Apache-2.0 | base64 that Kiln writes itself |
| quick-xml | MIT | writing XML |
| roxmltree | MIT or Apache-2.0 | reading XML |
| wildmatch | MIT | `*.png` patterns, in Forge |

## Looked at and left out

| Crate | Why |
|---|---|
| atomic-write-file | does not try again when an antivirus holds a file on Windows, and replaces a link instead of the file behind it |
| diffy | merging texts: like git, it calls edits on neighbouring lines a clash, where `base::diff::merge` keeps both |
| downloader | LGPL |
| duct, process-wrap | running programs: with both, a program that leaves another one running is waited for until that ends too, or its lines have to be read by hand |
| git-url-parse | addresses of repositories: the same as gix-url, with 50 times fewer users |
| git2 | git: Kiln used it until December 2026. The logins of the computer (Windows' credentials, SSH keys) had to be handled by hand, and it contains libgit2, which is GPL with an exception. Kiln runs the `git` program |
| gix | git: no push, rebase or stash yet (December 2026) |
| lsp-server | messages of language servers: it does not know those of debuggers, and ours is 40 lines for both |
| nucleo-matcher | search: MPL-2.0 licence and no release since 2024; frizbee is MIT and finds the same |
| oauth2 | signing in to GitHub: two small questions, and it brings more code than it saves |
| open | opening files and links: on Windows it starts PowerShell each time; opener asks Windows itself |
| self-replace | a new Kiln in the place of the running one: it does no folders, does not wait for a virus scanner and does not put the old one back |
| tscn | scenes: it does not read `game.kgame`, and where two people change the same value it writes git's marks into the scene, which nothing can open then. `godot_files::text` and `godot_files::merge` do both |

## Programs
Kiln runs these as they are; nothing of them is in the program. Those it can download are in `crates/downloads/src/tools.rs`, each at one version with its SHA-256; only steamcmd has none, because Valve gives none and it updates itself.

| Program | Licence | What Kiln uses it for |
|---|---|---|
| git | GPL-2.0 | every git job (`git::run`). The user installs it, or Kiln downloads MinGit on Windows |
| Blender 5.2.5 | GPL-3.0-or-later | the 3D jobs that need it. Projects can ask for another version |
| ffmpeg 9.1 (BtbN's build) | GPL-3.0, because of x264 | videos. Downloaded on Windows, installed by the user on Linux |
| butler 15.32 | MIT | putting games on itch.io |
| steamcmd | Valve's own terms | putting games on Steam |

## On GitHub
Only for the checks of `.github/workflows/rework.yml`; nothing of these is in the program.

| Action | What it does |
|---|---|
| actions/checkout | fetches the code |
| dtolnay/rust-toolchain | installs Rust |
| Swatinem/rust-cache | keeps built crates between two runs, to be faster |
