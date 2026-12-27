class_name KilnScene
extends Resource
## One scene: a background, a character and the steps that play in order.

@export var name := "Scene"
@export var background: Texture2D
@export var background_color := Color(0.08, 0.08, 0.1)
## Shown next to the scene's button on the menu.
@export var thumbnail: Texture2D
## The character's animations (SpriteFrames); none shows no character.
@export var character: SpriteFrames
## Where the character stands, as a fraction of the screen (0.5, 1 is the bottom middle).
@export var character_position := Vector2(0.5, 0.75)
@export var character_scale := 1.0
@export var flip := false
## Keeps playing across scenes; none keeps the current music.
@export var music: AudioStream
## After the last step: go on to the next scene (true) or back to the menu (false).
@export var then_next := false
@export var steps: Array[KilnSceneStep] = []
