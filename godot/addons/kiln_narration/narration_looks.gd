@tool
class_name KilnNarrationLooks
extends Resource
## The text box looks of a game, saved as res://kiln/narration_looks.tres. Kiln's Forge edits it too.

@export var looks: Array[KilnNarrationSkin] = []
## The name of the look used until the player picks another in the settings screen.
@export var active: String = ""
