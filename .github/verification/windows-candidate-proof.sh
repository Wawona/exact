#!/usr/bin/env bash
# Bounded candidate qualification, not product or physical Windows proof.
set -euo pipefail
E="${RUNNER_TEMP:?}/windows-proof-evidence"
test -d "$E"
test "$(git rev-parse HEAD^)" = "${SOURCE_HEAD:?}"
test "$(git rev-parse HEAD^^)" = "${BASE_HEAD:?}"
test "$(git rev-parse "$SOURCE_HEAD^{tree}")" = "${SOURCE_TREE:?}"
test -z "$(git status --porcelain --untracked-files=no)"
WORK="$RUNNER_TEMP/windows-proof-work"
test ! -e "$WORK"; mkdir "$WORK"
for tool in jq od sha256sum df du; do command -v "$tool" >/dev/null; done
stage=""; stage_start=0
space() {
  local need=$1 label=$2 avail
  df -Pk "$WORK" >> "$E/disk-and-time.log"
  avail=$(df -Pk "$WORK" | awk 'NR==2 {print $4}')
  [[ "$avail" =~ ^[0-9]+$ ]]
  printf '%s %s free_kib=%s required_kib=%s elapsed_sec=%s\n' "$(date -u +%FT%TZ)" "$label" "$avail" "$need" "$SECONDS" >> "$E/disk-and-time.log"
  if [ "$avail" -lt "$need" ]; then
    printf 'BLOCKED: standard runner disk headroom before %s (%s KiB free; %s KiB required)\n' "$label" "$avail" "$need" | tee -a "$E/disk-and-time.log" >&2
    return 3
  fi
}
record_stage() {
  printf '%s %s %s stage_elapsed_sec=%s overall_sec=%s\n' "$(date -u +%FT%TZ)" "$stage" "$1" "$((SECONDS-stage_start))" "$SECONDS" >> "$E/disk-and-time.log"
  if [ -n "$stage" ] && [ -d "$WORK/stage-$stage" ]; then du -sk "$WORK/stage-$stage" >> "$E/disk-and-time.log" || :; fi
  df -Pk "$WORK" >> "$E/disk-and-time.log" || :
}
begin_stage() {
  test -z "$stage"; stage=$1; [[ "$stage" =~ ^[a-z0-9-]+$ ]]; stage_start=$SECONDS
  space "$2" "$stage-start"
  export CARGO_TARGET_DIR="$WORK/stage-$stage"
  test ! -e "$CARGO_TARGET_DIR" && test ! -L "$CARGO_TARGET_DIR"; mkdir "$CARGO_TARGET_DIR"
}
end_stage() {
  record_stage success-before-cleanup
  test -n "$stage" && test "$CARGO_TARGET_DIR" = "$WORK/stage-$stage"
  test -d "$CARGO_TARGET_DIR" && test ! -L "$CARGO_TARGET_DIR" && test ! -L "$WORK"
  rm -rf -- "$CARGO_TARGET_DIR" # only this newly created disposable stage
  test ! -e "$CARGO_TARGET_DIR"; record_stage success-after-cleanup; stage=""
}
finish() {
  local rc=$?; trap - EXIT
  record_stage "exit-$rc"
  printf '%s\n' "$rc" > "$E/overall.exit"
  exit "$rc"
}
trap finish EXIT
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS EXACT_WINDOWS_APP EXACT_WINDOWS_PROOF_FIXTURE_DIR
run() {
  local label=$1 rc
  shift
  space 3145728 "$label-before" || { rc=$?; printf '%s\n' "$rc" > "$E/$label.exit"; return "$rc"; }
  printf 'CARGO_TARGET_DIR=%q RUSTFLAGS=%q CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=%q\n' "$CARGO_TARGET_DIR" "${RUSTFLAGS-}" "${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER-}" > "$E/$label.command"
  printf '%q ' "$@" >> "$E/$label.command"
  printf '\n' >> "$E/$label.command"
  if "$@" > "$E/$label.log" 2>&1; then rc=0; else rc=$?; fi
  printf '%s\n' "$rc" > "$E/$label.exit"
  cat "$E/$label.log"
  record_stage "$label-exit-$rc"
  return "$rc"
}
test_run() {
  local label=$1
  shift
  run "$label" "$@" -- --test-threads=1
  local count
  count=$(awk '/^test result: ok\. [0-9]+ passed; 0 failed;/{n+=$4} END{print n+0}' "$E/$label.log")
  printf '%s\n' "$count" > "$E/$label.passed"
  test "$count" -gt 0
}
named() {
  grep -E "^test (.*::)?$2 \.\.\. ok$" "$E/$1.log"
}
begin_stage shared 10485760
run locked-metadata cargo metadata --locked --no-deps --format-version 1
grep '^{' "$E/locked-metadata.log" | tail -n 1 > "$E/locked-metadata.json"
jq -e '
  . as $m | {
    "exact-schema":"kernel/schema/Cargo.toml","exact-module-schema":"modules/schema/Cargo.toml",
    "exact-vector":"vector/Cargo.toml","exact-core-plan":"engine/core-plan/Cargo.toml",
    "exact-core-engine":"engine/core-engine/Cargo.toml","exact-core-link":"engine/core-link/Cargo.toml",
    "exact-cli":"cli/Cargo.toml","contract":"contract/cli/Cargo.toml",
    "exact-windows":"host/windows/Cargo.toml","exact-windows-form":"host/windows/form/Cargo.toml",
    "exact-windows-views":"host/windows/views/Cargo.toml","exact-plan":"plan/Cargo.toml",
    "exact-linux":"host/linux/Cargo.toml"
  } | to_entries | all(.[]; . as $x |
    [$m.packages[] | select(.name == $x.key and .manifest_path == ($m.workspace_root + "/" + $x.value))] | length == 1)
