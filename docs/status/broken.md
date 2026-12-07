# Broken: known bugs

One line per bug: what happens, where, how to see it. Delete the line when fixed; the commit message says how.

- Unit tests can hang under load: once the texgen and embed GPU tests hung with 4 threads and passed on re-run. Re-run before assuming a real bug.
- PureRef import (Ref): notes rotate as boxes but their text is drawn unrotated.
- tools/check.sh sometimes fails once after big changes, printing only "could not compile": most likely the compiler is killed for lack of memory (-j 12 on an 8 GB machine); the rerun passes from the cache. It should print the real cause (e.g. "signal: 9") and use fewer jobs when memory is low.
