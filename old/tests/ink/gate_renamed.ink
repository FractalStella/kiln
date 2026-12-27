VAR mood = "calm"
VAR gold = 50
VAR stars = 3
VAR name = "Mira"
VAR met = false
EXTERNAL give_item(item, count)
EXTERNAL title(who)
-> door
=== door ===
The new gate is shut, {mood}, {gold} gold, {name}. # speaker:guard # expression:neutral
* [Ask once] -> ask
+ [Pay # sure] -> pay
= ask
"Hello, {title(name)}." # speaker:guard
~ met = true
-> door
= pay
~ gold = gold - 3
You pay. Gold left: {gold}.
Given: {give_item("pass", 2)}.
-> inside
=== cellar ===
A new knot.
-> END
=== inside ===
You stand inside.
+ [Back] -> door
+ [Leave] -> END
=== function give_item(item, count) ===
~ return 0
=== function title(who) ===
~ return who
