#!/bin/bash
set -eu
out=$1
mkdir -p "$out"
cargo test --offline --locked -j1 -p exact-apple-tool --lib menu_hooks_tests -- --nocapture --test-threads=1 >"$out/hooks.log" 2>&1
grep 'test result:' "$out/hooks.log"
sed -n '/^\/\/ BEGIN MENU PROBE/,/^\/\/ END MENU PROBE/p' "$out/hooks.log" >"$out/Generated.swift"
grep -q 'func hasMenuInteraction' "$out/Generated.swift"
python3 - "$out/Original.swift" <<'PY'
import ast,subprocess,sys,pathlib
s=subprocess.check_output(['git','show','93020e56fa92c815e833042b2a0d936bb9ef7b74:apple/tool/src/build/swift_hooks.rs'],text=True)
line=next(l for l in s.splitlines() if 'self.uses_menu_interactions() => [' in l)
pathlib.Path(sys.argv[1]).write_text('import UIKit\n'+ast.literal_eval(line.split('=> ')[1])[0])
PY
for sdk in iphonesimulator iphoneos; do
  suffix=''
  if [[ $sdk == iphonesimulator ]]; then suffix=-simulator; fi
  for v in 15.0 16.0; do
    for kind in Original Generated; do
      file="$out/$sdk-$v-$kind"
      rc=0
      xcrun --sdk "$sdk" swiftc -parse-as-library -emit-library -j 1 -swift-version 5 -target "arm64-apple-ios$v$suffix" -sdk "$(xcrun --sdk "$sdk" --show-sdk-path)" -module-cache-path "$out/modules" "$out/$kind.swift" -o "$file" >"$file.log" 2>&1 || rc=$?
      echo "$sdk $v $kind exit $rc"
      if [[ $kind == Original && $v == 15.0 ]]; then
        test "$rc" -ne 0
        grep -m1 "error: 'UIEditMenuInteraction' is only available" "$file.log" | sed 's/.*error:/error:/'
      else
        test "$rc" -eq 0
        shasum -a 256 "$file" | cut -d' ' -f1
        xcrun vtool -show-build "$file" | grep -E 'platform|minos|sdk'
      fi
    done
  done
done
