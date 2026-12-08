#!/usr/bin/env bash
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [ "${1:-}" = "--one" ]; then
  name="$2"; slot="$SLOT"
  home="$ROOT/target/testhome/slot$slot"; tmp="/tmp/kiln-test-$RUN_ID/slot$slot"; run="$tmp/run"
  mkdir -p "$home" "$tmp" "$run"; chmod 700 "$run"
  for s in pulse pipewire-0; do [ -e "$REAL_RUNTIME/$s" ] && ln -sfn "$REAL_RUNTIME/$s" "$run/$s"; done
  log="$LOGS/${name//:/_}.log"; start=$SECONDS
  [ -d "$ROOT/target/csdata/dotnet" ] && export KILN_CSHARP_DATA="${KILN_CSHARP_DATA:-$ROOT/target/csdata}"
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u HYPRLAND_INSTANCE_SIGNATURE \
    HOME="$home" TMPDIR="$tmp" XDG_RUNTIME_DIR="$run" KILN_AUDIO=off KILN_GODOT="$ENGINE_BIN" \
    timeout --kill-after=10 "$LIMIT" "$TEST_BIN" "$name" --exact --ignored --nocapture --test-threads=1 > "$log" 2>&1 </dev/null
  code=$?
  if [ $code -eq 0 ] && grep -q "test result: ok. 1 passed" "$log" && ! grep -qE '^(CRASH|HOSTILE CRASH|HOSTILE PANIC|HOSTILE SILENT bad[0-9]_[^m]|OVERFLOW|SMALL [a-z]|TINY [a-z]|CLASH [a-z])' "$log"; then word=pass
  elif [ $code -eq 124 ] || [ $code -eq 137 ]; then word=TIMEOUT
  else word=FAIL; fi
  printf '%-8s %4ss  %s\n' "$word" "$((SECONDS - start))" "$name" | tee -a "$RESULTS"
  exit 0
fi

mode="${1:-auto}"
case "$mode" in auto|quick|full) ;; *) echo "usage: tools/test.sh [auto|quick|full]"; exit 2 ;; esac
if [ "$mode" = auto ]; then
  if git status --porcelain | grep -qE ' (src/modules/forge|tests/unit/modules/forge|godot/)'; then mode=full; else mode=quick; fi
fi

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
source "$CARGO_HOME/env" 2>/dev/null || true
export LOGS="$ROOT/target/test-logs" RUN_ID=$$ REAL_RUNTIME="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
export ENGINE_BIN="${KILN_GODOT:-$ROOT/../godot-src/bin/godot.linuxbsd.editor.x86_64}"
export RESULTS="$LOGS/results.txt"
rm -rf "$LOGS"; mkdir -p "$LOGS"
began=$SECONDS

echo "building tests"
if ! cargo test --profile quick --lib --no-run > "$LOGS/build.log" 2>&1; then grep -A12 '^error' "$LOGS/build.log"; exit 1; fi
export TEST_BIN="$ROOT/$(grep -oE 'target/quick/deps/kiln_rs-[a-f0-9]+' "$LOGS/build.log" | tail -1)"
echo "built in $((SECONDS - began))s"

echo "unit tests"
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS KILN_AUDIO=off timeout 300 "$TEST_BIN" --test-threads=4 > "$LOGS/unit.log" 2>&1
unit=$?
grep -E '^test result' "$LOGS/unit.log"
[ $unit -eq 0 ] || grep -E 'FAILED$|panicked at' "$LOGS/unit.log" | head -20

window=(
  app::shell::dogfood::nothing_follows_you_into_another_project
  app::shell::dogfood::reopening_and_recovering_stay_inside_the_project
  app::shell::dogfood::projects_keep_their_own_files_and_tabs
  app::shell::audit::opening_a_second_file_keeps_its_own_pictures
  app::shell::audit::project_round_trip
  app::shell::audit::every_example_opens_with_its_work
  app::shell::audit::undo_gives_back_exactly_what_it_took
  app::shell::audit::the_top_bar_undo_works_in_each_module
  app::shell::audit::every_module_with_undo_buttons_answers_them
  modules::audio::tabs::studio::tests::takes_clips_deletes_and_the_script_can_be_undone
  modules::texture::tabs::patterns::tests::generate_settings_can_be_undone
  app::shell::audit::small_click_targets
  app::shell::audit::text_inside_open_menus_and_popups_never_overlaps
  app::shell::audit::lists_that_shrink_to_nothing_never_crash
  app::shell::audit::dragging_around_in_cut_paint_model_and_rig_never_crashes
  modules::git::tabs::projects::buttons::every_projects_button_can_be_clicked_without_a_crash
  app::shell::audit::top_bar_and_text_size_hold_on_every_screen
  app::shell::audit::hostile_files
  app::shell::audit::command_search_opens_in_any_window_size
  app::shell::audit::monkey
  modules::panel_check::panel_overflow
)
listed="$("$TEST_BIN" --ignored --list 2>/dev/null | sed -n 's/: test$//p')"
for name in "${window[@]}"; do grep -qxF "$name" <<< "$listed" || { echo "missing test: $name"; exit 1; }; done

echo "window checks"
printf '%s\n' "${window[@]}" | LIMIT=300 xargs -P "${KILN_TEST_JOBS:-4}" --process-slot-var=SLOT -I{} "$0" --one {}

if [ "$mode" = full ]; then
  [ -x "$ENGINE_BIN" ] || { echo "no engine at $ENGINE_BIN"; exit 1; }
  echo "engine tests"
  grep 'e2e_' <<< "$listed" | LIMIT=300 xargs -P "${KILN_TEST_JOBS:-4}" --process-slot-var=SLOT -I{} "$0" --one {}
fi

bad="$(grep -E '^(FAIL|TIMEOUT)' "$RESULTS" | awk '{print $3}')"
still=()
flaky=()
if [ -n "$bad" ]; then
  echo "retrying failures one at a time"
  for name in $bad; do
    SLOT=retry LIMIT=300 "$0" --one "$name" > /dev/null
    if tail -1 "$RESULTS" | grep -q '^pass'; then flaky+=("$name"); else still+=("$name"); fi
  done
fi

rm -rf "/tmp/kiln-test-$RUN_ID"
echo
echo "finished $mode run in $((SECONDS - began))s"
[ ${#flaky[@]} -gt 0 ] && printf 'passed only on retry: %s\n' "${flaky[@]}"
[ ${#still[@]} -gt 0 ] && printf 'FAILED: %s\n' "${still[@]}"
[ $unit -ne 0 ] && echo "FAILED: unit tests (exit $unit, 124 means they ran out of time; see $LOGS/unit.log)"
[ $unit -eq 0 ] && [ ${#still[@]} -eq 0 ] && { echo "all passed"; exit 0; }
exit 1
