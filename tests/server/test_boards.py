#!/usr/bin/env python3
"""The boards server (server/boards), over real HTTP on this machine."""

import hashlib
import json
import os
import secrets
import socket
import sys
import tempfile
import threading
import time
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

    def make(self, sent=None, **head):
        new = {"id": secrets.token_hex(12), "key": secrets.token_urlsafe(32)}
        body = board() if sent is None else sent
        return new, self.ask("POST", f"/api/boards/{new['id']}", body, new["key"], **head)

    def share(self, sent=None):
        new, (status, said, _) = self.make(sent)
        self.assertEqual(status, 201, said)
        return {**new, **json.loads(said)}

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
        self.assertEqual(boards.db().execute("SELECT COUNT(*) FROM pictures").fetchone()[0], 0)
        self.assertEqual(boards.db().execute("SELECT json, name, bytes FROM boards").fetchall(), [("{}", "", 0)])

    def test_a_link_that_is_gone_is_never_used_again(self):
        for taken_down, status in ((False, 404), (True, 410)):
            new = self.share()
            here = f"/api/boards/{new['id']}"
            if taken_down:
                boards.empty(new["id"], boards.TAKEN_DOWN)
            self.assertEqual(self.ask("DELETE", here, key=new["key"])[0], 200)
            self.assertEqual(self.ask("POST", here, board(), "stranger" * 8)[0], 401)
            for method in ("POST", "PUT"):
                self.assertEqual(self.ask(method, here, board(), new["key"])[0], status)
            self.assertEqual(self.ask("GET", f"/b/{new['id']}")[0], status)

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
        for sent in (b"[]", b"3", b"{", b"\xff", b"[" * 15_000):
            self.assertEqual(self.make(sent)[1][0], 400, sent[:9])
        odd = {"columns": [3, {"cards": [None, {"title": 4, "steps": [1, [2]], "comments": "x"}]}], "labels": [[1]], "name": "\ud800"}
        self.assertEqual(self.make(odd)[1][0], 201)

    def test_the_size_limit_counts_words_and_pictures(self):
        big = board(text="é" * 11_000)
        _, (status, said, _) = self.make(big)
        self.assertEqual((status, json.loads(said)["limit"]), (413, boards.BOARD_BYTES))
        heavy = board()
        heavy["pictures"][SHA] = boards.BOARD_BYTES
        self.assertEqual(self.make(heavy)[1][0], 413)
        self.assertEqual(boards.db().execute("SELECT COUNT(*) FROM boards").fetchone()[0], 0, "nothing is left of them")

    def test_a_picture_must_be_the_one_that_was_named(self):
        new = self.share()
        here = f"/api/boards/{new['id']}/pictures/"
        self.assertEqual(self.ask("PUT", here + SHA, b"x" * len(JPEG), new["key"])[0], 400)
        self.assertEqual(self.ask("PUT", here + "0" * 64, JPEG, new["key"])[0], 409, "the board itself is not gone")
        self.assertEqual(self.ask("PUT", here + SHA, JPEG + b"more", new["key"])[0], 400)
        version = lambda: boards.db().execute("SELECT version FROM boards").fetchone()[0]
        self.assertEqual(self.ask("PUT", here + SHA, JPEG, new["key"])[0], 200)
        was = version()
        self.assertEqual(self.ask("PUT", here + SHA, JPEG, new["key"])[0], 200)
        self.assertEqual(version(), was, "the same picture again changes nothing")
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
        self.assertEqual(boards.empty(new["id"], boards.TAKEN_DOWN), 1)
        self.assertEqual(self.ask("GET", f"/b/{new['id']}")[0], 410)
        self.assertEqual(self.ask("PUT", f"/api/boards/{new['id']}", board(), new["key"])[0], 410)
        self.assertEqual(self.ask("DELETE", f"/api/boards/{new['id']}", key=new["key"])[0], 200)

    def test_one_visitor_cannot_fill_the_server(self):
        for _ in range(boards.NEW_A_DAY):
            self.share()
        self.assertEqual(self.make()[1][0], 429)
        self.assertEqual(self.make(CF_Connecting_IP="203.0.113.7")[1][0], 429, "a header anyone can send counts for nothing")
        self.assertEqual(self.make(X_Forwarded_For="203.0.113.9")[1][0], 201)
        for n in range(boards.NEW_A_DAY):
            self.assertEqual(self.make(X_Forwarded_For=f"2001:db8::{n:x}")[1][0], 201)
        self.assertEqual(self.make(X_Forwarded_For="2001:db8::ffff")[1][0], 429, "one IPv6 user has many addresses")
        said = [self.make(X_Forwarded_For=f"2001:db8:1:{n:x}00::1")[1][0] for n in range(3 * boards.NEW_A_DAY + 1)]
        self.assertEqual((said[0], said[-2], said[-1]), (201, 201, 429), "nor does a rented /48 help")

    def test_everyone_together_has_a_limit_too(self):
        most, boards.ALL_NEW_A_DAY = boards.ALL_NEW_A_DAY, 2
        try:
            said = [self.make(X_Forwarded_For=f"203.0.113.{n}")[1][0] for n in range(3)]
        finally:
            boards.ALL_NEW_A_DAY = most
        self.assertEqual(said, [201, 201, 429])

    def test_pictures_that_never_end_do_not_pile_up(self):
        new = self.share()
        head = f"PUT /api/boards/{new['id']}/pictures/{SHA} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {new['key']}\r\n"
        with socket.create_connection(("127.0.0.1", self.server.server_port), timeout=10) as line:
            line.sendall(f"{head}Content-Length: {len(JPEG)}\r\n\r\n".encode() + JPEG[:-1])
            until = time.monotonic() + 5
            while not boards.COMING.boards and time.monotonic() < until:
                time.sleep(0.01)
            self.assertEqual(self.ask("PUT", f"/api/boards/{new['id']}/pictures/{SHA}", JPEG, new["key"])[0], 503)
            line.sendall(JPEG[-1:])
            self.assertIn(b" 200 ", line.recv(100))
        self.assertEqual(self.shown(new)["there"], [SHA])

    def test_one_visitor_does_not_hold_up_the_pictures_of_others(self):
        coming = boards.Uploads()
        with coming.one("a", "me"), coming.one("b", "me"):
            with self.assertRaises(boards.Refused), coming.one("c", "me"):
                pass
            with coming.one("d", "someone else"):
                self.assertEqual(len(coming.boards), 3)
        self.assertEqual(coming.boards, {})

    def test_a_body_that_drips_is_cut_off(self):
        most, boards.ARRIVES = boards.ARRIVES, -1
        try:
            self.assertEqual(self.make()[1][0], 408)
        finally:
            boards.ARRIVES = most

    def test_a_full_server_takes_no_new_board(self):
        new = self.share()
        room, boards.TOTAL_BYTES = boards.TOTAL_BYTES, 1
        try:
            self.assertEqual(self.make()[1][0], 507)
            self.assertEqual(self.ask("PUT", f"/api/boards/{new['id']}", board(), new["key"])[0], 200)
        finally:
            boards.TOTAL_BYTES = room

    def test_a_board_that_only_promises_pictures_takes_no_room(self):
        sent = board()
        sent["pictures"][SHA] = boards.BOARD_BYTES - 2000
        self.share(sent)
        self.assertLess(boards.used(), 1000)

    def test_the_same_new_board_twice_is_one(self):
        new = self.share()
        path = f"/api/boards/{new['id']}"
        self.assertEqual(self.ask("POST", path, board(), new["key"])[0], 200)
        self.assertEqual(self.ask("POST", path, board(), "x" * 40)[0], 401)
        self.assertEqual(self.ask("POST", f"/api/boards/{'0' * 24}", board(), "short")[0], 404)

    def test_a_body_nobody_reads_is_not_the_next_request(self):
        new = self.share()
        tag = self.ask("GET", f"/b/{new['id']}/data.json")[2]["ETag"]
        inner = "GET /static/board.css HTTP/1.1\r\nHost: x\r\n\r\n"
        length = f"Content-Length: {len(inner)}\r\n"
        for path, head in (
            ("/about", length),
            ("/about", "Transfer-Encoding: chunked\r\n"),
            ("/about", length * 2),
            (f"/b/{new['id']}/data.json", f"If-None-Match: {tag}\r\n{length}"),
        ):
            with socket.create_connection(("127.0.0.1", self.server.server_port), timeout=10) as line:
                line.sendall(f"GET {path} HTTP/1.1\r\nHost: x\r\n{head}\r\n{inner}".encode())
                said = b""
                try:
                    while part := line.recv(65536):
                        said += part
                except ConnectionResetError:
                    pass
            self.assertEqual(said.count(b"HTTP/1.1 "), 1, head)

    def test_what_is_no_longer_shared_is_on_no_disk(self):
        for gone in ("change", "stop", "take down"):
            words = f"private {secrets.token_hex(8)}"
            new = self.share(board(text=words))
            path = f"/api/boards/{new['id']}"
            if gone == "change":
                self.ask("PUT", path, board(), new["key"])
            elif gone == "stop":
                self.ask("DELETE", path, key=new["key"])
            else:
                boards.empty(new["id"], boards.TAKEN_DOWN)
            for file in Path(self.dir.name).iterdir():
                self.assertNotIn(words.encode(), file.read_bytes(), f"{gone}: {file.name}")
        self.assertEqual(boards.db().execute("PRAGMA auto_vacuum").fetchone()[0], 1)

    def test_files_of_the_server_stay_inside(self):
        for path in ("/static/../boards.py", "/static/boards.py", "/data/boards.db", "/static/%2e%2e/boards.py"):
            self.assertEqual(self.ask("GET", path)[0], 404)
        self.assertEqual(self.ask("GET", "/static/board.js")[0], 200)


if __name__ == "__main__":
    unittest.main()
