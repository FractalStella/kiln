# Ember Run (3D)

Made with Kiln: cobble and brick generated in **Texture**, a maze from the **Level** generator, meshes/materials/export in **Model**, sounds in **Foley**, the Warden's intro in **Story**, scripts and play in the **Engine**.

Controls: **WASD** move, **Space** continue the intro, **R** restart.
Goal: collect all 8 ember gems before the slag finds you.

The maze is an instanced scene (`assets/arena/ember_arena.tscn`) inside `scenes/main.tscn`: open it on the Stage to move walls or lights.
Play it: open this folder in Kiln (Engine tab) and press Play, or run `builds/linux/game.x86_64`.
Rebuild the assets from the modules' code: `KILN_DOGFOOD3D=~/Projects cargo test --release --lib dogfood_ember -- --ignored` in the kiln-rs repo (then import the project once).