' "$E/locked-metadata.json" > "$E/locked-module-paths.json"
# Shared std and no_std consumers changed by the source candidate.
test_run shared-schema cargo test --locked -p exact-schema
test_run shared-module-schema cargo test --locked -p exact-module-schema
test_run shared-vector cargo test --locked -p exact-vector
test_run shared-core-plan cargo test --locked -p exact-core-plan
test_run shared-core-link cargo test --locked -p exact-core-link
test_run shared-engine cargo test --locked -p exact-core-engine --test all
test_run contract-local cargo test --locked -p contract --test all windows_admits_a_typed_local_view_provider_and_fails_closed_otherwise
named contract-local windows_admits_a_typed_local_view_provider_and_fails_closed_otherwise
test_run cli-symbols cargo test --locked -p exact-cli --test symbol_parity
named cli-symbols windows_still_refuses_a_missing_product_provider
named cli-symbols windows_build_still_refuses_without_a_packager
named cli-symbols shared_core_and_symbol_crates_build_for_their_intended_environments

# The old test also built Web with an invalid Windows provider folder. Restore
# that executable regression independently, using its own temporary fixture.
run contract-cli cargo build --locked -p contract --bin contract
WEB="$RUNNER_TEMP/windows-proof-web"
test ! -e "$WEB"
cp -R host/windows/form/tests/fixtures/probe "$WEB"
printf '%s\n' '// intentionally invalid extra Windows provider input' > "$WEB/modules/probe/windows/probe.rs"
(
  cd "$WEB"
  run web-preflight "$CARGO_TARGET_DIR/debug/contract" preflight . --json --target web
  run web-build "$CARGO_TARGET_DIR/debug/contract" build app.contract --json -o web.plan --target web
  test -s web.plan
  sha256sum web.plan > "$E/web.plan.sha256"
)
end_stage
begin_stage no-std 6291456
run no-std env RUSTFLAGS='--cfg exact_core_no_std' cargo check --locked --lib -p exact-plan -p exact-schema -p exact-core-plan -p exact-core-engine
end_stage
begin_stage wasm-no-std 6291456
run wasm-no-std env RUSTFLAGS='--cfg exact_core_no_std' cargo check --locked --target wasm32-unknown-unknown --lib -p exact-plan -p exact-schema -p exact-core-plan -p exact-core-engine
end_stage
# Portable host checks; actual scene-dependent tests get their own counted cfg.
begin_stage host-default 10485760
test_run host-plain cargo test --locked -p exact-windows --features fields,native-views --tests
named host-plain previews_and_windows_without_the_capability_refuse_native_views
named host-plain public_compile_seam_revalidates_the_graph_before_rustc
test_run form-plain cargo test --locked -p exact-windows-form --features apps --tests
named form-plain keyed_rows_refuse_ambiguous_or_unsafe_keys_at_projection_and_dispatch
# Required actual GNU rlib builds; this is not a PE link and does not run on a
# Windows host (its compiler environment includes SystemRoot/WINDIR).
export EXACT_WINDOWS_GNU_PROOF_DIR="$E/gnu-rlibs"
test_run gnu-rlibs cargo test --locked -p exact-windows --features provider-crate-gnu-gate --test provider_crate_gnu_gate
named gnu-rlibs locked_crates_cross_compile_deterministically_for_windows
root="$EXACT_WINDOWS_GNU_PROOF_DIR"
test "$(find "$root" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)" = "$(printf '%s\n' debug-0 debug-1 release-0 release-1)"
for profile in debug release; do
  for round in 0 1; do
    dir="$root/$profile-$round"
    jq -e --arg profile "$profile" '
      .target == "x86_64-pc-windows-gnu" and .profile == $profile and
      .claims.native_windows_runtime == false and .claims.deterministic_whole_pe == false and
      (.crates | length == 2) and ([.crates[].crate.name]|sort == ["stock_checkbox","stock_text"]) and
      all(.crates[]; (.artifact_sha256|type=="string" and test("^[0-9a-f]{64}$")) and (.artifact|test("^lib/libexact_linked_[0-9]+_stock_(checkbox|text)[.]rlib$")))
    ' "$dir/closure.json" >/dev/null
    jq -r '.crates[] | [.artifact, .artifact_sha256] | @tsv' "$dir/closure.json" |
      while IFS=$'\t' read -r rel hash; do
        name="${rel#lib/}"
        test -f "$dir/$name" && test ! -L "$dir/$name"
        magic=$(od -An -tx1 -N8 "$dir/$name" | tr -d ' \n')
        test "$magic" = 213c617263683e0a
        test "$(sha256sum "$dir/$name" | cut -d' ' -f1)" = "$hash"
        printf '%s  %s\n' "$hash" "$name"
      done | sort > "$E/gnu-$profile-$round.sha256"
    test "$(wc -l < "$E/gnu-$profile-$round.sha256")" -eq 2
    test "$(find "$dir" -mindepth 1 -maxdepth 1 -type f | wc -l)" -eq 3
  done
  cmp "$E/gnu-$profile-0.sha256" "$E/gnu-$profile-1.sha256"
