# ASTRA-009 UIKit availability checkpoint

Exact source 6845f9675560458a4256d3d6cf288d4ae46fa9cd, including menu commit
546799261bf4aafecf1c290845b3011136533bcc. Control 93020e56fa92c815e833042b2a0d936bb9ef7b74.
The input hashes identify the tested files even for runs before commit.
Xcode 27.3 (27C47), Apple Swift 6.4.4 (swiftlang-6.4.4.3.6 clang-2100.5.3.3),
Swift 5 mode, iPhoneOS and iPhoneSimulator 27.3 (24C60), arm64.
No change to shipping minimums or Wawona's Exact pin.

| Probe | iOS 15.0 | iOS 16.0 |
| --- | --- | --- |
| Original guarded navigation, simulator | exit 1, see control.txt | exit 0 |
| Original menu literal, both SDKs | exit 1, UIEditMenuInteraction | exit 0 |
| Generated menu declaration, both SDKs | linked | linked |
| Pre-push navigation with guards, both SDKs | linked | linked |
| Guard block without NAV_CHROME, both SDKs | linked | linked |
| Hidden, base and status readouts, both SDKs | six linked | six linked |

The menu test emits the actual selected declaration from SwiftHooks, isolated
from unrelated hooks. The control decodes the prior Rust string literal.
The guard-only probe extracts the outer BACK_GUARDS block with GestureScroll.
These two link temporary libraries for availability checking only. The other
probes link executables. Each successful new link has a SHA-256 and vtool
platform, minos and SDK record. Build paths and Mach-O identities can differ
on a repeat run. Five menu unit tests ran. The macOS CALayer test ran and
exited 0. No iOS executable ran.

## Reproduction

Run from the evidence checkout with the same source inputs. Set CONTROL to
a clean detached worktree at the control commit. Use a fresh output directory.

```bash
set -euo pipefail
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
export CARGO_BUILD_JOBS=1
e="$PWD/apple/tool/tests/navigation/ios15"
out=$(mktemp -d)
(cd "$e" && shasum -a 256 -c SHA256SUMS)
shasum -a 256 -c "$e/INPUTS"
test "$(git -C "$CONTROL" rev-parse HEAD)" = 93020e56fa92c815e833042b2a0d936bb9ef7b74
bash "$e/menu.sh" "$out/menu"
for v in 15.0 16.0; do
  rc=0
  (cd "$CONTROL" && bash "$e/pre.sh" "$out/control" "$v" iphonesimulator) >"$out/control-$v.log" 2>&1 || rc=$?
  if [[ $v == 15.0 ]]; then
    test "$rc" -eq 1
    grep "error: 'backAction' is only available" "$out/control-$v.log"
  else
    test "$rc" -eq 0
  fi
  for sdk in iphonesimulator iphoneos; do
    bash "$e/pre.sh" "$out/nav" "$v" "$sdk"
    shasum -a 256 "$out/nav/$sdk-$v"
    xcrun vtool -show-build "$out/nav/$sdk-$v"
  done
  bash "$e/avail.sh" "$out/readout$v" "$v"
done
bash "$e/guards.sh" "$out/nav"
bash apple/tool/tests/navigation/hidden-tabs/visibility-layer.sh
```

## Runtime handoff

On 2026-12-27, xcrun simctl list devices booted -j exited 1 with
NSPOSIXErrorDomain 61 while subscribing to CoreSimulatorService.
A local temporary AF_UNIX bind/listen succeeded. Device Hub exposed an iPhone
17 on iOS 27.2 and an installed Wawona Settings accessibility tree. There
was no verified association with this source. No screenshot or launch credit.

Use an authorized interactive Mac session where simctl enumerates the same
devices and the runner can install and launch. First run the existing
simulator test and its mutation controls.

```bash
cargo test --offline --locked -j1 -p exact-apple-tool --test navigation pre_push_bar_items_back_guard_and_fixed_cover_insets_refuse_seeds -- --ignored --nocapture
```

A modern runtime exercises the system backAction path only. On a compatible
15.x runtime separately check the guarded item, veto, focus, stale action,
accessory order, gesture delegate, native text selection and edit menu,
and medium/large stop ordering. Check modal and inspector restoration on both
paths. No parity, full generated host, signed device or product claim.
Wawona #284 stays at a46f0c8bc60f7255fce43ca1bc95a933141bfebd. ASTRA-008
built 3f0e1163a5cadd349b67e75a9434102463c392d5 against Exact
3f3541f419f6061d67e5f988291e70215fa776bd. Rebuild and verify the new pin
before new product XCUITest, live Wayland or native reference comparisons.
