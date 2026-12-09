# Kiln entities

Level objects made in Kiln's Level module, as Godot nodes: put them under a `KilnEntities` node (Kiln's export does).

- Zones (Area3D, a box `size` or a sphere `radius`): `KilnTrigger`, `KilnKillZone`, `KilnTeleport`, `KilnLadder`, `KilnCheckpoint`, `KilnPickup`.
- Movers (move the node at `model` by `move`, a world offset): `KilnDoor`, `KilnPlatform`, `KilnButton` (the `kiln_interact` action, E by default).
- Others: `KilnSound`, `KilnRelay`, `KilnEnemySpawn`, `KilnTeleportTarget`.

`targets` are node paths; a target reacts through its `kiln_activate()` (any node of yours can have one). Listen on the hub: `kiln_event(name, source)` (your trigger and button events, plus "checkpoint", "died", "pickup:<item>", "spawn") and `picked_up(item, amount)`. The player is the first node in the "player" group, or the first CharacterBody3D.