done
if cmp -s "$E/gnu-debug-0.sha256" "$E/gnu-release-0.sha256"; then echo 'debug and release rlibs must be separate' >&2; exit 1; fi
export EXACT_WINDOWS_PROOF_FIXTURE_DIR="$RUNNER_TEMP/windows-proof-transitive"
run export-fixture cargo test --locked -p exact-windows --test provider_crate_proof_export -- --ignored --exact export_locked_provider_fixture --test-threads=1
named export-fixture export_locked_provider_fixture
test -s "$EXACT_WINDOWS_PROOF_FIXTURE_DIR/modules/check/windows/crates.lock.json"
end_stage
begin_stage host-native 10485760
test_run host-native env RUSTFLAGS='--cfg exact_native' cargo test --locked -p exact-windows --features fields,native-views --test native_views --test native_views_clips --test native_head_titles --test mounted_fields --test provider_package
named host-native staging_follows_routes_generations_fields_and_scale
named host-native without_scene_admission_head_is_refused_exactly
named host-native a_plain_overflow_box_without_a_scroller_clips_the_view
test_run form-native env RUSTFLAGS='--cfg exact_native' cargo test --locked -p exact-windows-form --features apps --test native_views --test nested_routes --test keyed_lists
named form-native a_bound_form_stages_typed_props_and_delivers_typed_events
end_stage
begin_stage host-admission 10485760
ADMISSION='--cfg exact_native --cfg exact_scene_admission'
test_run host-admission env RUSTFLAGS="$ADMISSION" cargo test --locked -p exact-windows --features fields,native-views --test native_views --test native_views_clips --test native_head_titles --test mounted_fields --test provider_package
named host-admission heads_paint_nothing_so_no_title_is_drawn_twice
named host-admission a_missing_provider_or_capability_is_refused_before_a_window
test_run form-admission env RUSTFLAGS="$ADMISSION" cargo test --locked -p exact-windows-form --features apps --test native_views --test nested_routes --test keyed_lists
named form-admission a_bound_form_stages_typed_props_and_delivers_typed_events

