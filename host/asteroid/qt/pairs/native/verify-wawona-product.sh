#!/usr/bin/env bash
# Real Wawona product admission reference: no duplicate checked-in app.
# The actual product checkout supplies Contract, module declarations and Rust
# DataSource. This is a disposable Linux/Qt desktop proof, never Wayland or
# physical watch certification.
set -euo pipefail
test "$#" = 4 || { echo "usage: $0 REAL_PRODUCT_APP OUT EXACT_NATIVE_RUNNER WATCH_PROFILE" >&2; exit 2; }
product="$(realpath "$1")"; out="$(realpath -m "$2")"; runner="$(realpath "$3")"; profile="$4"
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
export CARGO_TARGET_DIR="$exact/target"
# Reuse the exact toolchain and already acquired dependency cache. The
# generated standalone lock is kept as a reproducibility receipt.
cp "$exact/Cargo.lock" "$drivercrate/Cargo.lock"
cargo +1.101.0 build --manifest-path "$drivercrate/Cargo.toml" --offline 2>&1 | tee "$out/product-driver-build.log"
cp "$drivercrate/Cargo.lock" "$out/product-driver-Cargo.lock"
driver="$exact/target/debug/wawona-asteroid-native-product-probe"
sha256sum "$driver" > "$out/driver-sha256.txt"
# Strict shared geometry first; the limited native list reference may
# demonstrate native data/control binding but is not full product layout.
set +e
for mode in grid list; do
  if [ "$mode" = grid ]; then
    "$runner" --exact-grid "$driver" "$stage/app.contract" "$out/product-grid.png" "" >"$out/product-grid.log" 2>&1
  else
    "$runner" --exact "$driver" "$stage/app.contract" "$out/product-list.png" >"$out/product-list.log" 2>&1
  fi
  code=$?
  printf '%s\t%s\n' "$mode" "$code" | tee -a "$out/gates.tsv"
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
receipt={"scope":"actual pinned Wawona product Contract and real Rust DataSource; native Qt desktop admission only",
         "product_head":(out/"product-head.txt").read_text().strip(),
         "exact_head":(out/"exact-head.txt").read_text().strip(),
         "gates":gates,"physical_watch":"not-run","wayland_frame":"not-run","transport":"not-run"}
(out/"receipt.json").write_text(json.dumps(receipt,indent=2)+"\n")
print(json.dumps(receipt,sort_keys=True))
PY
# Audit completion is independent of product support. Unsupported gates
# remain red in the North Star ledger, not quietly promoted to pass.
