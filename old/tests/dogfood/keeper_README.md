# Kiln Keeper (2D)

Made with Kiln: sprites in **Paint**, tiles + map in **Tiles**, sounds in **Foley**, furnace fire in **Particles**, the smith's dialogue in **Story**, scripts and play in the **Engine**.

Controls: **WASD** move, **E** talk to the smith (walk up to him), **Space** continue dialogue, **R** restart.
Goal: collect the 5 embers, avoid the slag, then touch the furnace at the top.

Play it: open this folder in Kiln (Engine tab) and press Play, or run `builds/linux/game.x86_64`.
Rebuild the art from the modules' code: `KILN_DOGFOOD=~/Projects/KilnKeeper cargo test --release --lib dogfood_keeper -- --ignored` in the kiln-rs repo.
