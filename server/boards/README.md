# Kiln's public boards

The server behind Board's "Share publicly": it keeps the public copy of each shared board and shows it as a page that
anyone can open or put in their own site. Kiln decides what is in that copy (`src/modules/board/tabs/board/share.rs`).
Python's standard library and SQLite, nothing to install.

## Set it up

1. DNS: point `boards.fractalstella.com` at the machine.
2. `./deploy.sh user@host [folder there] [ssh key]` (Docker is needed there; the default folder is
   `/data/services/kiln-boards`).
3. Caddy: add this to `/etc/caddy/Caddyfile`, then `sudo systemctl reload caddy`.

```
boards.fractalstella.com {
	reverse_proxy 127.0.0.1:8788
}
```

Another address: change `BOARDS_URL` here and `SERVER` in `src/platform/shared_boards.rs`.

## Settings

In `.env` beside `compose.yaml` on the server, then `docker compose up -d`.

| Name | Usual | What |
| --- | --- | --- |
| `BOARDS_BOARD_MB` | 5 | the most one board may hold, text and pictures together. Kiln hears it from the server: no new Kiln is needed |
| `BOARDS_TOTAL_GB` | 10 | the most all boards may hold. Past it no new board is taken |
| `BOARDS_NEW_A_DAY` | 20 | new boards a day from one address |
| `BOARDS_REPORTS_A_DAY` | 10 | reports a day from one address |
| `BOARDS_CONTACT` | none | how to reach you, shown on the About page |
| `BOARDS_REPORT_WEBHOOK` | none | a Discord webhook that hears of each report |

## Look after it

In the folder on the server:

```bash
docker compose exec boards python boards.py reports       # what visitors reported
docker compose exec boards python boards.py list          # every board, largest first
docker compose exec boards python boards.py remove <link> # take one down for good
```

A board that was taken down cannot be updated any more, and Kiln tells its owner. Everything is in `data/boards.db`.

## How it works

- `POST /api/boards` takes a board and answers its id, link and key. The key is shown once and only its hash is kept.
  `PUT` with the key replaces the board and answers which pictures are missing; each is sent on its own, named by its
  SHA-256. `DELETE` wipes it.
- What Kiln sends is checked again: unknown fields are dropped, pictures must be JPEG, and nothing on a page can run.
- Addresses of visitors are only counted in memory, for the limits above.

Tests: `python3 tests/server/test_boards.py`.
