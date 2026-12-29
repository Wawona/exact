#!/usr/bin/env bash
# Real Wawona product admission reference: no duplicate checked-in app.
# The actual product checkout supplies Contract, module declarations and Rust
# DataSource. This is a disposable Linux/Qt desktop proof, never Wayland or
# physical watch certification.
set -euo pipefail
test "$#" = 4 || { echo "usage: $0 REAL_PRODUCT_APP OUT EXACT_NATIVE_RUNNER WATCH_PROFILE" >&2; exit 2; }
product="$(realpath "$1")"; out="$(realpath -m "$2")"; runner="$3"; profile="$4"
if [ "$runner" != "-" ]; then runner="$(realpath "$runner")"; fi
here="$(cd "$(dirname "$0")" && pwd)"
exact="$(cd "$here/../../../../.." && pwd)"
mkdir -p "$out"
test -f "$product/app.contract" && test -f "$product/data/src/lib.rs" && test -f "$product/modules/wawona-present/module.contract"
test "$profile" = square-240 || { echo "current product admission probe uses a native square-240 fixture" >&2; exit 2; }
# Wawona's real data crate references the exact workspace by relative path;
# preserve the entire app unchanged in a disposable sibling under exact/apps.
stage="$(mktemp -d "$exact/apps/.wawona-native-product.XXXXXXXX")"
drivercrate="$(mktemp -d)"
trap 'rm -rf -- "$stage" "$drivercrate"' EXIT
cp -a "$product/." "$stage/"
sha256sum "$product/app.contract" "$product/data/src/lib.rs" "$product/modules/wawona-present/module.contract" > "$out/source-hashes.txt"
git -C "$product" rev-parse HEAD > "$out/product-head.txt"
git -C "$exact" rev-parse HEAD > "$out/exact-head.txt"
mkdir -p "$drivercrate/src"
cat >"$drivercrate/Cargo.toml" <<EOF
[package]
name = "wawona-asteroid-native-product-probe"
version = "0.0.0"
edition = "2024"
publish = false
[workspace]
[dependencies]
exact-asteroid = { path = "$exact/host/asteroid" }
exact-plan = { path = "$exact/plan" }
contract = { path = "$exact/contract/cli" }
exact-data-seam = { path = "$exact/data/seam" }
wawona-data = { path = "$stage/data" }
serde_json = "1"
EOF
cat >"$drivercrate/src/main.rs" <<EOF
#[path = "$exact/host/asteroid/examples/native_pair_driver.rs"]
mod driver;
use exact_asteroid::{Answer, Calls};
use exact_data_seam::DataSource;
use exact_plan::Value;
struct ProductCalls(wawona_data::Wawona);
impl Calls for ProductCalls {
    fn call(&mut self, source: &str, args: &[Value], answer: Answer) {
        let response=self.0.query(source,args);
        // No fake responses: unimplemented app/native calls stay failures.
        eprintln!("product data source {} -> {}",source,if response.is_ok(){"ok"}else{"refused"});
        answer.give(response.map_err(|error|format!("{error:?}")));
    }
}
fn main() { driver::main_with_calls(ProductCalls(wawona_data::Wawona::default())); }
EOF
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$exact/target}"
# Reuse the exact toolchain and already acquired dependency cache. The
# generated standalone lock is kept as a reproducibility receipt.
cp "$exact/Cargo.lock" "$drivercrate/Cargo.lock"
if [ "${EXACT_USE_DIRECT_CARGO:-0}" = 1 ]; then
  cargo build --manifest-path "$drivercrate/Cargo.toml" --offline 2>&1 | tee "$out/product-driver-build.log"
else
  cargo +1.101.0 build --manifest-path "$drivercrate/Cargo.toml" --offline 2>&1 | tee "$out/product-driver-build.log"
fi
cp "$drivercrate/Cargo.lock" "$out/product-driver-Cargo.lock"
driver="$CARGO_TARGET_DIR/debug/wawona-asteroid-native-product-probe"
sha256sum "$driver" > "$out/driver-sha256.txt"
if [ "$runner" = "-" ]; then
  # Headless local compile/admission only; no Qt screenshot or native claim.
  set +e
  for mode in grid scroll list; do
    args=("$stage/app.contract" 240x240 square)
    if [ "$mode" != list ]; then args+=("$mode"); fi
    "$driver" "${args[@]}" </dev/null >"$out/product-$mode.protocol.jsonl" 2>"$out/product-$mode.log"
    printf '%s\t%s\n' "$mode" "$?" | tee -a "$out/headless-gates.tsv"
  done
  exit 0
fi
# Strict shared geometry first; the limited native list reference may
# demonstrate native data/control binding but is not full product layout.
set +e
for mode in grid scroll list; do
  if [ "$mode" = grid ]; then
    "$runner" --exact-grid "$driver" "$stage/app.contract" "$out/product-grid.png" "" >"$out/product-grid.log" 2>&1
  elif [ "$mode" = scroll ]; then
    "$runner" --exact-scroll "$driver" "$stage/app.contract" "$out/product-scroll.png" "" >"$out/product-scroll.log" 2>&1
  else
    "$runner" --exact "$driver" "$stage/app.contract" "$out/product-list.png" >"$out/product-list.log" 2>&1
  fi
  code=$?
  printf '%s\t%s\n' "$mode" "$code" | tee -a "$out/gates.tsv"
