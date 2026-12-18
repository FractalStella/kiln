
- 2026-12-18 (QA-0241): adding a library brush to the set keeps its uuid, so Save to My brushes writes the same file and Paint follows it live; the save button shows a dot while the working copy differs from the library.

- 2026-12-18 (card 236): Kiln Paint brushes gain scatter dynamics (`scatter_dyn`) and `grain_turn` (the per-stamp grain turns with the tip, `Dab::turn`). The engine steadies the stroke's direction over short pieces (`DIR_SPAN`) and works out a big stamp's coverage on every core before laying it (`paint_on`, `PARALLEL_STAMP`).

Brush setting ids are typed: `settings::Key`, one constant per `TABLE` id in `settings::key::*` (list in `gfx/brush/settings/keys.rs`, a unit test checks it against `TABLE`). Write `key::SIZE`, never a string; `find("id")` still takes strings for data-driven lookups.
