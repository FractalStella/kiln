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
import contextlib
import hashlib
import hmac
import html
import ipaddress
import json
import os
import re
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
# The most its words may be of that: JSON takes many times its size while it is read.
TEXT_BYTES = min(MB, BOARD_BYTES)
# The most all boards may hold. Past it no new board and no new picture is taken; the words of the ones there keep updating.
TOTAL_BYTES = int(float(setting("BOARDS_TOTAL_GB", "10")) * 1024 * MB)
NEW_A_DAY = int(setting("BOARDS_NEW_A_DAY", "20"))
# Of everyone together: someone with many addresses fills the server in days, not in hours.
ALL_NEW_A_DAY = int(setting("BOARDS_ALL_NEW_A_DAY", "1000"))
REPORTS_A_DAY = int(setting("BOARDS_REPORTS_A_DAY", "10"))
CONTACT = setting("BOARDS_CONTACT", "")
# A Discord webhook that hears of each report.
WEBHOOK = setting("BOARDS_REPORT_WEBHOOK", "")

# The header that names a visitor. Empty: the last address of X-Forwarded-For. Only a header that the web server in front
# vouches for (README.md), or the limits by address mean nothing.
VISITOR_HEADER = setting("BOARDS_VISITOR_HEADER", "")

CHANGES_A_MINUTE = 40
PICTURES_A_MINUTE = 600
CONNECTIONS = 200
READING = 4
# Pictures that are taken in at once: each is in memory until it is whole.
UPLOADS = 16
UPLOADS_EACH = 2
# How long one request may take to arrive, however slowly it drips.
ARRIVES = 60
# `boards.removed`. The row of a page that is gone stays, empty: its id is never free, or a stranger could put a page of
# their own at a link that is out there, and a board that was taken down could come back.
TAKEN_DOWN, STOPPED = 1, 2
DAY = 24 * 3600
STATIC = Path(__file__).resolve().parent / "static"
TYPES = {".css": "text/css; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".svg": "image/svg+xml"}
ID = r"[0-9a-f]{24}"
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
    return "".join(c for c in value[:most] if c in "\n\t" or (ord(c) >= 32 and not 0xD800 <= ord(c) <= 0xDFFF))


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
        _mine.db.execute("PRAGMA foreign_keys=ON")
        # What someone stopped sharing is wiped, not only forgotten. That is why there is no write-ahead log: it would keep
        # the old words in a file of its own.
        _mine.db.execute("PRAGMA secure_delete=ON")
        _mine.path = DB
    return _mine.db


def prepare():
    # Before the first table, or it does nothing.
    db().execute("PRAGMA auto_vacuum=FULL")
    db().execute("PRAGMA journal_mode=DELETE")
    db().executescript(
        """
        CREATE TABLE IF NOT EXISTS boards(
            id TEXT PRIMARY KEY, key TEXT NOT NULL, json TEXT NOT NULL, name TEXT NOT NULL,
            cards INTEGER NOT NULL, version INTEGER NOT NULL, words INTEGER NOT NULL, bytes INTEGER NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL, removed INTEGER NOT NULL DEFAULT 0);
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
    """Its name, how many cards it shows, its version and when it changed."""
    row = db().execute("SELECT removed, name, cards, version, updated FROM boards WHERE id=?", (board,)).fetchone()
    if row is None or row[0] == STOPPED:
        raise Refused(404, "There is no such board. Its owner may have stopped sharing it")
    if row[0]:
        raise Refused(410, "This board was taken down")
    return row[1:]


def owned(board, key):
    """Whether there is such a board. Refuses a key that is not its own."""
    row = db().execute("SELECT key FROM boards WHERE id=?", (board,)).fetchone()
    if row and not hmac.compare_digest(row[0], hashed(key)):
        raise Refused(401, "This is not the key of that board")
    return row is not None


def used():
    """The bytes that are really here. What a board only says it will send does not count."""
    words = db().execute("SELECT COALESCE(SUM(words), 0) FROM boards").fetchone()[0]
    return words + db().execute("SELECT COALESCE(SUM(bytes), 0) FROM pictures WHERE data IS NOT NULL").fetchone()[0]


def put(board, sent, new_key=None):
    """Shows `sent` as `board`, which is made when there is a `new_key`. Answers which pictures it still needs."""
    kept, sizes = clean(sent)
    body = json.dumps(kept, ensure_ascii=False, separators=(",", ":"))
    words = len(body.encode())
    size = words + sum(sizes.values())
    if size > BOARD_BYTES:
        raise Refused(413, "This board is too large to share", bytes=size, limit=BOARD_BYTES)
    if new_key and used() >= TOTAL_BYTES:
        raise Refused(507, "The server has no room for new boards right now")
    now = int(time.time())
    cards = sum(len(c["cards"]) for c in kept["columns"])
    with change() as d:
        if new_key:
            d.execute("INSERT OR IGNORE INTO boards VALUES(?,?,'{}','',0,0,0,0,?,?,0)", (board, hashed(new_key), now, now))
        was = d.execute("SELECT removed, key FROM boards WHERE id=?", (board,)).fetchone()
        if was is None or was[0] == STOPPED:
            raise Refused(404, "There is no such board")
        if new_key and was[1] != hashed(new_key):
            raise Refused(401, "This is not the key of that board")
        if was[0]:
            raise Refused(410, "This board was taken down")
        d.execute(
            "UPDATE boards SET json=?, name=?, cards=?, version=version+1, words=?, bytes=?, updated=? WHERE id=?",
            (body, kept["name"], cards, words, size, now, board),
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


def awaited(board, sha):
    """How long the picture is that `board` waits for, and whether it is here already."""
    row = db().execute("SELECT bytes, data IS NOT NULL FROM pictures WHERE board=? AND sha=?", (board, sha)).fetchone()
    if row is None:
        # Not a 404, which says that the board is gone: Kiln sends the board again.
        raise Refused(409, "No card of this board shows that picture any more")
    return row


def put_picture(board, sha, data):
    if hashlib.sha256(data).hexdigest() != sha or not data.startswith(b"\xff\xd8\xff"):
        raise Refused(400, "This is not that picture")
    if used() + len(data) > TOTAL_BYTES:
        raise Refused(507, "The server has no room for more pictures right now")
    with change() as d:
        # The board may have changed while the picture came in.
        if d.execute("UPDATE pictures SET data=? WHERE board=? AND sha=? AND data IS NULL", (data, board, sha)).rowcount:
            # The pages that are open fetch it again.
            d.execute("UPDATE boards SET version=version+1 WHERE id=?", (board,))
    return {"ok": True}


def empty(board, why):
    """Wipes a board. One that was taken down stays that, whatever its owner does after."""
    with change() as d:
        d.execute("DELETE FROM pictures WHERE board=?", (board,))
        d.execute("DELETE FROM reports WHERE board=?", (board,))
        return d.execute(
            "UPDATE boards SET json='{}', name='', cards=0, words=0, bytes=0,"
            " removed=CASE removed WHEN ? THEN removed ELSE ? END WHERE id=?",
            (TAKEN_DOWN, why, board),
        ).rowcount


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
# How many boards are read at once.
PARSING = threading.Semaphore(READING)


class Uploads:
    """The pictures that are coming in: one at a time for a board, a few for a visitor, and not too many together."""

    def __init__(self):
        self.lock, self.boards = threading.Lock(), {}

    @contextlib.contextmanager
    def one(self, board, who):
        with self.lock:
            theirs = list(self.boards.values()).count(who)
            if board in self.boards or theirs >= UPLOADS_EACH or len(self.boards) >= UPLOADS:
                raise Refused(503, "The server is busy. Try again later")
            self.boards[board] = who
        try:
            yield
        finally:
            with self.lock:
                self.boards.pop(board, None)


COMING = Uploads()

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
    name, count, *_ = find(board)
    about = f"{count} card{'' if count == 1 else 's'} on a board made with Kiln"
    return page(
        name,
        f"""<header><h1 id="name">{html.escape(name)}</h1><p id="updated"></p></header>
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

    def who(self, prefix=56):
        """The visitor, for the limits. An IPv6 user can have a whole /56 of addresses, which count as one. A company or a
        rented server can have a /48."""
        named = self.headers.get(VISITOR_HEADER) if VISITOR_HEADER else self.headers.get("X-Forwarded-For", "").split(",")[-1]
        try:
            at = ipaddress.ip_address((named or self.client_address[0]).strip())
        except ValueError:
            return "unknown"
        return str(ipaddress.ip_network((at, prefix), strict=False)) if at.version == 6 else str(at)

    def declared(self):
        """How long the body is that came with this request, None when that is not clear."""
        lengths = self.headers.get_all("Content-Length", [])
        if self.headers.get("Transfer-Encoding") or len(lengths) > 1:
            return None
        return int(lengths[0]) if lengths and re.fullmatch(r"\d{1,12}", lengths[0].strip(), re.ASCII) else None if lengths else 0

    def body(self, most):
        length = self.declared()
        if length is None:
            raise Refused(411, "Say how long it is")
        if length > most:
            raise Refused(413, "This is too large", bytes=length, limit=most)
        # In parts: the time limit of the connection is for each part, this one for all of them.
        until, parts, left = time.monotonic() + ARRIVES, [], length
        while left:
            part = self.rfile.read1(min(left, 65536))
            if not part:
                raise Refused(400, "It broke off")
            if time.monotonic() > until:
                raise Refused(408, "It took too long")
            left -= len(part)
            parts.append(part)
        self.taken = True
        return b"".join(parts)

    def board_body(self):
        data = self.body(TEXT_BYTES)
        if not PARSING.acquire(timeout=10):
            raise Refused(503, "The server is busy. Try again later")
        try:
            return json.loads(data)
        except (ValueError, RecursionError):
            raise Refused(400, "This is not JSON") from None
        finally:
            PARSING.release()

    def key(self):
        kind, _, key = self.headers.get("Authorization", "").partition(" ")
        return key.strip() if kind == "Bearer" else ""

    def answer(self, status, data, kind="application/json; charset=utf-8", more=()):
        if not isinstance(data, bytes):
            data = (data if isinstance(data, str) else json.dumps(data)).encode()
        self.leave_nothing()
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

    def leave_nothing(self):
        """A body that was not read would be taken for the next request, which can be someone else's."""
        if not self.taken and self.declared() != 0:
            self.close_connection = True

    def html(self, text, status=200):
        self.answer(status, text, "text/html; charset=utf-8")

    def tagged(self, tag, data, kind):
        """Answers "the same as you have" when it is."""
        tag = f'"{tag}"'
        if tag in self.headers.get("If-None-Match", ""):
            self.leave_nothing()
            self.send_response(304)
            self.send_header("ETag", tag)
            self.send_header("Cache-Control", "private, no-cache")
            if self.close_connection:
                self.send_header("Connection", "close")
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

    def put_board(self, board):
        """Kiln picks the name and the key of a new board, and writes them down before it asks for it: a page whose answer
        got lost can still be taken down."""
        key = self.key()
        there = owned(board, key)
        if there:
            OFTEN.check("change", board, CHANGES_A_MINUTE, 60)
        else:
            if len(key) < 32 or self.command == "PUT":
                raise Refused(404, "There is no such board")
            # Before the reading, which costs the most.
            OFTEN.check("try", self.who(), 3 * NEW_A_DAY, DAY)
        sent = self.board_body()
        if not there:
            clean(sent)
            OFTEN.check("new", self.who(), NEW_A_DAY, DAY)
            OFTEN.check("new nearby", self.who(48), 3 * NEW_A_DAY, DAY)
            OFTEN.check("new", "everyone", ALL_NEW_A_DAY, DAY)
        self.answer(200 if there else 201, put(board, sent, None if there else key))

    def picture(self, board, sha):
        if not owned(board, self.key()):
            raise Refused(404, "There is no such board")
        OFTEN.check("picture", board, PICTURES_A_MINUTE, 60)
        length, here = awaited(board, sha)
        if self.declared() != length:
            raise Refused(400, "This is not that picture")
        with COMING.one(board, self.who()):
            data = self.body(length)
            self.answer(200, {"ok": True} if here else put_picture(board, sha, data))

    def stop(self, board):
        if not owned(board, self.key()):
            raise Refused(404, "There is no such board")
        empty(board, STOPPED)
        self.answer(200, {"ok": True})

    # Visitors

    def show(self, board):
        self.html(board_page(board))

    def data(self, board):
        *_, version, updated = find(board)

        def said():
            row = db().execute("SELECT json FROM boards WHERE id=?", (board,)).fetchone()
            there = db().execute("SELECT sha FROM pictures WHERE board=? AND data IS NOT NULL", (board,)).fetchall()
            more = json.dumps({"updated": updated, "there": [r[0] for r in there]})
            # Joined as text: reading the whole board at each visit would cost much more.
            return (row[0] if row else "{}")[:-1].rstrip() + ("," if row and row[0] != "{}" else "") + more[1:]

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
    ("POST", rf"/api/boards/({ID})", Handler.put_board),
    ("PUT", rf"/api/boards/({ID})", Handler.put_board),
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

    def __init__(self, *args):
        super().__init__(*args)
        self.room = threading.Semaphore(CONNECTIONS)

    def process_request(self, request, address):
        # Past this many, the web server in front answers that it is busy.
        if self.room.acquire(blocking=False):
            super().process_request(request, address)
        else:
            self.shutdown_request(request)

    def process_request_thread(self, request, address):
        try:
            super().process_request_thread(request, address)
        finally:
            self.room.release()


def day(at):
    return time.strftime("%Y-%m-%d %H:%M", time.gmtime(at))


def main(args):
    prepare()
    match args:
        case []:
            print(f"boards on {HOST}:{PORT}, shown at {URL}, {BOARD_BYTES / MB:g} MB each", flush=True)
            Server((HOST, PORT), Handler).serve_forever()
        case ["list"]:
            for board, size, updated, removed, name in db().execute(
                "SELECT id, bytes, updated, removed, name FROM boards WHERE removed<>? ORDER BY bytes DESC", (STOPPED,)
            ):
                name = "(taken down)" if removed else name
                print(f"{URL}/b/{board}  {size / MB:6.2f} MB  {day(updated)}  {name}")
        case ["reports"]:
            for board, at, why in db().execute("SELECT board, at, why FROM reports ORDER BY at"):
                print(f"{day(at)}  {URL}/b/{board}\n    " + why.replace("\n", "\n    "))
        case ["remove", board]:
            board = board.rstrip("/").rsplit("/", 1)[-1]
            print("Taken down" if empty(board, TAKEN_DOWN) else "There is no such board")
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
