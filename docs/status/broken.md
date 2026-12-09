# Broken: known bugs

One line per bug: what happens, where, how to see it. Delete the line when fixed; the commit message says how.

- Unit tests can hang under load: once the texgen and embed GPU tests hung with 4 threads and passed on re-run. Re-run before assuming a real bug.
- PureRef import (Ref): notes rotate as boxes but their text is drawn unrotated.
- Texgen filters on Windows (found 2026-12-07, first Windows test run): the `filt` shader (src/gfx/texgen/filt.wgsl) makes the DirectX shader compiler (FXC) abort ("compilation aborted unexpectedly") on the CI runner, so tests filters_do_something and seamless_filter_removes_seams fail; they are skipped on Windows until fixed (remove the cfg_attr in tests/unit/gfx/texgen/tests.rs). Check on a real Windows PC whether Texgen filters work there. Not checked yet whether players' Windows machines hit it (DX12 with DXC may not). Not caused by the architecture review: the shader is unchanged.
- Pixel's command palette offers "Export frame as layered PSD" (id `psd`), but its `run_command` does not handle `psd`, so picking it does nothing (found 2026-12-09). Goes away when Pixel moves to actions at its rework.
- Kit options menu: the "Skip unread text" checkbox stores the setting `skip_unread`, but KilnUI and KilnSave read `skip_unseen` (godot/addons/kiln_ui/ui.gd ~473 and ~719), so ticking it does nothing (found 2026-12-09). Fix in the ui package review.
- tools/kitcheck.sh prints "kit ok" when Kiln's engine binary is missing (it checks nothing then), so a cloud run looks like a pass (found 2026-12-09).
