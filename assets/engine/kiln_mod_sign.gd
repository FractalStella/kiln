extends SceneTree

# Kiln mod tools, run headless: -s kiln_mod_sign.gd -- keygen <private.key> <public.pub>
#                                                  -- sign <private.key> <pack.zip> <folder>


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	var crypto := Crypto.new()
	if args.size() >= 3 and args[0] == "keygen":
		var key := crypto.generate_rsa(2048)
		key.save(args[1])
		key.save(args[2], true)
		print("KILNMOD OK")
	elif args.size() >= 4 and args[0] == "sign":
		var key := CryptoKey.new()
		if key.load(args[1]) != OK:
			print("KILNMOD ERR cannot read the key")
			quit(1)
			return
		var data := KilnModsSigner.signed_bytes(args[2], args[3])
		var hashing := HashingContext.new()
		hashing.start(HashingContext.HASH_SHA256)
		hashing.update(data)
		print("KILNMOD SIG " + Marshalls.raw_to_base64(crypto.sign(HashingContext.HASH_SHA256, hashing.finish(), key)))
	else:
		print("KILNMOD ERR usage")
	quit()


class KilnModsSigner:
	static func signed_bytes(path: String, folder: String) -> PackedByteArray:
		var zip := ZIPReader.new()
		var out := PackedByteArray()
		if zip.open(path) != OK:
			return out
		var names: Array = Array(zip.get_files()).filter(func(n: String) -> bool: return n != "kiln_mods/%s/mod.sig" % folder and not n.ends_with("/"))
		names.sort()
		for n in names:
			out.append_array(n.to_utf8_buffer())
			out.append_array(zip.read_file(n))
		zip.close()
		return out
