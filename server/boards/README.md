# Kiln's public boards

The server behind Board's "Share publicly": it keeps the public copy of each shared board and shows it as a page that
anyone can open or put in their own site. Kiln decides what is in that copy (`src/modules/board/tabs/board/share.rs`).
Python's standard library and SQLite, nothing to install.

## Set it up

1. DNS: point `boards.fractalstella.com` at the machine, with the Cloudflare proxy on.
2. `./deploy.sh user@host [folder there] [ssh key]` (Docker is needed there; the default folder is
   `/data/services/kiln-boards`).
3. Caddy: add this to `/etc/caddy/Caddyfile`, then `sudo systemctl reload caddy`.

```
boards.fractalstella.com {
	# Only Cloudflare (https://www.cloudflare.com/ips/): it names the visitor, which the limits by address rely on.
	@direct not remote_ip 173.245.48.0/20 103.21.244.0/22 103.22.200.0/22 103.31.4.0/22 141.101.64.0/18 108.162.192.0/18 190.93.240.0/20 188.114.96.0/20 197.234.240.0/22 198.41.128.0/17 162.158.0.0/15 104.16.0.0/13 104.24.0.0/14 172.64.0.0/13 131.0.72.0/22 2400:cb00::/32 2606:4700::/32 2803:f800::/32 2405:b500::/32 2405:8100::/32 2a06:98c0::/29 2c0f:f248::/32
	abort @direct
	reverse_proxy 127.0.0.1:8788
}
```

Without Cloudflare: leave out the two `@direct` lines, and set `BOARDS_VISITOR_HEADER` to nothing in `compose.yaml`.

Another address: change `BOARDS_URL` here and `SERVER` in `src/platform/shared_boards.rs`.

## Settings

In `.env` beside `compose.yaml` on the server, then `docker compose up -d`.

| Name | Usual | What |
| --- | --- | --- |
| `BOARDS_BOARD_MB` | 5 | the most one board may hold, text (1 MB at most) and pictures together. Kiln hears it from the server: no new Kiln is needed |
| `BOARDS_TOTAL_GB` | 10 | the most all boards may hold. Past it no new board or picture is taken; the words of the boards there keep updating |
| `BOARDS_NEW_A_DAY` | 20 | new boards a day from one address |
| `BOARDS_ALL_NEW_A_DAY` | 1000 | new boards a day from everyone together |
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

- `POST /api/boards/<id>` makes a board under an id and key that Kiln picked; only a hash of the key is kept.
  `PUT` with the key replaces the board. Both answer which pictures are missing; each is sent on its own, named by its
  SHA-256. `DELETE` wipes it; the empty row stays, so nobody can take that link over.
- What Kiln sends is checked again: unknown fields are dropped, pictures must be JPEG, and nothing on a page can run.
- Addresses of visitors are only counted in memory, for the limits above.

Tests: `python3 tests/server/test_boards.py`.
