# Releasing

Betas are built by GitHub Actions on request; stable releases still come from `tools/release.sh` on Bliss until the
stable workflow lands (docs/status/tasks.md).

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

1. **Prepare**: version = `Cargo.toml`'s version + `-beta.N`, N one more than any beta of it on the site or in the tags. It
   stops when that stable version already has its tag (bump `Cargo.toml` on release first). Notes = the `notes` input,
   required for a real beta because Kiln's update window shows them: plain lines about what testers will see, no card
   numbers. The previous beta is the commit `channels.json` records for the newest build (else its tag); engines are
   rebuilt when `godot/patches` changed since then (`engine` overrides it).
2. **In parallel**: Linux build, Windows cross build with llvm-mingw (as on Bliss), the Windows engine when needed, and
   for the tests on every beta: the Linux engine with a Linux debug export template, and the Linux C# engine
   (`KILN_CSHARP_TESTS=yes tools/build_csharp.sh`), in .github/workflows/engine_tests.yml, which tests.yml shares. These are built once per change of godot/patches or their build scripts and kept in GitHub's cache (nothing builds them on its own: after the engine patches change, run the `engine tests` workflow by hand on `release` with group `none` to build and cache them once; every branch then reads release's cache. A beta or test run on a cache miss builds them itself); otherwise the steps are skipped. Engines built on Bliss need a newer glibc than GitHub's machines,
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

A **dry run** (the `dry_run` input; no workflow runs on its own, on pull requests or on merges) does steps 1 and 2 only. A failure anywhere
before step 3 publishes nothing. Times on GitHub's 4-core machines: about two hours when the engine patches changed (the
engines build from scratch), about 45 minutes (the Kiln builds and the tests) when the built engines are cached (estimates until measured; the scons caches
add up to about 10 GB, GitHub's limit per repository, so one may push another out).

Fallback on Bliss: `tools/release.sh X.Y.Z-beta.N` (tools/release_preview.sh), same deploy script.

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

Rules beta.yml keeps: deploy only on Run workflow from `release` (never `pull_request_target`), every job has
`contents: read` except the deploy job (`contents: write`, for the tag), actions are pinned by commit, inputs reach
scripts through environment variables only.
