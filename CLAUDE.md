# Kiln

This is the `architecture` branch: Kiln is being rebuilt piece by piece. `README.md` says how the branch is laid out.

## The rework
- `old/` holds all of Kiln as it was. It is a source to move from: never fix it, build it or keep it compiling.
- One piece at a time. Before a piece moves, the user sees what each part does, who used it, and whether to keep, simplify or drop it. Nothing moves without their yes.
- A piece goes into a clean folder at the root (`base/` first) and leaves `old/` in the same commit. Never two copies.
- Each folder is its own crate and uses only the layers below it.
- Every piece gets new tests, in the folder's `tests/`, never inline in `src/`.
- Commit straight to `architecture`. No pull requests until the user asks for them.
- Never work on `release` or `master` from here. Betas and releases come from `release` only.

## Working
- Keep context small: read only the lines you need, never print huge outputs, keep replies short.
- Do not rely on chat history: what a later session needs goes in a file.
- The new folders are built and tested by their own check on GitHub. Say plainly what was not run or not seen on screen.
- Before building anything, check whether a new folder already has it, then whether `old/` does. Never duplicate.
- Design first: put a change in the layer it belongs to and make it generic. No special cases, quick patches or copied code.
- Until a guide has moved, the old one applies to how code is written (`old/docs/coding.md`) and how the interface looks and behaves (`old/docs/design.md`). Where code goes is decided in this rework, not by `old/docs/architecture.md`.
- Reasons for odd code go in a short comment next to it.
- Never commit generated files.
- Commit when a piece of work is finished. The message says what changed and why.
- Run the `code-reviewer` agent on each piece before calling it done, and `design-reviewer` too if it touches the interface.
- Never git checkout/reset/stash/clean without asking.
- Don't open Kiln's window unless the user asks: it appears on their desktop.
- Model choice: Opus for complex work, Sonnet for ordinary work, Haiku for mechanical work. If Sonnet would need about twice the tokens, use Opus.

## Ask the user first
- Changing this file.
- Adding any dependency: a crate, a program, a download or a service. Write it down in the dependencies document.
- Removing or simplifying a feature or control.

## What Kiln is and is not
- Windows and Linux only. No AI-powered features. No Kiln accounts or servers, and everything works offline; online extras are optional.
- Controls come only from Kiln's own kit, never egui's own, so their behaviour changes in one place. A control drawn by hand has a name.
- Module names are generic (Model, Paint, Code...), never the name of an existing program.
- Check the licence of third-party code, formats and services first, and credit it. Never add GPL, AGPL or LGPL code. The only GPL part is `old/tools/blender/`: keep Kiln code out of it and never embed those scripts in the program.
