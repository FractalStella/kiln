#!/usr/bin/env python3
"""Kiln's public boards: keeps the public copy of a shared board and shows it as a page.

Kiln sends only what its user chose to show, and this checks it again: a field that is not in `clean` is dropped.
Python's standard library only. It listens on this machine; a web server in front of it does HTTPS (README.md).

    boards.py                 serve
    boards.py list            the shared boards, largest first
    boards.py reports         what visitors reported
    boards.py remove <id>     take a board down for good
"""

import collections
import hashlib
import hmac
import html
import json
import os
import re
import secrets
import sqlite3
import sys
import threading
import time
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


def setting(name, usual):
    return os.environ.get(name) or usual


MB = 1024 * 1024
URL = setting("BOARDS_URL", "http://127.0.0.1:8788").rstrip("/")
PORT = int(setting("BOARDS_PORT", "8788"))
HOST = setting("BOARDS_LISTEN", "127.0.0.1")
DB = setting("BOARDS_DB", "boards.db")
# The most one board may hold, its text and pictures together. Kiln hears it with each answer, so changing it here is enough.
BOARD_BYTES = int(float(setting("BOARDS_BOARD_MB", "5")) * MB)
# The most all boards may hold. Past it no new board is taken; the ones there keep updating.
TOTAL_BYTES = int(float(setting("BOARDS_TOTAL_GB", "10")) * 1024 * MB)
NEW_A_DAY = int(setting("BOARDS_NEW_A_DAY", "20"))
REPORTS_A_DAY = int(setting("BOARDS_REPORTS_A_DAY", "10"))
CONTACT = setting("BOARDS_CONTACT", "")
# A Discord webhook that hears of each report.
WEBHOOK = setting("BOARDS_REPORT_WEBHOOK", "")

