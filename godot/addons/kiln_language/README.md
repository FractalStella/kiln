# One-language builds (KilnBuildLanguage)

When a build is made for a single language (Forge's Build profiles, "one build per language"), the game plays in it, whatever the player's system language is. A language the player picks in the settings (KilnSave `language`) still wins.

Add `build_language.gd` as an autoload named **KilnBuildLanguage** (Kiln's Forge does it when you install the package). It reads `languages` from `res://kiln/build.json`.
