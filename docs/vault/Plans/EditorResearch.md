# Embedding another code editor (KLN-381, 2026-12-01)

Licences read from GitHub on 2026-12-01 (`gh api repos/<name>/license`). "Fit" is a judgement, not tested.

| Project | Licence | Fit in Kiln (native Rust + egui) |
|---|---|---|
| VS Code (Code - OSS) | MIT | Electron app. Cannot sit inside an egui window. Microsoft's branded build, marketplace and C# debugger are not MIT. |
| Monaco | MIT | The VS Code editor widget, but web. Needs a web view in the window and a bridge. No full IntelliSense by itself. |
| CodeMirror 6 | check per package (GitHub reports none) | Web, same web view problem. |
| Zed | mixed, GitHub reports none; read its licence files before use | Parts are copyleft. Tied to its own UI kit. |
| Lapce | Apache-2.0 | Rust, but tied to its own UI kit (Floem). |
| Helix | MPL-2.0 | Terminal editor. |
| Theia | EPL-2.0 | Web/Electron platform. |
| tree-sitter | MIT | A library: real parsing for highlight, folding, "am I in a string". Fits. |
| ropey | MIT | A library: fast large-text buffer. Fits. |
| cosmic-text | Apache-2.0 | A library: text layout and editing. Replaces more of egui's text. |

## Proposal
Do not embed a whole editor. Each one brings its own window system. Keep Kiln's editor, keep asking the engine for completion and errors, and add tree-sitter (and ropey only if large files are slow).
Monaco in a web view is the only route to "the VS Code feel"; it costs a web view dependency on both systems, a second theme, and rewiring completion, breakpoints and Ember.

Owner decides. Nothing was added to Kiln.
