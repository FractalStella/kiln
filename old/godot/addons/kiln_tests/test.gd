class_name KilnTest
extends Node

## Base for game tests run from Kiln (Project > Code tools > Tests). Every method whose name starts with test_ is one test.
## Use check(...) inside a test; a test passes when every check holds.

var _problems: Array[String] = []


## Records a failed check with an optional message.
func check(holds: bool, message: String = "") -> void:
	if not holds:
		_problems.append(message if message != "" else "a check failed")


## Records a failed check when the two values differ.
func check_equal(got: Variant, wanted: Variant, message: String = "") -> void:
	if got != wanted:
		_problems.append("%sgot %s, wanted %s" % [message + ": " if message != "" else "", str(got), str(wanted)])
