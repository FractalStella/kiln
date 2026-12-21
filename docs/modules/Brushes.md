- 2026-12-18 (cleanup stage 3): the settings panel draws every row with the shared brush settings editor (`gfx::brush::editor::row`, `View { apps: filter, badges: true, owner: "brushes" }`; the app filter also hides the pen inputs other apps lack), the same rows as Paint's brush drop-down: slider rows with right-click Back to default (the ↺ button is gone), dynamics with an icon toggle per pen input, and the tip, grain and second-tip pictures as thumbnail pickers. `setting_row`, `dyn_row` and the module's own picture import are gone.


- 2026-12-18 (QA-0241): adding a library brush to the set keeps its uuid, so Save to My brushes writes the same file and Paint follows it live; the save button shows a dot while the working copy differs from the library.

- 2026-12-18 (card 236): Kiln Paint brushes gain scatter dynamics (`scatter_dyn`) and `grain_turn` (the per-stamp grain turns with the tip, `Dab::turn`). The engine steadies the stroke's direction over short pieces (`DIR_SPAN`) and works out a big stamp's coverage on every core before laying it (`paint_on`, `PARALLEL_STAMP`).

Brush setting ids are typed: `settings::Key`, one constant per `TABLE` id in `settings::key::*` (list in `gfx/brush/settings/keys.rs`, a unit test checks it against `TABLE`). Write `key::SIZE`, never a string; `find("id")` still takes strings for data-driven lookups.

- 2026-12-21 (QA-0267): every pen-input dynamic has a Reverse switch (`Dyn::reverse`, under Curve in `editor::dynamic`, greyed for Random or Direction alone; the curve graph falls): a light touch, upright pen or slow stroke gives the most. Speed and Fade now turn the tip (they did nothing before); the angle turn from pressure now follows the Curve too, which it showed but ignored. Wet brushes gain Paint dynamics (`wet_load_dyn`, `Wet::set_feed`) and Never runs out (`wet_endless`). The Clip Studio and Procreate exports write a reversed dynamic as a falling curve; the .abr export writes no curves, so Reverse is lost there.
