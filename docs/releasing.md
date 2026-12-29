# Releasing

Betas are built by GitHub Actions on request; a stable release is built when `release` is merged into `main`
(.github/workflows/stable.yml). `tools/release.sh` on Bliss stays the fallback, and still builds the Android
export templates and the C# packs.

## A beta

Only when the owner or a collaborator asks ("Build", "deploy a new beta version"). Never on a merge. Everything must be
in `release` first.

- **By hand**: GitHub, Actions, beta, Run workflow, Use workflow from `release`.
- **From a Claude session** (cloud or local, with `gh`):
  ```bash
  gh api -X POST repos/FractalStella/kiln/actions/workflows/beta.yml/dispatches -f ref=release \
    -f 'inputs[notes]=- Paint: soft brushes fill to the edge'
  # notes is required; the rest is optional: engine auto|always|never, linux_only, dry_run
  gh api -X POST repos/FractalStella/kiln/actions/workflows/beta.yml/dispatches -f ref=release \
    -f 'inputs[engine]=always' -f 'inputs[linux_only]=false' -f "inputs[notes]=$(printf -- '- One\n- Two')"
  # follow it
  gh api 'repos/FractalStella/kiln/actions/workflows/beta.yml/runs?per_page=1' --jq '.workflow_runs[0] | {status, conclusion, html_url}'
  ```

What it does (.github/workflows/beta.yml):

1. **Prepare**: version = the newest build or tag, bumped (see Versions below), + `-beta.N`, N one more than any beta of
   that version on the site or in the tags. It stops when that stable version already has its tag. Notes = the `notes` input,
   required for a real beta because Kiln's update window shows them: plain lines about what testers will see, no card
   numbers. The previous beta is the commit `channels.json` records for the newest build (else its tag); engines are
   rebuilt when `godot/patches` changed since then (`engine` overrides it).
