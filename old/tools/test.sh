#!/usr/bin/env bash
# Runs the tests for one part of Kiln. Usage: tools/test.sh [--changed|all|engine|shared|window|<module>|<path>]
#   --changed (default): the groups touched since origin/release (docs only: nothing; shared code: all)
#   <module>: a folder of src/modules (rig, paint, ...) plus the shared engines it uses (gfx, audio, formats, lang, services)
#   engine: Forge, every e2e_* test and the tools/*_test.sh engine checks; needs the patched engine (KILN_GODOT)
#   shared: everything outside src/modules;  window: the slow whole-app checks;  all: everything
#   <path>: a file or folder under src/ or tests/unit/, e.g. src/gfx/rig2d
# KILN_TEST_PLAN=1 prints what would run and stops.
# Window and engine tests each run in their own sealed process, four at a time; logs in target/test-logs.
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
  # KILN_TEST_TEMPLATES: a folder of export templates named after its engine version (4.8.stable), as CI builds them.
  if [ -n "${KILN_TEST_TEMPLATES:-}" ]; then
    mkdir -p "$home/.local/share/godot/export_templates"
    ln -sfn "$KILN_TEST_TEMPLATES" "$home/.local/share/godot/export_templates/$(basename "$KILN_TEST_TEMPLATES")"
    export XDG_DATA_HOME="$home/.local/share"
  fi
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

