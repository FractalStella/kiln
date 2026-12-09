#!/usr/bin/env python3
import json
import os
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ENGINE = os.environ.get("KILN_GODOT") or sys.exit("set KILN_GODOT to the engine binary (tools/build_engine_linux.sh builds it)")
WIDTH, HEIGHT = 640, 360
SHOT = """extends Node
var n := 0
func _process(_d):
	n += 1
	if n == 90 and OS.get_environment("SHOT") != "":
		var image: Image = get_viewport().get_texture().get_image()
		image.convert(Image.FORMAT_RGB8)
		var file := FileAccess.open(OS.get_environment("SHOT"), FileAccess.WRITE)
		file.store_32(image.get_width())
		file.store_32(image.get_height())
		file.store_buffer(image.get_data())
		file.close()
		get_tree().quit()
"""


def play(project, work):
    copy = os.path.join(work, "play")
    shutil.copytree(project, copy)
    with open(os.path.join(copy, "shot.gd"), "w") as handle:
        handle.write(SHOT)
    with open(os.path.join(copy, "project.godot"), "a") as handle:
        handle.write('\n[autoload]\n\nShot="*res://shot.gd"\n')
    out = os.path.join(work, "play.raw")
    game = subprocess.Popen([ENGINE, "--path", copy, "--display-driver", "kiln", "--rendering-driver", "vulkan", "--kiln-shm", os.path.join(work, "play.shm"), "--resolution", f"{WIDTH}x{HEIGHT}", "res://main.tscn"],
                            env=dict(os.environ, SHOT=out, KILN_GAME="1", KILN_WIN=f"{WIDTH}x{HEIGHT}"), stdout=open(os.path.join(work, "play.log"), "w"), stderr=subprocess.STDOUT, stdin=subprocess.PIPE)
    try:
        game.stdin.write(b"live 1\n")
        game.stdin.flush()
        game.wait(timeout=60)
    except subprocess.TimeoutExpired:
        game.kill()
    if not os.path.exists(out):
        sys.exit("the game made no picture:\n" + open(os.path.join(work, "play.log")).read()[-1500:])
    data = open(out, "rb").read()
    width, height = struct.unpack("<II", data[:8])
    return width, height, data[8:]


def view(project, work, flat):
    copy = os.path.join(work, "view")
    shutil.copytree(project, copy)
    shm = os.path.join(work, "view.shm")
    process = subprocess.Popen([ENGINE, "--path", copy, "--script", os.path.join(ROOT, "godot/host/kiln_host.gd"), "--display-driver", "kiln", "--rendering-driver", "vulkan", "--kiln-shm", shm],
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    os.set_blocking(process.stdout.fileno(), False)

    def pump(seconds):
        end = time.time() + seconds
        while time.time() < end:
            ready, _, _ = select.select([process.stdout], [], [], 0.05)
            if ready and not os.read(process.stdout.fileno(), 1 << 20):
                return

    def call(method, args=None):
        payload = (method + "\n" + (json.dumps(args) if args is not None else "")).encode()
        process.stdin.write(b"api %d\n" % len(payload) + payload)
        process.stdin.flush()
        pump(0.4)

    pump(6)
    call("size", [WIDTH, HEIGHT])
    call("open", ["res://main.tscn"])
    call("view3", [{"grid": False, "gizmos": False, "env": True, "cinematic": not flat}])
    if flat:
        call("cam2", [1.0, 0.0, 0.0])
    for _ in range(8):
        call("info", ["."])
    with open(shm, "rb") as handle:
        _, width, height, _ = struct.unpack("<IIII", handle.read(16))
        rgba = handle.read(width * height * 4)
    process.kill()
    rgb = bytearray(width * height * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = rgba[0::4], rgba[1::4], rgba[2::4]
    return width, height, bytes(rgb)


def main():
    kind = sys.argv[1] if len(sys.argv) > 1 else "2d"
    project = os.path.join(ROOT, "tools", "view_parity", kind)
    with tempfile.TemporaryDirectory() as work:
        project = shutil.copytree(project, os.path.join(work, "project"))
        subprocess.run([ENGINE, "--headless", "--path", project, "--import"], capture_output=True, timeout=120)
        first = play(project, work)
        second = view(project, work, kind in ("2d", "sprites"))
    if first[:2] != second[:2]:
        print("sizes differ", first[:2], second[:2])
        return 1
    total = first[0] * first[1]
    colours = len({first[2][i * 3:i * 3 + 3] for i in range(total)})
    if colours < 4:
        print(f"{kind}: the game picture is blank ({colours} colours), so nothing was compared")
        return 1
    different = sum(1 for i in range(total) if max(abs(first[2][i * 3 + c] - second[2][i * 3 + c]) for c in range(3)) > 8)
    print(f"{kind}: differing pixels {different} of {total} ({100.0 * different / total:.2f}%), {colours} colours in the picture")
    return 0 if different <= total // 200 else 1


if __name__ == "__main__":
    sys.exit(main())
