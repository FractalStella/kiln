# Now (2026-11-23)

Goal: Kiln = free, closed-source, general-purpose game engine with Godot inside (route D). Plan + roadmap: [[Engine]] (plan), [[Modules/Engine]] (R2/R3/R4), [[Ember]] (language + IDE), [[Modules/Kit]] (R5 game systems), [[Modules/Characters]] (R6).

Branch `engine` has R2 + R3 + R4 + R5 + R6 + R7 (pushed after each R; not merged to master). master = 0.21.0 (Projects).
Open items: see [[Gaps]] (user wants full coverage; keep it current). Nothing in the Engine tab, Pose Look tab or Model Sculpt tool has been hand-tested with a real mouse/keyboard yet.
Rule from the user: push after every R. If a window must open for tests use DP-2 (1920px), see [[Gotchas]].

R7 done (pushed). Roadmap 2 (R8–R17) in [[Engine]] covers every Gaps item; R8 and R9 done; next is R10 (editor core). Then merge `engine` to master and release at R17.

Level Quake pass 2026-11-23 (rooms solid + join, tutorial lesson "Su nivel estilo Quake").

R10 closed 2026-11-23 (leftovers folded into R11). Working through R11 to R17 in a row at the user's request.

**2026-11-23 HANDOFF:** continue from [[Handoff]] (Plans/Handoff.md). Stage UX overhaul in progress and the last edit is unverified.

**2026-11-23 AUDIT (laptop):** the owner says the Stage is "just Godot re-skinned" and wants a whole new engine feel plus every Unity/Godot habit (WASD etc.). Audit in [[EngineAudit]], work plan in [[Instructions]] (W0 build and prove, W1 viewport habits, W2 chrome, W3 Parts catalog + Traits cards, W4 Cast/Moments/heat inside the Stage, W5 play loop, W6 editors, W7 settings, W8 gaps). Nothing built on the laptop yet: no Rust, no engine binary.
