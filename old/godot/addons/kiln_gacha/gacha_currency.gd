@tool
class_name KilnGachaCurrency
extends Resource
## A currency of the gacha (gems, tickets...). Listed in a KilnGachaSetup.

@export var id := ""
@export var name := ""
## What a new game starts with (KilnGacha.new_game_wallet).
@export var start := 0
