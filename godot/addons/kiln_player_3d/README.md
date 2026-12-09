# Kiln 3D player

`KilnPlayer3D`: a simple first-person player (CharacterBody3D) for testing levels or starting a game. Give it a CollisionShape3D child and a Camera3D child named "Camera".

- Mouse look (Esc frees the mouse, a click captures it again), walk, run, jump, gravity.
- Actions `kiln_forward`, `kiln_back`, `kiln_left`, `kiln_right`, `kiln_jump`, `kiln_run`: define them in the game's Input Map to change keys; otherwise W, S, A, D, Space and Shift are used.
- Climbs inside a KilnLadder (Kiln entities). Joins the "player" group, so Kiln entities see it.
- Below `fall_limit` the scene starts again.
