# Broken: known bugs

One line per bug: what happens, where, how to see it. Delete the line when fixed; the commit message says how.

- Unit tests can hang under load: once the texgen and embed GPU tests hung with 4 threads and passed on re-run. Re-run before assuming a real bug.
- PureRef import (Ref): notes rotate as boxes but their text is drawn unrotated.
- Godot settings panels: the light rows (Light3D) have one default for every light kind, but Godot's omni and spot lights use other defaults for light_specular (0.5, not 1.0) and shadow_normal_bias (1.0, not 2.0). Kiln stores only values that differ from the default, so on those lights a value equal to the shown default can be left out of the export. Fix: per light kind defaults (the `overrides` members in OmniLight3D.xml / SpotLight3D.xml).
