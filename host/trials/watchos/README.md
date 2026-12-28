# Typed watch search trial

The watch driver admits boxes, text, buttons and nonsecure single-line search.
It reads the existing generated FieldHints row before exposing any editable
value, refuses unsupported field policy and secure or ordinary text fields,
and admits text/press input only for the corresponding mounted kind. This is
a trial reader, not full product or all watchOS role admission.

The native scene generator excludes UIKit-only text input conversion helpers
on watchOS, where canImport(UIKit) is true even though those APIs are unavailable.
The native row producer and generated ABI remain shared.

For a watchOS simulator toolchain with the target standard library installed:

```sh
make -f host/trials/watchos/Makefile simulator CARGO='cargo +nightly-2026-10-23' WATCH_BUILD_STD= entry=host/trials/watchos/Search.contract
```

The live proof was built with the same `--cfg exact_native` Rust archive and
generated native header, plus the five compiled fixture plans and
TypedSearchProof.swift. The proof executable is a separate watch app, not a
hidden test path in the ordinary UI. Use a unique bundle identifier when
installing it beside the ordinary trial. Its receipt is
Documents/search-proof.txt inside the simulator app container.

Observed on an Apple Watch SE 3 (40mm), watchOS 27.2 simulator: search, Unicode,
clear, stale or wrong-kind targets, password/plain field refusal, counter
state and style refusal passed. Native control rendering was captured.
Actual user keyboard interaction, Wawona product integration, physical devices,
full host-role catalogue and all other controls remain unqualified.