2. **In parallel**: Linux build, Windows cross build with llvm-mingw (as on Bliss), when needed the Windows engine and the export templates (Linux, Windows, slim 2D and web; `export-templates`), and
   for the tests on every beta: the Linux engine with a Linux debug export template, and the Linux C# engine
   (`KILN_CSHARP_TESTS=yes tools/build_csharp.sh`), in .github/workflows/engine_tests.yml, which tests.yml shares. These are built once per change of godot/patches or their build scripts and kept in GitHub's cache (nothing builds them on its own: after the engine patches change, run the `engine tests` workflow by hand on `release` with group `none` to build and cache them once; every branch then reads release's cache, because `release` is the repository's default branch (a run reads only its own branch's caches and the default branch's). Only `release` and `main` save caches, so a branch that changes the engine builds it on every test run. A beta or test run on a cache miss builds them itself); otherwise the steps are skipped. Engines built on Bliss need a newer glibc than GitHub's machines,
   so the tests always use these. The beta ships a new engine only when step 1 says so. Then every test
   (`tools/test.sh all`, engine tests 2 at a time, with a PulseAudio sound server, Mesa's EGL, the template and C# set
   up by Kiln's own installer).
3. **Deploy** (environment `beta`): `tools/preview_deploy.sh` uploads to `downloads/preview/<version>/`, downloads each
   file back from the site and checks its SHA256, then replaces `channels.json` and removes builds beyond the newest 8.
   The website lists betas from `channels.json`, so it needs no rebuild.
4. **Tag** `vX.Y.Z-beta.N` on GitHub.
5. **Ember** (`tools/ember_notify.py`, never fails the run): asks her to announce it now (she also finds it within 5
   minutes in `channels.json`), and comments "Shipped in Kiln X" on every QA card named in the commits and pull request
   titles since the previous beta (skipped when the previous beta's commit is not known, so no card is told twice).

Since 2026-12-17 the beta run does not wait for the tests: `skip_tests` defaults to yes, the deploy needs only the builds (with both engines when the beta ships new ones), and the `start_tests` job starts a separate tests.yml run on `release` at the same time (it replaces a tests run already going on `release`). A file that is missing stops the deploy.

A **dry run** (the `dry_run` input; no workflow runs on its own, on pull requests or on merges) does steps 1 and 2 only. A failure anywhere
before step 3 publishes nothing. Times on GitHub's 4-core machines: about two hours when the engine patches changed (the
engines build from scratch), about 45 minutes (the Kiln builds and the tests) when the built engines are cached (estimates until measured; the scons caches
add up to about 10 GB, GitHub's limit per repository, so one may push another out).

Fallback on Bliss: `tools/release.sh X.Y.Z-beta.N` (tools/release_preview.sh), same deploy script.

## A stable release

Only when the owner says so: merge `release` into `main` (owner, 2026-12-12). Before that, write the release notes at
the top of `CHANGES.md` on `release`: a `## X.Y.Z` section, the version the betas were test builds of, with plain lines
about what people will see.

What it does (.github/workflows/stable.yml, on every push to `main`):

1. **Prepare**: version and notes = the first `## X.Y.Z` section of `CHANGES.md`. It stops when that version is not
   newer than the newest kiln-releases release, when `Cargo.toml` is already above it, or when it is already published.
   Engines ship again when `godot/patches` changed since the last stable's tag (always when that tag is missing).
2. **In parallel**: the same builds as a beta (.github/workflows/kiln_builds.yml, built with the stable version) and
   every test (engine_tests.yml).
3. **Publish**, only when every test passed (the betas' "ship even when tests fail" is not decided for stable), in
   environment `stable`, which waits for the owner's approval on the run page. Approve within 7 days: the builds are
   kept that long. First the tag `vX.Y.Z` here, then a kiln-releases release `vX.Y.Z` with the Linux and Windows
   programs, the Blender scripts, both engines when they changed, and SHA256SUMS.txt; every file's SHA256 is checked
   against GitHub's before it goes live as the latest release, which Kiln's updater reads. Then Ember: a stable post and
   "Shipped in Kiln X.Y.Z" on every QA card named since the last stable. Re-running a failed publish is safe: it reuses
   the tag and a draft, and goes on to Ember when the release is already live with the same files.

A **dry run**: Actions, stable, Run workflow (dry run is ticked), on any branch: steps 1 and 2 only.
Not done by CI yet: the website's stable download page (kiln-site is still only on Bliss), and the Android export
templates and C# packs when the engine changed (upload them from Bliss).

## Versions

Kiln follows semantic versioning, with the 0.x rule until 1.0 (owner, 2026-12-12):

- **While Kiln is 0.x, the middle number means a breaking change** (projects or files an older Kiln may not read, a
  removed feature): 0.32 → 0.33.0. Everything else bumps the last number: 0.33.0 → 0.33.1.
- **From 1.0 on, standard semver**: first number for breaking changes, middle for new features, last for fixes.
- **Betas name the coming stable and only count up** (owner, 2026-12-12): X.Y.Z-beta.N is a test build of X.Y.Z. While
  X.Y.Z is not released, the next beta is X.Y.Z-beta.N+1, unless a breaking change lands and X.Y.Z is only a fix step over
  the last stable (0.32.1-beta.2 after stable 0.32.0 becomes 0.33.0-beta.1; 0.32.0-beta.6 after the 0.31 stables stays
  0.32.0, beta.7). Once X.Y.Z ships, the next beta bumps from it.
- **The pull request decides.** Mark a breaking pull request with the `breaking` label, or a line starting with
  `BREAKING:` in its description (or in a commit message). The beta workflow reads every pull request merged since the
  previous beta. The `bump` input (patch, minor, major) overrides it. `Cargo.toml`'s version is a floor: raise it by
  hand to force a version. Whether X.Y.Z shipped comes from this repository's tags and kiln-releases' newest release.
- **The project dialog**: a project saved by another breaking line (another 0.x middle number, or another first number
  from 1.0), by another beta (betas of one version can break each other), or by a newer patch opens the "comes from an
  older/newer Kiln" dialog. An older patch of the same stable line opens silently and takes the new stamp (`update::same_line`,
  src/app/shell/pinned_version.rs).
- A stable release uses the version the newest beta was a test build of: the `## X.Y.Z` section of `CHANGES.md`.

## Secrets and setup (once, by the owner)

Secrets live only in the `beta` environment, which only the `release` branch may use; pull requests, forks and other
branches never see them.

1. GitHub, Settings, Environments, New environment `beta`: Deployment branches, Selected branches, `release`.
   Secrets:
   - `SITE_SSH_KEY`: a new key made only for CI (`ssh-keygen -t ed25519 -N '' -C kiln-ci -f kiln-ci`), the private half.
   - `SITE_SSH`: the ssh user and host, as in tools/release_preview.sh (`fractal@...`).
   - `SITE_KNOWN_HOSTS`: the server's host key line, from `ssh-keyscan <the site's server>` checked against
     `~/.ssh/known_hosts` on Bliss.
   - `EMBER_TOKEN`: an Ember token named `kiln-ci`, scope write (docs/ember-cards.md, section 1).
2. On the server, the public half goes into `~fractal/.ssh/authorized_keys` limited to rsync inside the site folder (no
   shell, no other folders):
   `restrict,command="rrsync /data/www/sites/kiln" ssh-ed25519 AAAA... kiln-ci` (rrsync ships with rsync 3.2.4 and later).
3. GitHub, Settings, Actions, General: "Require approval for all external contributors" for fork pull requests.
4. Push the beta tags that exist only on Bliss, so the next notes start at the right place:
   `git push origin v0.32.0-beta.3 v0.32.0-beta.4 v0.32.0-beta.5 v0.32.0-beta.6` in `~/Projects/base/kiln-rs`.

For stable releases, once:

5. GitHub, Settings, Environments, New environment `stable`: Required reviewers, yourself; Deployment branches,
   Selected branches, `main`. Secrets:
   - `KILN_RELEASES_TOKEN`: a fine-grained token with Contents read and write on FractalStella/kiln-releases only.
   - `EMBER_TOKEN`: the same `kiln-ci` Ember token as the beta environment.
   Until it exists, a push to `main` builds and tests but cannot publish (no token).

Rules beta.yml and stable.yml keep: deploy only from `release` (beta) or `main` (stable) (never `pull_request_target`), every job has
`contents: read` except the deploy and publish jobs (`contents: write`, for the tag), actions are pinned by commit, inputs reach
scripts through environment variables only.