end_stage
# Distinct PE link. Do not install any OS package or ask for a larger runner.
# If the standard runner does not provide the genuine linker, report blocker.
for tool in x86_64-w64-mingw32-gcc x86_64-w64-mingw32-nm x86_64-w64-mingw32-objdump; do
  if ! command -v "$tool" >> "$E/pe-tools.txt"; then
    printf 'BLOCKED: standard runner does not have %s; no qualified PE link/call evidence\n' "$tool" | tee "$E/pe-linker-blocked.txt"
    exit 3
  fi
done
begin_stage pe-link 10485760
run pe-linker-version x86_64-w64-mingw32-gcc --version
run pe-nm-version x86_64-w64-mingw32-nm --version
run pe-objdump-version x86_64-w64-mingw32-objdump --version
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$(command -v x86_64-w64-mingw32-gcc)
legacy="$PWD/host/windows/tests/fixtures/package"
transitive="$EXACT_WINDOWS_PROOF_FIXTURE_DIR"
export RUSTFLAGS="$ADMISSION"
link() {
  local label=$1 app=$2
  run "$label" env EXACT_WINDOWS_APP="$app" cargo build --locked --target x86_64-pc-windows-gnu -p exact-windows --bin exact-windows-app --features provider-package,directwrite,system-theme
  local exe="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/exact-windows-app.exe"
  test -s "$exe"
  # Validate actual PE64 x86_64 executable, not just an .exe suffix.
  local size offset characteristics
  size=$(stat -c %s "$exe"); test "$size" -ge 64
  test "$(od -An -tx1 -N2 "$exe" | tr -d ' \n')" = 4d5a
  offset=$(od --endian=little -An -tu4 -j60 -N4 "$exe" | tr -d ' \n')
  [[ "$offset" =~ ^[0-9]+$ ]] && test "$offset" -le "$((size-26))"
  test "$(od -An -tx1 -j"$offset" -N4 "$exe" | tr -d ' \n')" = 50450000
  test "$(od -An -tx1 -j"$((offset+4))" -N2 "$exe" | tr -d ' \n')" = 6486
  test "$(od -An -tx1 -j"$((offset+24))" -N2 "$exe" | tr -d ' \n')" = 0b02
  characteristics=$(od --endian=little -An -tu2 -j"$((offset+22))" -N2 "$exe" | tr -d ' \n')
  [[ "$characteristics" =~ ^[0-9]+$ ]] && test "$((characteristics & 2))" -eq 2
  printf 'x86_64 PE32+ executable bytes=%s\n' "$size" > "$E/$label.pe-header.txt"
  sha256sum "$exe" > "$E/$label.exe.sha256"
}
link pe-legacy "$legacy"
exe="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/exact-windows-app.exe"
x86_64-w64-mingw32-nm --defined-only "$exe" > "$E/pe-legacy.nm.txt"
if grep -E 'stock_checkbox.*checkbox_label|stock_text.*literal_label' "$E/pe-legacy.nm.txt"; then
  echo 'legacy PE unexpectedly contains transitive fixture symbols' >&2; exit 1
