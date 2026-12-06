# Broken: known bugs

One line per bug: what happens, where, how to see it. Delete the line when fixed and log the fix in docs/vault/Brain/Log.

- Unit tests can hang under load: once the texgen and embed GPU tests hung with 4 threads and passed on re-run. Re-run before assuming a real bug.
- PureRef import (Ref): notes rotate as boxes but their text is drawn unrotated.
