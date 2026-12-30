#!/usr/bin/env python3
"""The boards server (server/boards), over real HTTP on this machine."""

import hashlib
import json
import os
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from pathlib import Path

os.environ["BOARDS_BOARD_MB"] = "0.02"
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "server" / "boards"))
import boards  # noqa: E402

JPEG = b"\xff\xd8\xff\xe0" + b"picture" * 20
SHA = hashlib.sha256(JPEG).hexdigest()


def board(**more):
    card = {"title": "Commission 12", "labels": [0], "due": "2027-01-04", "pictures": [SHA]}
    return {
        "name": "Commissions",
        "labels": [["Art", [214, 96, 150]]],
        "columns": [{"name": "To do", "color": [92, 160, 232], "cards": [{**card, **more}]}],
        "pictures": {SHA: len(JPEG)},
    }


class Boards(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        boards.DB = str(Path(self.dir.name) / "boards.db")
        boards.OFTEN = boards.Often()
        boards.prepare()
        self.server = boards.Server(("127.0.0.1", 0), boards.Handler)
        self.at = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()
        self.dir.cleanup()

    def ask(self, method, path, body=None, key="", **head):
        data = json.dumps(body).encode() if isinstance(body, dict) else body
        head = {k.replace("_", "-"): v for k, v in head.items()}
        if key:
            head["Authorization"] = f"Bearer {key}"
        request = urllib.request.Request(self.at + path, data, head, method=method)
        try:
            with urllib.request.urlopen(request, timeout=10) as said:
                return said.status, said.read(), said.headers
        except urllib.error.HTTPError as e:
            with e:
                return e.code, e.read(), e.headers

    def share(self, sent=None):
        status, said, _ = self.ask("POST", "/api/boards", sent or board())
        self.assertEqual(status, 201, said)
        return json.loads(said)

    def shown(self, new):
        status, said, _ = self.ask("GET", f"/b/{new['id']}/data.json")
        self.assertEqual(status, 200)
        return json.loads(said)

    def test_a_board_is_shared_changed_and_stopped(self):
        new = self.share()
        self.assertEqual(new["missing"], [SHA])
        here = f"/api/boards/{new['id']}"
        picture = f"/b/{new['id']}/img/{SHA}.jpg"
        self.assertEqual(self.ask("GET", picture)[0], 404)
        self.assertEqual(self.ask("PUT", f"{here}/pictures/{SHA}", JPEG, new["key"])[0], 200)
        self.assertEqual(self.ask("GET", picture)[1], JPEG)
        self.assertEqual(self.shown(new)["there"], [SHA])
        status, said, _ = self.ask("PUT", here, board(title="Sketch", pictures=[]), new["key"])
        self.assertEqual((status, json.loads(said)["missing"]), (200, []))
        self.assertEqual(self.shown(new)["columns"][0]["cards"][0]["title"], "Sketch")
        self.assertEqual(self.ask("GET", picture)[0], 404, "a picture that was taken off is gone at once")
        self.assertEqual(self.ask("DELETE", here, key=new["key"])[0], 200)
        self.assertEqual(self.ask("GET", f"/b/{new['id']}")[0], 404)
        for table in ("boards", "pictures"):
            self.assertEqual(boards.db().execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0], 0)

    def test_only_its_key_changes_a_board(self):
        new, other = self.share(), self.share()
        here = f"/api/boards/{new['id']}"
        for key in ("", "wrong", other["key"], "é"):
            for method, path in (("PUT", here), ("DELETE", here), ("PUT", f"{here}/pictures/{SHA}")):
                self.assertEqual(self.ask(method, path, board(), key.encode().decode("latin-1"))[0], 401)
        self.assertNotIn(new["key"], "".join(map(str, boards.db().execute("SELECT * FROM boards").fetchall())))

    def test_fields_that_are_not_known_are_dropped(self):
        sent = board(files=["/home/me/secret"], log=[["a", "b"]], due="tomorrow", labels=[0, 7, "x", True])
        sent["link"] = "/home/me/board.kboard"
        new = self.share(sent)
        kept = json.dumps(self.shown(new))
        self.assertNotIn("/home/me", kept)
        self.assertNotIn("tomorrow", kept)
        self.assertEqual(self.shown(new)["columns"][0]["cards"][0]["labels"], [0])

    def test_nonsense_is_refused_and_never_breaks_the_server(self):
        for sent in (b"[]", b"3", b"{", b"\xff", b"[" * 50_000):
            self.assertEqual(self.ask("POST", "/api/boards", sent)[0], 400, sent[:9])
        odd = {"columns": [3, {"cards": [None, {"title": 4, "steps": [1, [2]], "comments": "x"}]}], "labels": [[1]], "name": "\ud800"}
        self.assertEqual(self.ask("POST", "/api/boards", odd)[0], 201)

    def test_the_size_limit_counts_words_and_pictures(self):
        big = board(text="é" * 11_000)
        status, said, _ = self.ask("POST", "/api/boards", big)
        self.assertEqual((status, json.loads(said)["limit"]), (413, boards.BOARD_BYTES))
        heavy = board()
        heavy["pictures"][SHA] = boards.BOARD_BYTES
        self.assertEqual(self.ask("POST", "/api/boards", heavy)[0], 413)
        self.assertEqual(boards.db().execute("SELECT COUNT(*) FROM boards").fetchone()[0], 0, "nothing is left of them")

    def test_a_picture_must_be_the_one_that_was_named(self):
        new = self.share()
        here = f"/api/boards/{new['id']}/pictures/"
        self.assertEqual(self.ask("PUT", here + SHA, b"x" * len(JPEG), new["key"])[0], 400)
        self.assertEqual(self.ask("PUT", here + "0" * 64, JPEG, new["key"])[0], 404)
        page = b"<script>alert(1)</script>"
        sha = hashlib.sha256(page).hexdigest()
        sent = board(pictures=[sha])
        sent["pictures"] = {sha: len(page)}
        self.ask("PUT", f"/api/boards/{new['id']}", sent, new["key"])
        self.assertEqual(self.ask("PUT", here + sha, page, new["key"])[0], 400)

    def test_words_of_a_board_are_never_html(self):
        sent = board()
        sent["name"] = "<script>alert(1)</script>"
        _, page, head = self.ask("GET", f"/b/{self.share(sent)['id']}")
        self.assertNotIn(b"<script>alert", page)
        self.assertIn("script-src 'self'", head["Content-Security-Policy"])
        self.assertIn("frame-ancestors *", head["Content-Security-Policy"])
        self.assertIn("no-cache", head["Cache-Control"])

    def test_an_unchanged_board_is_not_sent_again(self):
        new = self.share()
        path = f"/b/{new['id']}/data.json"
        tag = self.ask("GET", path)[2]["ETag"]
        self.assertEqual(self.ask("GET", path, If_None_Match=tag)[0], 304)
        self.ask("PUT", f"/api/boards/{new['id']}", board(title="New"), new["key"])
        self.assertEqual(self.ask("GET", path, If_None_Match=tag)[0], 200)

    def test_a_reported_board_can_be_taken_down(self):
        new = self.share()
        path = f"/b/{new['id']}/report"
        self.assertEqual(self.ask("GET", path)[0], 200)
        self.assertEqual(self.ask("POST", path, b"why=")[0], 400)
        self.assertEqual(self.ask("POST", path, b"why=Not+theirs")[0], 200)
        self.assertEqual(boards.db().execute("SELECT why FROM reports").fetchall(), [("Not theirs",)])
        self.assertEqual(boards.take_down(new["id"]), 1)
        self.assertEqual(self.ask("GET", f"/b/{new['id']}")[0], 410)
        self.assertEqual(self.ask("PUT", f"/api/boards/{new['id']}", board(), new["key"])[0], 410)
        self.assertEqual(self.ask("DELETE", f"/api/boards/{new['id']}", key=new["key"])[0], 200)

    def test_one_visitor_cannot_fill_the_server(self):
        for _ in range(boards.NEW_A_DAY):
            self.share()
        self.assertEqual(self.ask("POST", "/api/boards", board())[0], 429)
        self.assertEqual(self.ask("POST", "/api/boards", board(), CF_Connecting_IP="203.0.113.9")[0], 201)

    def test_a_full_server_takes_no_new_board(self):
        new = self.share()
        room, boards.TOTAL_BYTES = boards.TOTAL_BYTES, 1
        try:
            self.assertEqual(self.ask("POST", "/api/boards", board())[0], 507)
            self.assertEqual(self.ask("PUT", f"/api/boards/{new['id']}", board(), new["key"])[0], 200)
        finally:
            boards.TOTAL_BYTES = room

    def test_files_of_the_server_stay_inside(self):
        for path in ("/static/../boards.py", "/static/boards.py", "/data/boards.db", "/static/%2e%2e/boards.py"):
            self.assertEqual(self.ask("GET", path)[0], 404)
        self.assertEqual(self.ask("GET", "/static/board.js")[0], 200)


if __name__ == "__main__":
    unittest.main()
