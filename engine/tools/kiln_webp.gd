extends SceneTree

# Kiln: lossy WebP for the picture tools. -s kiln_webp.gd -- <list.txt> <quality 0..1>
# Each line of the list is "<source>\t<target.webp>".


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() < 2:
		print("KILNWEBP ERR usage")
		quit(1)
		return
	var quality := float(args[1])
	var done := 0
	for line in FileAccess.get_file_as_string(args[0]).split("\n", false):
		var parts := line.split("\t")
		if parts.size() != 2:
			continue
		var img := Image.load_from_file(parts[0])
		if img != null and img.save_webp(parts[1], true, quality) == OK:
			done += 1
	print("KILNWEBP OK %d" % done)
	quit()
