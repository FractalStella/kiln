@tool
class_name KilnGachaItem
extends Resource
## Something a banner can give. Listed in a KilnGachaSetup; banners name it by id in their pools.

@export var id := ""
@export var name := ""
## Rarity name, for the game's own lists (banners pick by their own pools).
@export var rarity := ""
## Shards (the "shards" currency) given for each duplicate.
@export var shards := 0
