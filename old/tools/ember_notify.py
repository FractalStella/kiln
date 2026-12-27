#!/usr/bin/env python3
"""Tells Ember (the Discord bot, repo FractalStella/ember-bot) about a new Kiln build, through her HTTPS control API.
Used by the beta and stable workflows after a build is live; never fails the release (it only warns).
  ember_notify.py announce beta|stable VERSION
      asks Ember to post the new build now (POST /builds/announce). Without that endpoint she still finds a beta within
      5 minutes by reading channels.json.
  ember_notify.py cards VERSION FILE
      comments "Shipped in Kiln VERSION" on every QA card named in FILE (QA-0012 and so on, anywhere in the text).
Needs EMBER_TOKEN (or EMBER_API_TOKEN); EMBER_URL overrides https://files.fractalstella.com/ember."""
import json, os, re, sys, urllib.error, urllib.request

URL = os.environ.get("EMBER_URL", "https://files.fractalstella.com/ember").rstrip("/")


def token():
    value = os.environ.get("EMBER_TOKEN") or os.environ.get("EMBER_API_TOKEN")
    if not value:
        print("::warning::No EMBER_TOKEN: Ember was not told (she still finds betas in channels.json).")
    return value


def post(key, path, body):
    request = urllib.request.Request(
        URL + path,
        data=json.dumps(body).encode(),
        method="POST",
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json", "User-Agent": "kiln-ci"},
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status
    except urllib.error.HTTPError as exc:
        return exc.code
    except OSError as exc:
        print(f"::warning::Ember is unreachable ({exc}).")
        return None


def announce(channel, version):
    key = token()
    if not key:
        return
    status = post(key, "/builds/announce", {"channel": channel, "version": version})
    if status == 404:
        print("Ember has no announce endpoint yet: she posts betas within 5 minutes from channels.json.")
    elif status and status < 300:
        print(f"Ember announced Kiln {version}.")
    elif status:
        print(f"::warning::Ember refused the announcement (HTTP {status}).")


def cards(version, path):
    with open(path) as f:
        numbers = sorted({int(n) for n in re.findall(r"\bQA-(\d{1,6})\b", f.read())})
    key = token() if numbers else None
    if numbers and not key:
        return
    for n in numbers:
        status = post(key, f"/card/{n}/comment", {"text": f"Shipped in Kiln {version}"})
        if status and status < 300:
            print(f"QA-{n:04d}: commented")
        elif status:
            print(f"::warning::QA-{n:04d}: Ember answered HTTP {status}")
    if not numbers:
        print("No QA cards in this build.")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["announce"] and len(a) == 3 and a[1] in ("beta", "stable"):
        announce(a[1], a[2])
    elif a[:1] == ["cards"] and len(a) == 3:
        cards(a[1], a[2])
    else:
        raise SystemExit(__doc__)
