---
tags: [plan, research]
---
# C# in Kiln Studio: research (KLN-224, 2026-11-28)

No code changed. C# stays removed until the owner decides (he asked for the removal on 2026-11-28; KLN-222 asks for it back as an extra download).

## What was found
- Godot 4's official docs: C# projects cannot be exported to the web. https://docs.godotengine.org/en/latest/tutorials/export/exporting_for_web.html
- Tracking issue godotengine/godot#70796 was reported as locked in June 2026 with the foundation "evaluating solutions". (Seen through a search summary, not opened directly.)
- GodotCon Boston web .NET prototype: C# ran, but dotnet.js and NativeAOT-LLVM did not work out. Not shipped. https://godotengine.org/article/live-from-godotcon-boston-web-dotnet-prototype/
- Blocker reported on the forum: .NET's WebAssembly runtime builds only as the main module. https://forum.godotengine.org/t/a-possible-solution-for-making-c-work-on-godot-web-export-by-integrating-net-into-the-engine-wasm/133555
- CoreCLR does not solve the browser: Microsoft says .NET WebAssembly stays on Mono in .NET 11. https://devblogs.microsoft.com/dotnet/coreclr-progress-and-mono-timeline-dotnet-maui/
- Unofficial fork claiming C# web export on Godot 4.7: https://github.com/joygram/godot-enhanced . Community made, unverified.

## What it means
- **Desktop C# as an extra download**: possible. It needs a second engine build with .NET (about the size of the engine again), the .NET SDK on the player's computer to build scripts, and the Kiln script editor, debugger and templates taught C# again.
- **Web export with C#**: not available from official Godot. A "CoreCLR" switch would not change that.
- So today: C# = no web export. GDScript and Ember keep web export.

## Choices
1. Wait for official C# web support (nothing to maintain).
2. Add desktop-only C# as an extra download, with web export clearly turned off for C# games.
3. Try the community fork (risk: unverified, one maintainer, replaces our engine build).

Recommendation: 1, or 2 only if a collaborator really needs C#.
