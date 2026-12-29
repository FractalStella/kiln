# Questions: decisions waiting for the user

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, docs/design.md, docs/architecture.md, docs/coding.md or the module note) and act on it.
- Make `release` the default branch on GitHub? PR #451 (only release and main save CI caches) must not merge before it: branches read only their own and the default branch's caches.
