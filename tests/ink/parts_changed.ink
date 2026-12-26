// parts.ink without the changing text at the start of its knot. What Story writes (a last way out beside the choices) and what other Ink has: text that changes with each visit,
// two conditions in one knot, a list, a tunnel and threads.
LIST things = lamp, (rope), key
VAR bag = (lamp, key)
VAR name = "Ana"
-> hub
=== hub ===
Now with {bag}.
{name == "Ana": Still {name}.|Now {name}.} {hub > 2: Tired.|Awake.}
* [Rest]
  -> dream -> hub
* {bag ? key} Give the key[.] away.
  ~ bag -= key
  -> hub
+ {hub > 1} [Go on] -> road
* -> road
=== dream ===
A dream. # soft
* [Wake]
  ->->
* ->
  ->->
=== road ===
<- side("left")
<- side("right")
Two ways.
-> DONE
=== side(way) ===
* Go {way}
  ~ name = way + "x"
  {side < 4: -> road}
  -> END
