# Questions: decisions waiting for the user

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, docs/design.md, docs/architecture.md, docs/coding.md or the module note) and act on it.

- The older Ember (`.kn` files) is gone from New script. Code still offers "Rewrite as Ember C#-style" for GDScript, which makes a `.kn` file: remove that row and the old language, or keep them for games that have such files?
- Ember shows a mistake's message only when pointing at it. Should GDScript and C# do the same, instead of writing it beside the line?
- Unused code is faded in the editor (Ember). It keeps its colours, but is weaker than the 4.5:1 contrast docs/design.md asks of text. Allow that as an exception in the guide, or use one plain grey that passes, without the code colours?
