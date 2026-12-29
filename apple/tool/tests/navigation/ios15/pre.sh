#!/bin/bash
set -eu
out=$1
v=$2
sdk=$3
mkdir -p "$out"
suffix=''
if [[ $sdk == iphonesimulator ]]; then suffix=-simulator; fi
python3 - "$out/Animation.swift" <<'PY'
from pathlib import Path
import sys
s=Path("apple/swift/Applier.swift").read_text().split("#if NAVIGATION || ALERTS\n",1)[1].split("\n#endif\nfinal class SessionView:",1)[0]
Path(sys.argv[1]).write_text("import UIKit\n\n"+s+"\n")
PY
xcrun --sdk "$sdk" swiftc -parse-as-library -sdk "$(xcrun --sdk "$sdk" --show-sdk-path)" -target "arm64-apple-ios$v$suffix" -swift-version 5 -j 1 -whole-module-optimization -module-cache-path "$out/modules" -D NAV_CHROME -D BACK_GUARDS -D NATIVE_HINTS -D VIEWPORT apple/swift/{Navigation,Chrome,ModalPresent}.swift apple/tool/tests/navigation/{PrePushAndInsetProbe,BackTransition}.swift apple/swift/SplitHost.swift "$out/Animation.swift" -o "$out/$sdk-$v"
