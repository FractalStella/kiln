# Characters (R6 overview)
- Create: Pose > figure > Look tab (hair, eyes, clothes, colours) and Body tab (proportions). Save/Load as `.kchar`.
- Export: Look tab > Export GLB / Export VRM. GLB opens in Model/Animate/Blender/Godot; drop it in a Godot project (Forge > Files > Add to scene).
- Import: Pose > Import figure (glb, gltf, vrm, fbx, obj; blend/dae still need Blender), Model > Import (glb, gltf, vrm, fbx).
- Sculpt/refine: Model > Sculpt mesh tool after importing the exported GLB.
- Forge: `formats/import/convert.rs` converts FBX with the engine's FBXDocument; VRM info via `formats/import/vrm.rs`.
See [[Pose]] · [[Model]] · [[Gaps]]
