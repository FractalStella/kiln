extends Node

## Crash and error reports for shipped games. Every script error, engine error and shader error is written to a small JSON file
## with the message, the script line, the call stack, the last log lines and the player's system (OS, graphics card, memory, game version).
## Reports stay on the player's machine in user://reports until your game sends them: call [method send_pending] with the address of a
## server you run (the Kiln server accepts them at /report), or show a "Send report" button that calls it.
## Players never see anything unless you add a screen. Nothing is sent by itself.

## Emitted after a report file was written; [param path] is the file.
signal reported(path: String)

## Turns reporting on or off.
var enabled := true
## Stop writing files after this many reports in one run, so a loop of errors cannot fill the disk.
var max_per_session := 20
## Also report warnings (off by default: they are often harmless).
var include_warnings := false
## How many recent log lines go into every report.
var log_lines := 40
## Where reports are stored.
var folder := "user://reports"

var _recent: Array = []
var _counts := {}
var _written := 0
var _mutex := Mutex.new()
var _sink: RefCounted = null


class _Sink extends Logger:
	var owner: Node

	func _log_message(message: String, error: bool) -> void:
		if owner != null:
			owner._remember(message.strip_edges(), error)

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, editor_notify: bool, error_type: int, script_backtraces: Array[ScriptBacktrace]) -> void:
		if owner == null:
			return
		var stack: Array = []
		for trace in script_backtraces:
			stack.append(trace.format())
		owner._error(function, file, line, code, rationale, error_type, stack)


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	if ClassDB.class_exists("Logger"):
		var sink := _Sink.new()
		sink.owner = self
		_sink = sink
		OS.add_logger(sink)


func _exit_tree() -> void:
	if _sink != null:
		OS.remove_logger(_sink)
		_sink = null


func _remember(message: String, error: bool) -> void:
	_mutex.lock()
	_recent.append(("[error] " if error else "") + message)
	if _recent.size() > log_lines:
		_recent.pop_front()
	_mutex.unlock()


func _error(function: String, file: String, line: int, code: String, rationale: String, error_type: int, stack: Array) -> void:
	if not enabled:
		return
	if error_type == Logger.ERROR_TYPE_WARNING and not include_warnings:
		return
	var message := rationale if rationale != "" else code
	write_report(message, {"function": function, "file": file, "line": line, "code": code, "type": _type_name(error_type), "stack": stack})


func _type_name(error_type: int) -> String:
	match error_type:
		Logger.ERROR_TYPE_WARNING:
			return "warning"
		Logger.ERROR_TYPE_SCRIPT:
			return "script"
		Logger.ERROR_TYPE_SHADER:
			return "shader"
	return "error"


## Writes a report now, for problems you detect yourself. [param data] is added under [code]data[/code]. Returns the file path, or an empty string when reporting is off, the limit was reached or the same message was already reported.
func report(message: String, data: Dictionary = {}) -> String:
	return write_report(message, {"type": "manual", "data": data})


## Builds the report and writes it. Used by [method report] and by the engine's error hook.
func write_report(message: String, extra: Dictionary) -> String:
	if not enabled:
		return ""
	_mutex.lock()
	var key := message + str(extra.get("file", "")) + str(extra.get("line", ""))
	_counts[key] = int(_counts.get(key, 0)) + 1
	var first: bool = _counts[key] == 1
	var allowed: bool = first and _written < max_per_session
	if allowed:
		_written += 1
	var recent := _recent.duplicate()
	_mutex.unlock()
	if not allowed:
		return ""
	DirAccess.make_dir_recursive_absolute(folder)
	var info := {
		"message": message,
		"time": Time.get_datetime_string_from_system(true),
		"unix": Time.get_unix_time_from_system(),
		"game": str(ProjectSettings.get_setting("application/config/name", "")),
		"version": str(ProjectSettings.get_setting("application/config/version", "")),
		"engine": Engine.get_version_info().get("string", ""),
		"os": OS.get_name() + " " + OS.get_version(),
		"cpu": OS.get_processor_name(),
		"gpu": RenderingServer.get_video_adapter_name() if RenderingServer != null else "",
		"memory_mb": int(OS.get_memory_info().get("physical", 0)) / 1048576,
		"fps": Engine.get_frames_per_second(),
		"scene": get_tree().current_scene.scene_file_path if get_tree() != null and get_tree().current_scene != null else "",
		"log": recent,
	}
	info.merge(extra, true)
	var path := "%s/report_%d_%d.json" % [folder, int(Time.get_unix_time_from_system()), _written]
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return ""
	file.store_string(JSON.stringify(info, "  "))
	file.close()
	reported.emit.call_deferred(path)
	return path


## The report files waiting on this machine.
func pending() -> Array:
	var out: Array = []
	var dir := DirAccess.open(folder)
	if dir == null:
		return out
	for name in dir.get_files():
		if name.ends_with(".json"):
			out.append(folder + "/" + name)
	out.sort()
	return out


## Sends every waiting report to [param url] as JSON (one POST each) and deletes the ones the server accepted. Await it; returns how many were sent.
func send_pending(url: String) -> int:
	var sent := 0
	for path in pending():
		var body := FileAccess.get_file_as_string(path)
		var request := HTTPRequest.new()
		add_child(request)
		var error := request.request(url, ["Content-Type: application/json"], HTTPClient.METHOD_POST, body)
		if error != OK:
			request.queue_free()
			continue
		var result: Array = await request.request_completed
		request.queue_free()
		if int(result[1]) >= 200 and int(result[1]) < 300:
			DirAccess.remove_absolute(path)
			sent += 1
	return sent


## Deletes every waiting report.
func clear() -> void:
	for path in pending():
		DirAccess.remove_absolute(path)
