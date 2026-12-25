# Changes

What changed in each stable Kiln, newest first. Merging release into main ships the first `## X.Y.Z` section
below (.github/workflows/stable.yml, docs/releasing.md): its lines are the release notes on kiln-releases, in Kiln's
update window and in Ember's post. Plain lines about what people will see; no card numbers, no subheadings.
The 0.32.0 section is a draft gathered from its betas: edit it before merging into main.

## 0.32.0

- Forge reworked: a new top bar, a Play tab, and Ship and Settings as full pages.
- Game packages: inventory, shops, crafting, achievements, cutscenes and more, each in its own folder.
- Paint: layer folders, layer masks, layer effects (outline, shadow, glow), fill, pattern and editable text layers.
- Paint: Clone stamp, Healing brush, Lasso fill, symmetry and drawing rulers, and transform with Skew, Distort,
  Perspective, Warp and Liquify.
- Paint: multi-stop gradients, paper texture, impasto and watercolour bleed; JPEG, WebP, TIFF and layered PSD files,
  colour profiles and 16-bit export; timelapse recording and a pen pressure curve.
- Kiln can update itself to beta test builds (Settings > Updates), which install next to your normal Kiln.
- The old Ember language of `.kn` files is gone. Games that used it keep the GDScript files it wrote, which now open and
  edit like any other script.
