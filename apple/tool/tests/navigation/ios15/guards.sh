#!/bin/bash
set -euo pipefail
out=$1
mkdir -p "$out"
sed '/^#endif$/q' apple/swift/ModalPresent.swift > "$out/Guard.swift"
grep -q 'class GuardedNavigationController' "$out/Guard.swift"
for sdk in iphonesimulator iphoneos; do
  suffix=''
  if [[ $sdk == iphonesimulator ]]; then suffix=-simulator; fi
  for v in 15.0 16.0; do
    file="$out/$sdk-$v-guard"
    rc=0
    xcrun --sdk "$sdk" swiftc -parse-as-library -emit-library -j 1 -swift-version 5 -target "arm64-apple-ios$v$suffix" -sdk "$(xcrun --sdk "$sdk" --show-sdk-path)" -module-cache-path "$out/modules" -D BACK_GUARDS "$out/Guard.swift" apple/swift/GestureScroll.swift -o "$file" || rc=$?
    echo "$sdk $v guard exit $rc"
    test "$rc" -eq 0
    shasum -a 256 "$file" | cut -d' ' -f1
    xcrun vtool -show-build "$file" | grep -E 'platform|minos|sdk'
  done
done
