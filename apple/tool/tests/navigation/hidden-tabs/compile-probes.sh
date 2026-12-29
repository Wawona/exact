#!/bin/bash
# Compile the same navigation fixture with and without inherited accessibility.
set -euo pipefail
out=${1:?output directory required}
mkdir -p "$out"
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
for mode in hidden base status; do
  flags=(-D NAVIGATION -D NAV_CHROME -D ACCESSIBILITY)
  case "$mode" in
    hidden) flags+=(-D ACCESSIBILITY_HIDDEN) ;;
    status) flags+=(-D STATUS_ANNOUNCEMENTS -D STATUS_OBSERVATION) ;;
  esac
  xcrun --sdk iphonesimulator swiftc -parse-as-library -swift-version 5 \
    -module-cache-path "$out/modules" -target arm64-apple-ios16.0-simulator -sdk "$sdk" \
    "${flags[@]}" apple/swift/{ApplierApply,Chrome,ChromeReadout,Accessibility,ChromeBadge,NoTestIdentifiers}.swift \
    apple/tool/tests/navigation/ReadoutApplierProbe.swift -o "$out/readout-$mode"
  shasum -a 256 "$out/readout-$mode"
done
