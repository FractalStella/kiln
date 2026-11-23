# Kiln

Start here: docs/vault/Kiln.md (index) → docs/vault/Brain/Now.md. Brain rules: docs/vault/Brain/Brain.md.
- The code has no comments by design: reasons live in docs/vault/Brain (Gotchas.md, Why.md per file, Decisions.md).
- Before editing a module, read docs/vault/Modules/<Name>.md; grep, then read line ranges.
- After each change: append one line to docs/vault/Brain/Log/<YYYY-MM>.md, update the module note and Brain/Now.md.
- Build + install: ./install.sh. Never launch the GUI. No multi-agent runs.
- Full coverage: whenever anything is skipped, partial or untested, add it to docs/vault/Plans/Gaps.md in the same turn; tick it when done. Push the engine branch after every R step.
