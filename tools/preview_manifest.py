#!/usr/bin/env python3
"""channels.json for Kiln's test builds (tools/release_preview.sh uses it; src/platform/update.rs and the site read it).
  preview_manifest.py check OLD VERSION
      fails unless VERSION is newer than every build in OLD.
  preview_manifest.py next BASE OLD [TAG...]
      prints BASE-beta.N for the next beta of BASE (X.Y.Z): N is one more than any BASE beta in OLD or among the TAGs.
  preview_manifest.py base FLOOR OLD BUMP [TAG...]
      prints the X.Y.Z the next beta is a test build of. Betas of a version not released yet keep it (only N counts up)
      unless BUMP needs more than it already holds over the stable before it; once that version is released, the next
      one is the newest stable bumped by BUMP (breaking: the middle number while Kiln is 0.x, the first from 1.0 on;
      patch, minor or major as named). FLOOR (Cargo.toml's version) wins when higher, or when there is no build yet.
  preview_manifest.py previous OLD
      prints "REF exact" for the commit the newest build in OLD came from (its "commit", else its tag), or "TAG guess"
      for the newest alpha or beta tag when that build is not known here, or nothing when there is no test build at all.
  preview_manifest.py engine_base OLD
      prints the commit of the newest build in OLD that shipped the Linux engine (nothing when none did or its commit is
      unknown here): the point godot/patches must be compared with, because a build without an engine says nothing about them.
  preview_manifest.py asset OLD NAME
      prints "URL SHA256" of NAME in the newest build of OLD that has it, or nothing.
  preview_manifest.py add OLD NEW VERSION CHANNEL NOTES SITE FOLDER KEEP FILE...
      writes NEW: OLD with VERSION first (url, sha256 and size of each FILE in FOLDER, and the commit at HEAD), the newest
      KEEP builds only; prints the versions it dropped, one per line, so their folders can be removed."""
import datetime, hashlib, json, os, re, subprocess, sys


def key(v):
    m = re.fullmatch(r"v?(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta)\.(\d+))?", v.strip())
    if not m:
        raise SystemExit(f"not a version: {v}")
    rank = {"alpha": 0, "beta": 1, None: 2}[m.group(4)]
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)), rank, int(m.group(5) or 0))


def load(path):
    with open(path) as f:
        data = json.load(f)
    data.setdefault("builds", [])
    return data


def check(old, version):
    builds = load(old)["builds"]
    newest = max((b["version"] for b in builds), key=key, default=None)
    if newest and key(version) <= key(newest):
        raise SystemExit(f"{version} is not newer than {newest}, the newest test build on the site.")


def next_beta(base, old, tags):
    if not re.fullmatch(r"\d+\.\d+\.\d+", base):
        raise SystemExit(f"not a stable version: {base}")
    seen = [b["version"] for b in load(old)["builds"]] + list(tags)
    numbers = [int(m.group(1)) for v in seen if (m := re.fullmatch(rf"v?{re.escape(base)}-beta\.(\d+)", v.strip()))]
    print(f"{base}-beta.{max(numbers, default=0) + 1}")


def kind(version, how):
    if how == "breaking":
        return "minor" if key(version)[0] == 0 else "major"
    if how not in ("patch", "minor", "major"):
        raise SystemExit(f"not a bump: {how}")
    return how


def bump(version, how):
    major, minor, patch = key(version)[:3]
    how = kind(version, how)
    if how == "major":
        return f"{major + 1}.0.0"
    if how == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def holds(version, how):
    _, minor, patch = key(version)[:3]
    how = kind(version, how)
    return how == "patch" or patch == 0 and (how == "minor" or minor == 0)


def base(floor, old, how, tags):
    shaped = re.compile(r"v?\d+\.\d+\.\d+(-(alpha|beta)\.\d+)?")
    seen = [b["version"] for b in load(old)["builds"]] + [t for t in tags if shaped.fullmatch(t.strip())]
    newest = max(seen, key=key, default=None)
    stable = max((v for v in seen if key(v)[3] == 2), key=key, default=None)
    if not newest:
        found = floor
    elif newest == stable:
        found = bump(stable, how)
    else:
        coming = ".".join(map(str, key(newest)[:3]))
        found = coming if holds(coming, how) else bump(coming, how)
    print(max(found, floor, key=key).lstrip("v"))


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True).stdout.strip()


def previous(old):
    builds = load(old)["builds"]
    newest = max(builds, key=lambda b: key(b["version"]), default=None)
    if newest:
        for ref in (newest.get("commit", ""), f"v{newest['version'].lstrip('v')}"):
            if ref and git("rev-parse", "-q", "--verify", f"{ref}^{{commit}}"):
                print(ref, "exact")
                return
    tag = git("for-each-ref", "--count=1", "--sort=-creatordate", "--format=%(refname:short)",
              "refs/tags/v*-alpha.*", "refs/tags/v*-beta.*")
    if tag:
        print(tag, "guess")


def engine_base(old):
    builds = sorted(load(old)["builds"], key=lambda b: key(b["version"]), reverse=True)
    for b in builds:
        if "kiln-engine-linux-x86_64.tar.gz" in b.get("files", {}):
            ref = b.get("commit", "")
            if ref and git("rev-parse", "-q", "--verify", f"{ref}^{{commit}}"):
                print(ref)
            return


def asset(old, name):
    builds = sorted(load(old)["builds"], key=lambda b: key(b["version"]), reverse=True)
    found = next((b["files"][name] for b in builds if name in b.get("files", {})), None)
    if found:
        print(found["url"], found["sha256"])


def add(old, new, version, channel, notes, site, folder, keep, files):
    data = load(old)
    entry = {
        "version": version,
        "channel": channel,
        "date": datetime.date.today().isoformat(),
        "notes": notes,
        "commit": git("rev-parse", "HEAD"),
        "files": {},
    }
    for name in files:
        path = os.path.join(folder, name)
        with open(path, "rb") as f:
            digest = hashlib.sha256(f.read()).hexdigest()
        entry["files"][name] = {"url": f"{site.rstrip('/')}/{version}/{name}", "sha256": digest, "size": os.path.getsize(path)}
    builds = [b for b in data["builds"] if b.get("version") != version] + [entry]
    builds.sort(key=lambda b: key(b["version"]), reverse=True)
    data["builds"], dropped = builds[:keep], builds[keep:]
    with open(new, "w") as f:
        json.dump(data, f, indent=1)
        f.write("\n")
    for b in dropped:
        print(b["version"])


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["check"] and len(a) == 3:
        check(a[1], a[2])
    elif a[:1] == ["next"] and len(a) >= 3:
        next_beta(a[1], a[2], a[3:])
    elif a[:1] == ["base"] and len(a) >= 4:
        base(a[1], a[2], a[3], a[4:])
    elif a[:1] == ["previous"] and len(a) == 2:
        previous(a[1])
    elif a[:1] == ["engine_base"] and len(a) == 2:
        engine_base(a[1])
    elif a[:1] == ["asset"] and len(a) == 3:
        asset(a[1], a[2])
    elif a[:1] == ["add"] and len(a) >= 10:
        add(a[1], a[2], a[3], a[4], a[5], a[6], a[7], int(a[8]), a[9:])
    else:
        raise SystemExit(__doc__)
