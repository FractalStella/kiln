// tests/faults.gd plays it. talk.inkjson is this file compiled: tools/ink_check.sh writes it again.
VAR who = "Mira"
-> ask
=== ask ===
* [Once] -> ask
+ [Again] -> ask
=== empty ===
-> END
=== greet ===
{who}: Hello [b]you[/b] [mood=glad]there. # expression: happy # wait: 0.01
~ who = "Ann"
Bye.
-> END
