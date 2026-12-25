VAR nickname = ""
EXTERNAL picture(name, variant)
{picture("forge", "")}
{nickname == "": No nickname.|A nickname.}
Then {nickname}nothing.
* [Go on] -> after
=== after ===
{picture(nickname, "warm")}
-> END
=== function picture(name, variant) ===
~ return 0
