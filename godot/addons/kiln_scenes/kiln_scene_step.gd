class_name KilnSceneStep
extends Resource
## One step of a scene: what the character plays, what is said, what is heard.

## The character's animation; empty keeps the one from the steps before.
@export var clip := ""
@export var looping := false
## Goes to the next step by itself when the clip ends (not for looping clips).
@export var auto := false
@export var speaker := ""
@export_multiline var text := ""
## Changes the background from this step on; empty keeps the current one.
@export var background: Texture2D
## A picture shown over the scene from this step on.
@export var picture: Texture2D
@export var sounds: Array[KilnSceneSound] = []
