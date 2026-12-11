@tool
class_name KilnCharacters
extends Resource
## Every character of a game, saved as res://kiln/cast.tres. Kiln's Forge edits it too (Hub > Cast).

@export var characters: Array[KilnCharacter] = []
