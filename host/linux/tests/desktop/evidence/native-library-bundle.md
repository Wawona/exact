# Native Linux provider library bundle candidate

A native product owns its shared objects; the generic Exact Linux builder
accepts explicit contained inputs, not arbitrary linker arguments:

```json
{
  "host": {
    "linux": {
      "nativeLibraries": [
        {"file": "native/libexample.so", "sha256": "<64 lowercase SHA-256 hex digits>"}
      ]
    }
  }
}
```

The actual shared object must exist in the app directory, be a bounded
regular little-endian ELF64 input for the native Linux host, and match its
declared hash. No traversal, symlink, guessed external system prefix,
duplicate basename or foreign architecture is admitted. The library bytes
join the provider identity. Staging preserves unchanged compiler inputs.
Only the root provider gets a fixed library search path and bundle-relative
RPATH; all dependency Cargo fingerprints are unaffected by the library
path. The original exact root compiler dep-info closure is still checked.

Portable bundles include the actual library under `lib/`; verification
executes the packaged binary without developer-shell loader overrides.
Release Debian packaging, signed updates and collections explicitly refuse
these app-owned native libraries until runtime dependency closure is proved.

## Actual test

Rust 1.100.1, native x86_64 Linux, real GCC/system linker. An isolated
locked harness compiled the actual provider workspace/library modules and
the exact provider root regression functions. All 32 external dependency
identities/checksums matched the Exact root lock. Five tests passed.
The real C fixture exports one function returning 9. The actual provider
Rust executable linked the fixture library, a relocated bundle executed
and printed 9, and removing the bundled library caused loading to fail
while the original staged library still existed. Hash, traversal, symlink,
foreign-architecture and strict compiler input rejection tests passed.

Final actual root compiler/link wall observations: cold 530ms (not fresh),
no-op 44ms (fresh), changed 214ms (not fresh), repeated 23ms (fresh).
These are small controlled fixture results, not Wawona product timings.
The prior immutable hosted full CLI candidate passed the same incremental
gate at cold 168ms, no-op 9ms, changed 78ms and repeat 9ms.

Recheck the actual full CLI:
```sh
cargo test --locked -p exact-cli --lib seeded_native_library_ -- --nocapture
cargo test --locked -p exact-cli --lib seeded_provider_incremental_compile_and_direct_input_closure -- --nocapture
cargo test --locked -p exact-cli --lib seeded_staging_ -- --nocapture
```

This is a genuine generic dynamic-library link and loader qualification;
Wawona's actual libwawona.so, generated WaylandPresent implementation,
product launch, client presentation, input and physical hardware gates
remain independently required.