modules=$(ls -d src/modules/*/ | xargs -n1 basename)
is_module() { grep -qxF "$1" <<< "$modules"; }

# The test-name prefixes of a module and of the shared engines it uses.
module_filters() {
  echo "modules::$1::"
  grep -rhoE 'crate::(gfx|audio|formats|lang|services)::(\{[^}]*\}|[a-z0-9_]+)' "src/modules/$1" \
    | sed -E 's/^crate::([a-z]+)::\{(.*)\}$/\1 \2/; s/^crate::([a-z]+)::([a-z0-9_]+)$/\1 \2/' \
    | while read -r top rest; do
        tr ',' '\n' <<< "$rest" | sed -E 's/^ *//; s/[: {].*//' | grep -E '^[a-z0-9_]+$' | grep -vx self | sed "s/^/$top::/; s/\$/::/"
      done | sort -u
}

# src/gfx/rig2d/mod.rs, src/gfx/rig2d or tests/unit/gfx/rig2d/tests.rs -> gfx::rig2d::
# forge.rs pulls its files in with #[path = "forge/<folder>/x.rs"] mod x, so their names skip <folder>.
path_filter() {
  local p="$1"; p="${p%/}"; p="${p#src/}"; p="${p#tests/unit/}"
  p="${p%.rs}"; p="${p%/mod}"; p="${p%/tests}"
  [[ "$p" =~ ^(modules/forge/tabs/forge)/[a-z0-9_]+/(.+)$ ]] && p="${BASH_REMATCH[1]}/${BASH_REMATCH[2]}"
  [ -z "$p" ] || [ "$p" = lib ] && return
  echo "${p//\//::}::"
}

# What to run: test-name filters (none: everything), names to skip, and the extra parts.
filters=(); skips=(); run_all=0; run_window=1; engine_group=0; engine_needed=0

add_target() {
  local t="${1#./}"; t="${t#"$ROOT"/}"
  set -- "$t"
  case "$1" in
    all) run_all=1 ;;
    engine) engine_group=1; engine_needed=1; mapfile -t f < <(module_filters forge); filters+=("${f[@]}") ;;
    shared) for m in $modules; do skips+=("modules::$m::"); done; filters+=("") ;;
    window) run_window=2 ;;
    src/*|tests/unit/*)
      local rel="${1#src/}"; rel="${rel#tests/unit/}"; rel="${rel%/}"
      if [[ "$rel" =~ ^modules/([a-z0-9_]+)$ ]] && is_module "${BASH_REMATCH[1]}"; then add_target "${BASH_REMATCH[1]}"; return; fi
      local f; f="$(path_filter "$1")"; if [ -z "$f" ]; then run_all=1; else filters+=("$f"); fi ;;
    *)
      if [ "$1" = forge ]; then add_target engine
      elif is_module "$1"; then mapfile -t f < <(module_filters "$1"); filters+=("${f[@]}")
      else echo "unknown group or path: $1 (groups: --changed all engine shared window, or a module: $(echo $modules))"; exit 2; fi ;;
  esac
}

# Groups touched since origin/release, committed or not.
changed_targets() {
  local base; base="$(git merge-base origin/release HEAD 2>/dev/null)" || { echo all; return; }
  { git diff --name-only "$base"; git ls-files --others --exclude-standard; } | sort -u | while read -r f; do
    case "$f" in
      docs/*|*.md|.claude/*|tools/blender/*) ;;
      godot/*|tools/*_test.sh|tests/kit_fixture/*) echo engine ;;
      tools/*) ;;
      src/modules/*/*|tests/unit/modules/*/*) m="${f#*modules/}"; m="${m%%/*}"; if is_module "$m"; then echo "$m"; else echo all; fi ;;
      *) echo all ;;
    esac
  done | sort -u
}

target="${1:---changed}"
if [ "$target" = --changed ]; then
  mapfile -t picked < <(changed_targets)
  if [ ${#picked[@]} -eq 0 ]; then echo "nothing to test: only docs and tools changed since origin/release"; exit 0; fi
  echo "changed: ${picked[*]}"
  for t in "${picked[@]}"; do add_target "$t"; done
else
  add_target "$target"
fi
if [ $run_all = 1 ]; then filters=(); skips=(); engine_group=1; run_window=2; fi
[ $run_window = 2 ] && [ $run_all = 0 ] && [ ${#filters[@]} -eq 0 ] && only_window=1 || only_window=0
if [ -n "${KILN_TEST_PLAN:-}" ]; then
  echo "filters: ${filters[*]:-(everything)}"; echo "skips: ${skips[*]:-none}"
  echo "all=$run_all engine=$engine_group window=$run_window only_window=$only_window"; exit 0
fi

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
source "$CARGO_HOME/env" 2>/dev/null || true
export LOGS="$ROOT/target/test-logs" RUN_ID=$$ REAL_RUNTIME="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
export ENGINE_BIN="${KILN_GODOT:-$ROOT/../godot-src/bin/godot.linuxbsd.editor.x86_64}"
export RESULTS="$LOGS/results.txt"
rm -rf "$LOGS"; mkdir -p "$LOGS"; touch "$RESULTS"
began=$SECONDS

echo "building tests"
if ! cargo test --profile quick --lib --no-run > "$LOGS/build.log" 2>&1; then grep -A12 '^error' "$LOGS/build.log"; exit 1; fi
# Ask cargo where the test binary is (newer cargo keeps build output outside target/quick/deps).
export TEST_BIN="$(cargo test --profile quick --lib --no-run --message-format=json 2>/dev/null \
  | grep -oE '"executable":"[^"]*kiln_rs-[a-f0-9]+(\.exe)?"' | tail -1 | cut -d'"' -f4)"
[ -x "$TEST_BIN" ] || { echo "no test binary found (cargo test --no-run --message-format=json)"; exit 1; }
echo "built in $((SECONDS - began))s"

# A test name matches when it contains one filter (as cargo does) and no skip.
matches() {
  local n="$1" ok=0 f
  if [ ${#filters[@]} -eq 0 ]; then ok=1; else for f in "${filters[@]}"; do [[ "$n" == *"$f"* ]] && { ok=1; break; }; done; fi
  for f in "${skips[@]}"; do [[ "$n" == *"$f"* ]] && return 1; done
  [ $ok = 1 ]
}

unit=0; no_match=0
if [ $only_window = 0 ]; then
  echo "unit tests"
  args=(); for f in "${filters[@]}"; do [ -n "$f" ] && args+=("$f"); done
  for f in "${skips[@]}"; do args+=(--skip "$f"); done
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS KILN_AUDIO=off timeout 600 "$TEST_BIN" "${args[@]}" --test-threads=4 > "$LOGS/unit.log" 2>&1
  unit=$?
  grep -E '^test result' "$LOGS/unit.log"
  [ $unit -eq 0 ] || grep -E 'FAILED$|panicked at' "$LOGS/unit.log" | head -20
  # A filter that matches nothing is a wrong path, not a pass.
  if [ ${#filters[@]} -gt 0 ] && grep -q '^test result: ok. 0 passed; 0 failed; 0 ignored' "$LOGS/unit.log"; then
    echo "no unit test matches: ${filters[*]}"; unit=1; no_match=1
  fi
fi

window=(
  app::shell::dogfood::nothing_follows_you_into_another_project
  app::shell::dogfood::new_puts_the_old_scene_of_model_and_level_away
  app::shell::dogfood::opening_animate_is_not_unsaved_work
  app::shell::dogfood::reopening_and_recovering_stay_inside_the_project
  app::shell::dogfood::projects_keep_their_own_files_and_tabs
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
  app::shell::audit::the_top_bar_is_the_same_in_every_module
  app::shell::audit::an_idle_screen_is_drawn_once
  app::shell::audit::hostile_files
  app::shell::audit::command_search_opens_in_any_window_size
  app::shell::audit::monkey
  modules::panel_check::panel_overflow
  modules::panel_check::paint_layout_rules
  modules::brushes::tabs::brushes::tests::every_settings_group_fits_its_panel
  modules::paint::tabs::paint::tests::brush_and_layers_work_through_the_real_tab
  modules::paint::tabs::paint::tests::snap_to_palette_moves_colours_or_says_why_not
  modules::paint::tabs::paint::tests::hidden_layers_take_no_paint_and_tile_selections_start_in_the_middle_copy
  modules::paint::tabs::paint::tests::selections_move_without_new_holes_and_clear_from_every_tool
  modules::paint::tabs::paint::tests::strokes_keep_their_start_and_erasing_respects_keep_alpha
  modules::paint::tabs::paint::tests::lifting_the_pen_on_a_4k_canvas_with_layers_stays_fast
  modules::paint::tabs::paint::tests::the_transform_box_resizes_cancels_and_places_imports
  modules::paint::tabs::paint::tests::new_file_opens_the_new_canvas_window
  modules::paint::tabs::paint::scribbles::tests::scribbles_become_flats_through_the_real_tab
  modules::paint::tabs::paint::tests::a_new_canvas_leaves_the_selection_on_the_one_before
  modules::paint::tabs::paint::tests::switching_canvas_fits_the_new_one
  modules::paint::tabs::paint::tests::canvas_changes_keep_every_layer_and_one_undo_step
  modules::paint::tabs::paint::tests::the_transform_box_keeps_soft_pixels_and_the_selection_shape
  modules::paint::tabs::paint::tests::a_save_right_after_a_stroke_keeps_the_undo_history
  modules::paint::tabs::paint::tests::a_reset_logged_before_a_file_opened_leaves_its_layers
  modules::paint::tabs::paint::tests::every_open_canvas_has_its_own_picture_in_the_game
  modules::paint::tabs::paint::packing::tests::an_autosave_holds_what_a_save_holds_from_the_moment_it_began
  modules::paint::tabs::paint::packing::tests::layers_are_copied_one_a_frame_before_an_autosave
  modules::paint::tabs::paint::packing::tests::a_picture_composed_in_parts_is_the_whole_picture
  app::shell::dogfood::freezes::an_autosave_made_beside_the_window_can_be_recovered
  app::shell::dogfood::freezes::ctrl_s_saves_what_was_there_and_says_when_it_could_not
  modules::paint::tabs::paint::aids::tests::guide_changes_undo_and_redo_in_order
  modules::paint::tabs::paint::aids::tests::selection_changes_undo_and_redo_in_order
  modules::paint::tabs::paint::aids::tests::an_aid_changed_with_no_edit_is_reported
  modules::paint::tabs::paint::aids::tests::redo_waits_for_an_effect_drag
  modules::paint::tabs::paint::aids::tests::a_flip_and_its_guides_undo_together
  modules::paint::tabs::paint::layer_panel::tests::the_layer_menu_leaves_no_filter_preview_behind
  modules::paint::tabs::paint::layer_panel::tests::delete_over_the_layers_asks_for_the_layer_and_keeps_its_pixels
  modules::paint::tabs::paint::letters::panel_canvas::tests::panels_are_cut_and_joined_on_their_layer
  modules::paint::tabs::paint::sheets::tests::a_sheet_opens_with_its_layers_and_goes_back
  app::shell::dogfood::library_offers_the_latest_edit_not_a_stale_copy
)
listed="$("$TEST_BIN" --ignored --list 2>/dev/null | sed -n 's/: test$//p')"
for name in "${window[@]}"; do grep -qxF "$name" <<< "$listed" || { echo "missing test: $name"; exit 1; }; done
# And the other way: every test marked slow is in the list, so the window group runs it.
for fn in $(grep -rh -A1 'ignore = "slow' tests/unit | grep -oE 'fn [a-z0-9_]+' | cut -c4-); do
  printf '%s\n' "${window[@]}" | grep -q "::$fn\$" || { echo "slow test not in the window list of tools/test.sh: $fn"; exit 1; }
done

# The whole-app checks run with every group that would see them (all of them for shared code and for "window").
pick_window=()
for name in "${window[@]}"; do { [ $run_window = 2 ] || matches "$name"; } && pick_window+=("$name"); done
if [ ${#pick_window[@]} -gt 0 ]; then
  echo "window checks (${#pick_window[@]})"
  printf '%s\n' "${pick_window[@]}" | LIMIT=300 xargs -P "${KILN_TEST_JOBS:-4}" --process-slot-var=SLOT -I{} "$0" --one {}
fi

# Engine tests: all of them for "engine" and "all"; otherwise the e2e_* tests of the chosen part, when an engine is there.
pick_engine=()
while read -r name; do
  [ -n "$name" ] || continue
  { [ $engine_group = 1 ] || matches "$name"; } && pick_engine+=("$name")
done < <([ $only_window = 1 ] || grep -E '(^|::)e2e_' <<< "$listed")
scripts_failed=(); no_engine=0
if [ ${#pick_engine[@]} -gt 0 ] || [ $engine_group = 1 ]; then
  if [ ! -x "$ENGINE_BIN" ]; then
    echo "skipped ${#pick_engine[@]} engine tests and the engine scripts: no engine at $ENGINE_BIN (set KILN_GODOT)"
    [ $engine_needed = 1 ] && no_engine=1
  else
    echo "engine tests (${#pick_engine[@]})"
    [ ${#pick_engine[@]} -gt 0 ] && printf '%s\n' "${pick_engine[@]}" | LIMIT=300 xargs -P "${KILN_TEST_JOBS:-4}" --process-slot-var=SLOT -I{} "$0" --one {}
    if [ $engine_group = 1 ]; then
      for s in tools/*_test.sh; do
        printf '%s ' "$s"
        if KILN_GODOT="$ENGINE_BIN" timeout 300 "$s" > "$LOGS/$(basename "$s").log" 2>&1; then echo pass; else echo FAIL; scripts_failed+=("$s"); fi
        # Which checks failed.
        grep -E 'FAIL|SCRIPT ERROR' "$LOGS/$(basename "$s").log" | sed 's/^/  check failed: /'
      done
    fi
  fi
fi

bad="$(grep -E '^(FAIL|TIMEOUT)' "$RESULTS" | awk '{print $3}')"
still=()
flaky=()
if [ -n "$bad" ]; then
  echo "retrying failures one at a time"
  for name in $bad; do
    # The retry writes over the log: the first one says what a check that then passes tripped over.
    log="$LOGS/${name//:/_}"; [ -f "$log.log" ] && cp "$log.log" "$log.first.log"
    SLOT=retry LIMIT=300 "$0" --one "$name" > /dev/null
    if tail -1 "$RESULTS" | grep -q '^pass'; then flaky+=("$name"); else still+=("$name"); fi
  done
fi

rm -rf "/tmp/kiln-test-$RUN_ID"
echo
echo "finished in $((SECONDS - began))s"
[ ${#flaky[@]} -gt 0 ] && printf 'passed only on retry: %s\n' "${flaky[@]}"
[ ${#still[@]} -gt 0 ] && printf 'FAILED: %s\n' "${still[@]}"
[ ${#scripts_failed[@]} -gt 0 ] && printf 'FAILED: %s (log in target/test-logs)\n' "${scripts_failed[@]}"
[ $no_engine = 1 ] && echo "FAILED: the engine group needs the patched engine (KILN_GODOT)"
[ $no_match = 1 ] && echo "FAILED: no unit test has a name starting with ${filters[*]}"
[ $unit -ne 0 ] && [ $no_match = 0 ] && echo "FAILED: unit tests (exit $unit, 124 means they ran out of time; see $LOGS/unit.log)"
[ $unit -eq 0 ] && [ ${#still[@]} -eq 0 ] && [ ${#scripts_failed[@]} -eq 0 ] && [ $no_engine = 0 ] && { echo "all passed"; exit 0; }
exit 1