done
# Real user interaction through the strict native presenter, not the diagnostic
# list. A refused root cannot be used to certify an action. Each interaction
# starts a fresh seeded product session; no native Wayland transport is wired.
root_scroll=$(awk -F '\t' '$1=="scroll"{print $2}' "$out/gates.tsv")
for mode in settings settings-return machine; do
  if [ "$root_scroll" != 0 ]; then
    printf '%s\t%s\n' "$mode" "not-run-root-refused" >> "$out/interaction-gates.tsv"
    continue
  fi
  targets=("Settings")
  if [ "$mode" = settings-return ]; then targets+=("Close Settings"); fi
  if [ "$mode" = machine ]; then targets=("Start Apple Container"); fi
  "$runner" --exact-adaptive "$driver" "$stage/app.contract" "$out/product-$mode.png" "" "${targets[@]}" >"$out/product-$mode.log" 2>&1
  printf '%s\t%s\n' "$mode" "$?" >> "$out/interaction-gates.tsv"
done
set -e
python3 - "$out" <<'PY'
import hashlib,json,sys
from pathlib import Path
out=Path(sys.argv[1])
gates={}
for row in (out/"gates.tsv").read_text().splitlines():
    mode,code=row.split("\t")
    image=out/f"product-{mode}.png"
    log=out/f"product-{mode}.log"
    gates[mode]={"exit":int(code),"log_sha256":hashlib.sha256(log.read_bytes()).hexdigest(),
                 "native_capture_sha256":hashlib.sha256(image.read_bytes()).hexdigest() if image.is_file() and int(code)==0 else None}
interactions={}
for row in (out/"interaction-gates.tsv").read_text().splitlines():
    mode,code=row.split("\t")
    if code=="not-run-root-refused":
        interactions[mode]={"status":code}
        continue
    log=out/f"product-{mode}.log"
    image=out/f"product-{mode}.png"
    trace=log.read_text()
    targets=["Settings","Close Settings"] if mode=="settings-return" else [
        "Settings" if mode=="settings" else "Start Apple Container"]
    applied=all(f'native target "{target}"' in trace for target in targets) and trace.count('native pair result "Applied"')>=len(targets)
    captured=bool(int(code)==0 and image.is_file())
    labels=[json.loads(line.split("native visible caption contrast ",1)[1]) for line in trace.splitlines()
            if "native visible caption contrast " in line]
    expected={"Done","Display","Input","About"} if mode=="settings" else {"Machines"} if mode=="settings-return" else {"Close session"}
    visible={x["text"] for x in labels if x["contrast"]>=4.5 and x["ink_pixels"]>=4}
    interactions[mode]={"exit":int(code),"actual_native_action_applied":applied,
        "expected_destination_control_in_capture":captured and expected.issubset(visible),
        "visible_labels":labels,
        "log_sha256":hashlib.sha256(log.read_bytes()).hexdigest(),
        "native_capture_sha256":hashlib.sha256(image.read_bytes()).hexdigest() if captured else None}
visual={"status":"not-run-root-refused","scope":"actual visible native glyph pixels and contrast in product scroll capture"}
if gates["scroll"]["exit"]==0:
    trace=(out/"product-scroll.log").read_text()
    prefix="native visible caption contrast "
    labels=[json.loads(line.split(prefix,1)[1]) for line in trace.splitlines() if prefix in line]
    # Actual visible Machine cells must have both shared authored text runs,
    # not a generated placeholder. Require a readable title and two complete
    # two-line rows, each actual native foreground against sampled background.
    from collections import Counter
    owners=Counter(x["owner"] for x in labels if x["kind"]=="command")
    readable=lambda x:x["contrast"]>=4.5 and x["ink_pixels"]>=4
    pass_content=(any(x["kind"]=="text" and x["text"]=="Machines" and readable(x) for x in labels)
                  and sum(count>=2 for count in owners.values())>=2
                  and all(readable(x) for x in labels))
    visual={"status":"pass" if pass_content else "failed",
            "scope":visual["scope"],"min_contrast":4.5,"min_ink_pixels":4,
            "visible_labels":labels,"native_capture_sha256":gates["scroll"]["native_capture_sha256"]}
receipt={"scope":"actual pinned Wawona product Contract and real Rust DataSource; native Qt desktop admission only",
         "visual_content":visual,
         "interactions":interactions,
         "product_head":(out/"product-head.txt").read_text().strip(),
         "exact_head":(out/"exact-head.txt").read_text().strip(),
         "gates":gates,"physical_watch":"not-run","wayland_frame":"not-run","transport":"not-run"}
(out/"receipt.json").write_text(json.dumps(receipt,indent=2)+"\n")
print(json.dumps(receipt,sort_keys=True))
PY
# Audit completion is independent of product support. Unsupported gates
# remain red in the North Star ledger, not quietly promoted to pass.
