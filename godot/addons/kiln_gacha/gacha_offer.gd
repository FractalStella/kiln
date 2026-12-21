@tool
class_name KilnGachaOffer
extends Resource
## Something the gacha store sells for a currency. Listed in a KilnGachaSetup.

@export var id := ""
@export var name := ""
@export_multiline var desc := ""
@export var price_label := "Buy"
@export var cost_currency := "gems"
@export var cost_amount := 0
## {"currency": {id: amount}, "items": {id: count}}
@export var gives := {}
## Times it can be bought per period (0: no limit).
@export var limit := 0
## "ever", "day" or "week".
@export_enum("ever", "day", "week") var limit_period := "ever"
@export var start := ""
@export var end := ""
