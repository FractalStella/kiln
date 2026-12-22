# What the user wants from the design (summarised from their messages)

**The goal:** Kiln should feel solid and trustworthy, like Photoshop or Clip Studio. The main complaints are lack of uniformity and clutter. Move away from the Godot look without harming the experience. Paint is the best module today and the baseline, though it can still improve. Give Kiln its own identity: learn from other programs, never copy one 1 to 1.

- **One kit:** controls, states, colours, icons, drop-downs, popups, tabs and dialogs are the same everywhere. Before making anything, check whether it exists. Never duplicate or hard-code, even for a quick fix.
- **One entry point** per feature.
- **Compact:** small controls and rows, sensible margins, everything important visible without scrolling. No huge buttons.
- **Nothing cropped or pushed off screen,** ever. Left and right margins equal. Vertically centred by default. Choose centred or left aligned once and keep it, docked or floating.
- **Nothing moves or resizes** under the pointer.
- **Docks:** one docking system for every module. Tabs can be dragged out, floated and rearranged anywhere. Prefer docks over popup windows. Popups can become floating.
- **Icons:** the conventional icon for the action, a different one for each action, one colour. Add a short label where an icon is unclear.
- **Colours:** one meaning per colour, the same in every module. One font size scale.
- **Shortcuts:** one global rebindable system with classic keys (B brush, U rectangle, L lasso, T text). One help popup style. No walls of text.
- **Modules may differ** where a specialist expects it (Paint has a tool rail, Forge need not), but moving between modules must not feel lost.
- **Lists** (such as the brush list) can be dragged with a pen, not only scrolled with a wheel.
- **Paint:** all tools in the left column, none under "more tools".
- **Mockups:** the running module matches its accepted picture; take no liberties. A redesign never drops a feature. Background pattern, username and Git stay.
- **Check the result** by looking at screenshots of the real app, at more than one size.
- **Home:** compact, every module visible, no templates, no module switcher.

## Answering the user

- Be very concise. Ask short questions, one at a time, each starting with one line that says what it is about.
- Always use lists for several items. Show progress as a table (task, status, model, percent).
- With any design question, attach the picture itself, full size, one image each.
