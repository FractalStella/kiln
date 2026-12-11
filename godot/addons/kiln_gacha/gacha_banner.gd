@tool
class_name KilnGachaBanner
extends Resource
## One pool the player pulls from, with its odds and pity. Listed in a KilnGachaSetup.

@export var id := ""
@export var name := ""
@export_multiline var desc := ""
@export var cost_currency := "gems"
@export var cost_amount := 160
## Highest and second rarity names (as used in rates and pools).
@export var top := "5"
@export var mid := "4"
## Chance of each rarity on a normal pull, {rarity: 0.0 to 1.0}.
@export var rates := {"5": 0.006, "4": 0.051, "3": 0.943}
## Item ids per rarity, {rarity: [ids]}.
@export var pool := {}
## Featured item ids per rarity, {rarity: [ids]}: a top pull is one of them at featured_rate, always after a lost 50/50.
@export var featured := {}
@export var featured_rate := 0.5
## {"hard": pulls, "soft_start": pulls, "soft_step": 0.06, "guarantee_mid_in": pulls}
@export var pity := {"hard": 90, "soft_start": 74, "soft_step": 0.06, "guarantee_mid_in": 10}
## Pulls that let the player pick a featured or pool item (0: no spark).
@export var spark := 0
## Banners with the same group share their pity.
@export var pity_group := ""
## Opening and closing dates such as 2026-12-24 or 2026-12-24 18:00 (empty: always).
@export var start := ""
@export var end := ""