fi
link pe-transitive "$transitive"
x86_64-w64-mingw32-nm --defined-only "$exe" > "$E/pe-transitive.nm.txt"
for expected in 'stock_checkbox.*checkbox_label' 'stock_text.*literal_label'; do grep -E "$expected" "$E/pe-transitive.nm.txt"; done
# Link evidence, not execution. Retain actual CALL sites from the final image.
x86_64-w64-mingw32-objdump -d "$exe" | awk '/call[q]?[[:space:]].*<[^>]*(stock_checkbox.*checkbox_label|stock_text.*literal_label)[^>]*>/{print}' > "$E/pe-transitive.calls.txt"
grep -E 'call.*stock_checkbox.*checkbox_label' "$E/pe-transitive.calls.txt"
grep -E 'call.*stock_text.*literal_label' "$E/pe-transitive.calls.txt"
if cmp -s "$E/pe-legacy.exe.sha256" "$E/pe-transitive.exe.sha256"; then echo 'legacy and transitive binaries must be distinct' >&2; exit 1; fi
# Distinct build-script output must contain the locked transitive closure.
mapfile -t closures < <(find "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/build" -type f -path '*/provider-crates/closure.json' | sort)
test "${#closures[@]}" -eq 1
cp "${closures[0]}" "$E/pe-transitive-closure.json"
jq -e '.target=="x86_64-pc-windows-gnu" and (.crates|length==2) and .claims.native_windows_runtime==false and ([.crates[].crate.name]|sort==["stock_checkbox","stock_text"])' "$E/pe-transitive-closure.json" >/dev/null
jq -e 'all(.crates[]; (.artifact_sha256|type=="string" and test("^[0-9a-f]{64}$")) and (.artifact|test("^lib/libexact_linked_[0-9]+_stock_(checkbox|text)[.]rlib$")))' "$E/pe-transitive-closure.json" >/dev/null
jq -r '.crates[] | [.artifact,.artifact_sha256] | @tsv' "$E/pe-transitive-closure.json" |
  while IFS=$'\t' read -r rel hash; do
    rlib="$(dirname "${closures[0]}")/$rel"
    test -f "$rlib" && test ! -L "$rlib"
    test "$(od -An -tx1 -N8 "$rlib" | tr -d ' \n')" = 213c617263683e0a
    test "$(sha256sum "$rlib" | cut -d' ' -f1)" = "$hash"
    printf '%s  %s\n' "$hash" "$rel"
  done | sort > "$E/pe-transitive-rlibs.sha256"
test "$(wc -l < "$E/pe-transitive-rlibs.sha256")" -eq 2
negative="$RUNNER_TEMP/windows-proof-tampered"
test ! -e "$negative"
cp -R "$transitive" "$negative"
printf '\n// changed after lock\n' >> "$negative/modules/check/windows/crates/stock_text/src/lib.rs"
# A failure must be the actual stale lock refusal, not a missing compiler.
pre_exe="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/exact-windows-app.exe"
pre_sha=$(sha256sum "$pre_exe" | cut -d' ' -f1)
if run pe-stale-lock env EXACT_WINDOWS_APP="$negative" cargo build --locked --target x86_64-pc-windows-gnu -p exact-windows --bin exact-windows-app --features provider-package,directwrite,system-theme; then
  echo 'stale locked provider unexpectedly linked' >&2; exit 1
fi
grep -F 'SHA-256 does not match' "$E/pe-stale-lock.log"
if [ -e "$pre_exe" ]; then test "$(sha256sum "$pre_exe" | cut -d' ' -f1)" = "$pre_sha"; fi
end_stage
sha256sum -c "$E/locked-inputs.sha256"
test -z "$(git status --porcelain --untracked-files=no)"
printf 'source-only framework candidate gates complete; no native Windows runtime or product release claim\n' > "$E/result.txt"
