import json, os, re, shutil, subprocess, sys
from pathlib import Path

engine = os.environ.get("KILN_GODOT", str(Path.home() / ".local/share/kiln-native/engine/kiln-godot"))
godot_source = Path(os.environ.get("KILN_GODOT_SRC", str(Path.home() / "Projects/kiln-godot-src")))
work = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/kiln-engine-lint")
probe = Path(__file__).resolve().parent / "engine_lint_probe.gd"
tests = godot_source / "modules/gdscript/tests/scripts"

warning_names = re.findall(r'PNAME\("([A-Z_]+)"\)', (godot_source / "modules/gdscript/gdscript_warning.cpp").read_text())
if work.exists():
    shutil.rmtree(work)
shutil.copytree(tests, work / "project")
project = work / "project"
for folder in ("completion", "lsp"):
    shutil.rmtree(project / folder, ignore_errors=True)
settings = "config_version=5\n\n[application]\n\nconfig/name=\"lint conformance\"\n\n[debug]\n\n" + "".join(f"gdscript/warnings/{name.lower()}=1\n" for name in warning_names if name not in ("UNTYPED_DECLARATION", "INFERRED_DECLARATION")) + "gdscript/warnings/directory_rules={}\n"
(project / "project.godot").write_text(settings)

scripts = sorted(path for path in project.rglob("*.gd") if ".notest." not in path.name and (path.with_suffix(".out")).exists())
listing = work / "list.txt"
listing.write_text("\n".join("res://" + str(path.relative_to(project)) for path in scripts))
subprocess.run([engine, "--headless", "--path", str(project), "--import"], capture_output=True, timeout=600)
results = work / "results.txt"
environment = dict(os.environ, LINT_LIST=str(listing), LINT_OUT=str(results))
subprocess.run([engine, "--headless", "--path", str(project), "-s", str(probe)], env=environment, capture_output=True, timeout=1200)

engine_results = {}
for line in results.read_text().splitlines():
    path, payload = line.split("\t", 1)
    engine_results[path] = json.loads(payload)

compared = matching = 0
differences = []
for script in scripts:
    resource = "res://" + str(script.relative_to(project))
    expected = script.with_suffix(".out").read_text().splitlines()
    kind = expected[0].strip() if expected else ""
    wanted_warnings = sorted((int(m.group(1)), m.group(2), m.group(3)) for m in (re.match(r"~~ WARNING at line (\d+): \(([A-Z_]+)\) (.*)", row) for row in expected) if m)
    wanted_errors = sorted((int(m.group(1)), m.group(2)) for m in (re.match(r">> ERROR at line (\d+): (.*)", row) for row in expected) if m)
    entries = engine_results.get(resource, [])
    got_warnings = sorted((e["line"], e["code"], e["message"]) for e in entries if e["kind"] == "warning")
    got_errors = [(e["line"], e["message"]) for e in entries if e["kind"] == "error" and e.get("path", resource) in ("", resource)]
    problems = []
    if kind == "GDTEST_ANALYZER_ERROR":
        if sorted(got_errors, key=lambda item: item[0]) != wanted_errors and sorted(got_errors) != sorted(wanted_errors):
            problems.append(f"errors: expected {wanted_errors} got {got_errors}")
    elif kind == "GDTEST_PARSER_ERROR":
        first = expected[1].strip() if len(expected) > 1 else ""
        if not got_errors or got_errors[0][1] != first:
            problems.append(f"first parser error: expected {first!r} got {got_errors[:1]}")
    else:
        if got_warnings != wanted_warnings:
            problems.append(f"warnings: expected {wanted_warnings} got {got_warnings}")
        if kind != "GDTEST_COMPILER_ERROR" and got_errors:
            problems.append(f"unexpected errors {got_errors}")
    compared += 1
    if problems:
        differences.append((resource, problems))
    else:
        matching += 1

for resource, problems in differences:
    print(resource)
    for problem in problems:
        print("   ", problem[:400])
print(f"scripts compared: {compared}, identical to Godot's expected output: {matching}, differing: {len(differences)}")