CHANGES_A_MINUTE = 40
DAY = 24 * 3600
STATIC = Path(__file__).resolve().parent / "static"
TYPES = {".css": "text/css; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".svg": "image/svg+xml"}
ID = r"[A-Za-z0-9]{16}"
SHA = r"[0-9a-f]{64}"
# Nothing on a page comes from elsewhere, and no words of a board can run as code. Any site may show it in a frame.
POLICY = (
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; "
    "form-action 'self'; base-uri 'none'; frame-ancestors *"
)


class Refused(Exception):
    def __init__(self, status, why, **more):
        super().__init__(why)
        self.status, self.said = status, {"error": why, **more}


# ---------------------------------------------------------------- what a board may hold


def text(value, most):
    if not isinstance(value, str):
        return ""
    return "".join(c for c in value if c in "\n\t" or (ord(c) >= 32 and not 0xD800 <= ord(c) <= 0xDFFF))[:most]


def items(value, most):
    return value[:most] if isinstance(value, list) else []


def colour(value):
    good = isinstance(value, list) and len(value) == 3 and all(type(v) is int and 0 <= v <= 255 for v in value)
    return value if good else [130, 120, 112]


def date(value):
    return value if isinstance(value, str) and re.fullmatch(r"\d{4}-\d{2}-\d{2}", value, re.ASCII) else ""


def clean_card(card, labels, pictures):
    if not isinstance(card, dict):
        return None
    out = {"title": text(card.get("title"), 500)}
    if words := text(card.get("text"), 50_000):
        out["text"] = words
    if who := text(card.get("who"), 200):
        out["who"] = who
    for day in ("start", "due"):
        if when := date(card.get(day)):
            out[day] = when
    if worn := [n for n in items(card.get("labels"), 50) if type(n) is int and 0 <= n < labels]:
        out["labels"] = worn
    steps = [s for s in items(card.get("steps"), 500) if isinstance(s, list) and len(s) == 2]
    if steps:
        out["steps"] = [[s[0] is True, text(s[1], 1000)] for s in steps]
    notes = [n for n in items(card.get("comments"), 500) if isinstance(n, dict)]
    if notes:
        out["comments"] = [{"date": date(n.get("date")), "text": text(n.get("text"), 10_000)} for n in notes]
    if shown := [p for p in items(card.get("pictures"), 100) if isinstance(p, str) and p in pictures]:
        out["pictures"] = shown
    return out


def clean(board):
    """The board with the known fields only, and the size of each picture on it."""
    if not isinstance(board, dict):
        raise Refused(400, "This is not a board")
    sizes = board.get("pictures")
    sizes = sizes if isinstance(sizes, dict) else {}
    sizes = {k: v for k, v in sizes.items() if re.fullmatch(SHA, k) and type(v) is int and 0 < v <= BOARD_BYTES}
    labels = [
        [text(name, 200), colour(ink)]
        for name, ink in (pair for pair in items(board.get("labels"), 200) if isinstance(pair, list) and len(pair) == 2)
    ]
    columns = []
    for column in items(board.get("columns"), 100):
        if isinstance(column, dict):
            cards = (clean_card(c, len(labels), sizes) for c in items(column.get("cards"), 5000))
            columns.append(
                {
                    "name": text(column.get("name"), 200),
                    "color": colour(column.get("color")),
                    "cards": [c for c in cards if c is not None],
                }
            )
    used = {p for column in columns for card in column["cards"] for p in card.get("pictures", [])}
    out = {
        "name": text(board.get("name"), 200) or "Board",
        "color": colour(board.get("color")),
        "labels": labels,
        "columns": columns,
    }
    return out, {k: v for k, v in sizes.items() if k in used}


# ---------------------------------------------------------------- what is kept

_mine = threading.local()
_write = threading.Lock()


def db():
    if getattr(_mine, "path", None) != DB:
        _mine.db = sqlite3.connect(DB, timeout=30, isolation_level=None)
        _mine.db.execute("PRAGMA journal_mode=WAL")
        _mine.db.execute("PRAGMA foreign_keys=ON")
        # What someone stopped sharing is wiped, not only forgotten.
        _mine.db.execute("PRAGMA secure_delete=ON")
        _mine.path = DB
    return _mine.db


def prepare():
    db().execute("PRAGMA auto_vacuum=FULL")
    db().executescript(
        """
        CREATE TABLE IF NOT EXISTS boards(
            id TEXT PRIMARY KEY, key TEXT NOT NULL, json TEXT NOT NULL, version INTEGER NOT NULL,
            bytes INTEGER NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL, removed INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS pictures(
            board TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE, sha TEXT NOT NULL, bytes INTEGER NOT NULL,
            data BLOB, PRIMARY KEY(board, sha));
        CREATE TABLE IF NOT EXISTS reports(
            id INTEGER PRIMARY KEY, board TEXT NOT NULL, at INTEGER NOT NULL, why TEXT NOT NULL);
        """
    )


class change:
    """One change of the database, whole or not at all."""

    def __enter__(self):
        _write.acquire()
        try:
            db().execute("BEGIN IMMEDIATE")
        except BaseException:
            _write.release()
            raise
        return db()

    def __exit__(self, kind, *_):
        try:
            db().execute("ROLLBACK" if kind else "COMMIT")
        finally:
            _write.release()


def hashed(key):
    return hashlib.sha256(key.encode()).hexdigest()


def find(board):
    row = db().execute("SELECT key, json, version, updated, removed FROM boards WHERE id=?", (board,)).fetchone()
    if row is None:
        raise Refused(404, "There is no such board. Its owner may have stopped sharing it")
    if row[4]:
        raise Refused(410, "This board was taken down")
    return row


def owned(board, key):
    row = db().execute("SELECT key FROM boards WHERE id=?", (board,)).fetchone()
    if row is None:
        raise Refused(404, "There is no such board")
    if not hmac.compare_digest(row[0], hashed(key)):
        raise Refused(401, "This is not the key of that board")


def put(board, sent):
    """Shows `sent` as `board`. Answers which pictures it still needs."""
    kept, sizes = clean(sent)
    body = json.dumps(kept, ensure_ascii=False, separators=(",", ":"))
    size = len(body.encode()) + sum(sizes.values())
    if size > BOARD_BYTES:
        raise Refused(413, "This board is too large to share", bytes=size, limit=BOARD_BYTES)
    with change() as d:
        was = d.execute("SELECT removed FROM boards WHERE id=?", (board,)).fetchone()
        if was is None:
            raise Refused(404, "There is no such board")
        if was[0]:
            raise Refused(410, "This board was taken down")
        d.execute(
            "UPDATE boards SET json=?, version=version+1, bytes=?, updated=? WHERE id=?",
            (body, size, int(time.time()), board),
        )
        here = dict(d.execute("SELECT sha, bytes FROM pictures WHERE board=?", (board,)))
        for sha in here:
            if sha not in sizes:
                d.execute("DELETE FROM pictures WHERE board=? AND sha=?", (board, sha))
        for sha, length in sizes.items():
            if here.get(sha) != length:
                d.execute("INSERT OR REPLACE INTO pictures(board, sha, bytes) VALUES(?,?,?)", (board, sha, length))
        missing = [r[0] for r in d.execute("SELECT sha FROM pictures WHERE board=? AND data IS NULL", (board,))]
    return {"missing": missing, "bytes": size, "limit": BOARD_BYTES}


def create(sent):
    used = db().execute("SELECT COALESCE(SUM(bytes), 0) FROM boards").fetchone()[0]
    if used >= TOTAL_BYTES:
        raise Refused(507, "The server has no room for new boards right now")
    alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
    board, key = "".join(secrets.choice(alphabet) for _ in range(16)), secrets.token_urlsafe(32)
    now = int(time.time())
    with change() as d:
        d.execute("INSERT INTO boards VALUES(?,?,'{}',0,0,?,?,0)", (board, hashed(key), now, now))
    try:
        said = put(board, sent)
    except BaseException:
        with change() as d:
            d.execute("DELETE FROM boards WHERE id=?", (board,))
        raise
    return {"id": board, "key": key, "url": f"{URL}/b/{board}", **said}


def put_picture(board, sha, data):
    row = db().execute("SELECT bytes FROM pictures WHERE board=? AND sha=?", (board, sha)).fetchone()
    if row is None:
        raise Refused(404, "No card of this board shows that picture")
    if len(data) != row[0] or hashlib.sha256(data).hexdigest() != sha or not data.startswith(b"\xff\xd8\xff"):
        raise Refused(400, "This is not that picture")
    with change() as d:
        d.execute("UPDATE pictures SET data=? WHERE board=? AND sha=?", (data, board, sha))
        # The pages that are open fetch it again.
        d.execute("UPDATE boards SET version=version+1 WHERE id=?", (board,))
    return {"ok": True}


def forget(board):
    with change() as d:
        d.execute("DELETE FROM reports WHERE board=?", (board,))
        d.execute("DELETE FROM boards WHERE id=?", (board,))


def take_down(board):
    """Empties a board but keeps its place, so that Kiln hears why it no longer updates."""
    with change() as d:
        d.execute("DELETE FROM pictures WHERE board=?", (board,))
        d.execute("DELETE FROM reports WHERE board=?", (board,))
        return d.execute("UPDATE boards SET removed=1, json='{}', bytes=0 WHERE id=?", (board,)).rowcount


def report(board, why):
    find(board)
    with change() as d:
        d.execute("INSERT INTO reports(board, at, why) VALUES(?,?,?)", (board, int(time.time()), why))
    print(f"report: {board}", flush=True)
    if WEBHOOK:
        threading.Thread(target=tell, args=(board, why), daemon=True).start()


def tell(board, why):
    # The words are a stranger's: they must not ping anyone.
    said = {"content": f"A shared board was reported: {URL}/b/{board}\n{why[:1500]}", "allowed_mentions": {"parse": []}}
    ask = urllib.request.Request(
        WEBHOOK, json.dumps(said).encode(), {"Content-Type": "application/json", "User-Agent": "kiln-boards"}
    )
    try:
        urllib.request.urlopen(ask, timeout=10).close()
    except OSError as e:
        print(f"could not send a report on: {type(e).__name__}", flush=True)


# ---------------------------------------------------------------- how often


class Often:
    """Counts what each visitor does, in memory only: no address is ever written down."""

    def __init__(self):
        self.lock, self.seen = threading.Lock(), {}

    def check(self, what, who, most, within):
        now = time.monotonic()
        with self.lock:
            if len(self.seen) > 10_000:
                self.seen = {k: v for k, v in self.seen.items() if v[1] and v[1][-1] > now - v[0]}
            _, times = self.seen.setdefault((what, who), (within, collections.deque()))
            while times and times[0] <= now - within:
                times.popleft()
            if len(times) >= most:
                raise Refused(429, "Too many at once. Try again later")
            times.append(now)


OFTEN = Often()

# ---------------------------------------------------------------- pages


def page(title, body, about="", script=False):
    e = html.escape
    code = '<script src="/static/board.js" defer></script>' if script else ""
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<meta name="referrer" content="no-referrer">
<title>{e(title)}</title>
<meta property="og:title" content="{e(title)}">
<meta property="og:description" content="{e(about)}">
<meta name="twitter:card" content="summary">
<link rel="stylesheet" href="/static/board.css">
{code}
</head>
<body>
{body}
</body>
</html>
"""


def board_page(board):
    _, body, *_ = find(board)
    shown = json.loads(body)
    count = sum(len(c["cards"]) for c in shown["columns"])
    about = f"{count} card{'' if count == 1 else 's'} on a board made with Kiln"
    return page(
        shown["name"],
        f"""<header><h1 id="name">{html.escape(shown["name"])}</h1><p id="updated"></p></header>
<main id="columns" tabindex="0" aria-label="Columns"><noscript>This board needs JavaScript.</noscript></main>
<footer><span>Made with Kiln</span><a href="/about" target="_blank" rel="noopener">About these pages</a>
<a href="/b/{board}/report" target="_blank" rel="noopener">Report this board</a></footer>
<dialog id="card" aria-labelledby="card-title"></dialog>""",
        about,
        script=True,
    )


def report_page(board):
    find(board)
    return page(
        "Report this board",
        f"""<main class="text"><h1>Report this board</h1>
<form method="post" action="/b/{board}/report">
<label for="why">What is wrong with it?</label>
<textarea id="why" name="why" rows="6" maxlength="2000" required></textarea>
<button>Send the report</button>
</form></main>""",
    )


def about_page():
    ask = f"<p>Questions, or something that must go: {html.escape(CONTACT)}</p>" if CONTACT else ""
    return page(
        "About these pages",
        f"""<main class="text"><h1>About these pages</h1>
<p>A board here is a public copy that someone shared from Kiln. Anyone with its link can see it. Nobody can change it
from here.</p>
<p>The server keeps what its owner chose to show, and wipes it when they stop sharing. It sets no cookies and does not
write down who visits. Something you report is kept until it is dealt with.</p>
{ask}
<p>To report a board, use the link under it.</p></main>""",
    )


# ---------------------------------------------------------------- the server


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server_version = "boards"
    sys_version = ""
    timeout = 30

    def log_message(self, *_):
        pass

    def finish(self):
        super().finish()
        # Each connection has a thread of its own, and that one's way into the database.
        if getattr(_mine, "path", None):
            _mine.db.close()
            _mine.path = None

    def who(self):
        # Only the web server in front can reach this port; Cloudflare in front of that names the visitor.
        passed = self.headers.get("X-Forwarded-For", "").split(",")[-1].strip()
        return self.headers.get("CF-Connecting-IP") or passed or self.client_address[0]

    def body(self, most):
        try:
            length = int(self.headers["Content-Length"])
        except (KeyError, TypeError, ValueError):
            self.close_connection = True
            raise Refused(411, "Say how long it is") from None
        if not 0 <= length <= most:
            self.close_connection = True
            raise Refused(413, "This is too large", limit=BOARD_BYTES)
        data = self.rfile.read(length)
        if len(data) != length:
            self.close_connection = True
            raise Refused(400, "It broke off")
        self.taken = True
        return data

    def json_body(self):
        # A board of only text can take up to twice its size when its letters are written as codes.
        try:
            return json.loads(self.body(2 * BOARD_BYTES + MB))
        except (ValueError, RecursionError):
            raise Refused(400, "This is not JSON") from None

    def key(self):
        kind, _, key = self.headers.get("Authorization", "").partition(" ")
        return key.strip() if kind == "Bearer" else ""

    def answer(self, status, data, kind="application/json; charset=utf-8", more=()):
        if not isinstance(data, bytes):
            data = (data if isinstance(data, str) else json.dumps(data)).encode()
        if self.command in ("POST", "PUT", "DELETE") and not self.taken and self.headers.get("Content-Length", "0") != "0":
            # What was not read would be taken for the next request.
            self.close_connection = True
        self.send_response(status)
        head = {
            "Content-Type": kind,
            "Content-Length": str(len(data)),
            "Content-Security-Policy": POLICY,
            "X-Content-Type-Options": "nosniff",
            "Referrer-Policy": "no-referrer",
            # No copy stays with Cloudflare or a proxy once a board is no longer shared.
            "Cache-Control": "private, no-cache",
            **dict(more),
        }
        for name, value in head.items():
            self.send_header(name, value)
        if self.close_connection:
            self.send_header("Connection", "close")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def html(self, text, status=200):
        self.answer(status, text, "text/html; charset=utf-8")

    def tagged(self, tag, data, kind):
        """Answers "the same as you have" when it is."""
        tag = f'"{tag}"'
        if tag in self.headers.get("If-None-Match", ""):
            self.send_response(304)
            self.send_header("ETag", tag)
            self.send_header("Cache-Control", "private, no-cache")
            self.end_headers()
        else:
            self.answer(200, data(), kind, [("ETag", tag)])

    def handle_one(self):
        self.taken = False
        path = self.path.split("?")[0]
        method = "GET" if self.command == "HEAD" else self.command
        for verb, pattern, does in ROUTES:
            if verb == method and (m := re.fullmatch(pattern, path)):
                break
        else:
            does, m = None, None
        try:
            if does is None:
                raise Refused(404, "There is nothing here")
            does(self, *m.groups())
        except Refused as e:
            if path.startswith("/api/") or path.endswith("data.json"):
                self.answer(e.status, e.said)
            else:
                words = html.escape(e.said["error"])
                self.html(page("Not here", f'<main class="text"><h1>{words}</h1></main>'), e.status)
        except (ConnectionError, TimeoutError):
            self.close_connection = True
        except Exception as e:  # noqa: BLE001 the server goes on; the visitor hears nothing of the inside
            print(f"{method} {pattern}: {type(e).__name__}: {e}", file=sys.stderr, flush=True)
            self.close_connection = True
            self.answer(500, {"error": "Something went wrong on the server"})

    do_GET = do_HEAD = do_POST = do_PUT = do_DELETE = handle_one

    # Kiln

    def new(self):
        # Before the reading, which costs the most.
        OFTEN.check("try", self.who(), 3 * NEW_A_DAY, DAY)
        sent = self.json_body()
        clean(sent)
        OFTEN.check("new", self.who(), NEW_A_DAY, DAY)
        self.answer(201, create(sent))

    def update(self, board):
        owned(board, self.key())
        OFTEN.check("change", board, CHANGES_A_MINUTE, 60)
        self.answer(200, put(board, self.json_body()))

    def picture(self, board, sha):
        owned(board, self.key())
        self.answer(200, put_picture(board, sha, self.body(BOARD_BYTES)))

    def stop(self, board):
        owned(board, self.key())
        forget(board)
        self.answer(200, {"ok": True})

    # Visitors

    def show(self, board):
        self.html(board_page(board))

    def data(self, board):
        _, body, version, updated, _ = find(board)
        there = db().execute("SELECT sha FROM pictures WHERE board=? AND data IS NOT NULL", (board,))
        said = lambda: json.dumps({**json.loads(body), "updated": updated, "there": [r[0] for r in there]}, ensure_ascii=False)
        self.tagged(version, said, "application/json; charset=utf-8")

    def see_picture(self, board, sha):
        find(board)
        row = db().execute("SELECT data FROM pictures WHERE board=? AND sha=? AND data IS NOT NULL", (board, sha)).fetchone()
        if row is None:
            raise Refused(404, "There is no such picture")
        self.tagged(sha, lambda: row[0], "image/jpeg")

    def ask_report(self, board):
        self.html(report_page(board))

    def report(self, board):
        from urllib.parse import parse_qs

        words = parse_qs(self.body(20_000).decode(errors="replace")).get("why", [""])[0]
        words = text(words, 2000).strip()
        if not words:
            raise Refused(400, "Say what is wrong with it")
        find(board)
        OFTEN.check("report", self.who(), REPORTS_A_DAY, DAY)
        report(board, words)
        self.html(page("Thank you", '<main class="text"><h1>Thank you, the report was sent</h1></main>'))

    def about(self):
        self.html(about_page())

    def static(self, name):
        file = STATIC / name
        if not file.is_file():
            raise Refused(404, "There is nothing here")
        data = file.read_bytes()
        self.tagged(hashlib.sha256(data).hexdigest()[:16], lambda: data, TYPES[file.suffix])


ROUTES = [
    ("POST", r"/api/boards", Handler.new),
    ("PUT", rf"/api/boards/({ID})", Handler.update),
    ("DELETE", rf"/api/boards/({ID})", Handler.stop),
    ("PUT", rf"/api/boards/({ID})/pictures/({SHA})", Handler.picture),
    ("GET", rf"/b/({ID})", Handler.show),
    ("GET", rf"/b/({ID})/data\.json", Handler.data),
    ("GET", rf"/b/({ID})/img/({SHA})\.jpg", Handler.see_picture),
    ("GET", rf"/b/({ID})/report", Handler.ask_report),
    ("POST", rf"/b/({ID})/report", Handler.report),
    ("GET", r"/about", Handler.about),
    ("GET", r"/static/([a-z]+\.(?:css|js))", Handler.static),
]


class Server(ThreadingHTTPServer):
    daemon_threads = True
    request_queue_size = 128


def day(at):
    return time.strftime("%Y-%m-%d %H:%M", time.gmtime(at))


def main(args):
    prepare()
    match args:
        case []:
            print(f"boards on {HOST}:{PORT}, shown at {URL}, {BOARD_BYTES / MB:g} MB each", flush=True)
            Server((HOST, PORT), Handler).serve_forever()
        case ["list"]:
            for board, size, updated, removed, body in db().execute(
                "SELECT id, bytes, updated, removed, json FROM boards ORDER BY bytes DESC"
            ):
                name = "(taken down)" if removed else json.loads(body).get("name", "")
                print(f"{URL}/b/{board}  {size / MB:6.2f} MB  {day(updated)}  {name}")
        case ["reports"]:
            for board, at, why in db().execute("SELECT board, at, why FROM reports ORDER BY at"):
                print(f"{day(at)}  {URL}/b/{board}\n    " + why.replace("\n", "\n    "))
        case ["remove", board]:
            board = board.rstrip("/").rsplit("/", 1)[-1]
            print("Taken down" if take_down(board) else "There is no such board")
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
