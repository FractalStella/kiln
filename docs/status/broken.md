# Broken: known bugs

One line per bug: what happens, where, how to see it. Delete the line when fixed; the commit message says how.

- Unit tests can hang under load: once the texgen and embed GPU tests hung with 4 threads and passed on re-run. Re-run before assuming a real bug.
- PureRef import (Ref): notes rotate as boxes but their text is drawn unrotated.
- tools/check.sh sometimes fails once right after files are moved, printing only "could not compile" without the cause (likely an incremental-cache crash, which its error filter hides); the next run passes. It should print the real cause.
