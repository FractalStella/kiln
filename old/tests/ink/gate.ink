VAR gold = 5
VAR name = "Mira"
VAR met = false
VAR speed = 1.5
EXTERNAL give_item(item, count)
EXTERNAL title(who)
-> gate
=== gate ===
The gate is shut. # speaker:guard # expression:neutral
* [Ask once] -> ask
+ [Pay # sure] -> pay
= ask
"Hello, {title(name)}." # speaker:guard
~ met = true
-> gate
= pay
~ gold = gold - 3
You pay. Gold left: {gold}.
Given: {give_item("pass", 2)}.
-> inside
=== inside ===
You stand inside.
+ [Back] -> gate
+ [Leave] -> END
=== function give_item(item, count) ===
~ return 0
=== function title(who) ===
~ return who
