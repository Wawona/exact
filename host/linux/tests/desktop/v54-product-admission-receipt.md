# Linux shared v54 product admission and SDK handoff

Exact candidate source: `8fe5afddb6dfd8d171fc210c00f75fcaee6f0c53`
(shared Exact #2 `75bdb420d9406ffa33b0328dfd855e8c7a7094ab` is an ancestor).
Actual Wawona closeout: `1d60412135635341837a82720fd02f6baad29656`.
The Wawona product pin is **not advanced** by these checks.

Actual CLI built with `cargo build --locked -p exact-cli --bin exact`
(exit 0 after restoring the pinned wasm32-unknown-unknown toolchain).
Executable SHA-256:
`15bb561cb9a14d6c6897cb9248651c09c371bf423e70fa1d5306fa7654f15a7e`.

## Actual product Contract

Command: `exact check linux <app-directory>/app.contract --json`,
using TypeScript 7.0.2 and esbuild 0.28.2 as pinned by Exact.

| Input | Exit | Actual verdict | Findings |
| --- | --- | --- | --- |
| v53 immutable product, e34b8c6a | 1 | findings | 1 error, 5 warnings |
| v53 diagnostic variant | 0 | pass | 0 errors, 5 warnings |
| v54 immutable product, 1d604121 | 1 | findings | 1 error, 5 warnings |
| v54 diagnostic variant | 0 | pass | 0 errors, 5 warnings |

The immutable product's single error is explicit host store selection:
"Declare host.linux.store to use store.rs." The diagnostic copy selects
the authoritative app.ts with `host.linux.store=false` and substitutes
the four rotated forward-chevron images with portable up-chevron and
canonical chevron-down roles. These are the only semantic differences.
The original shared product checkout was not changed. The native Linux
button-style gate is now passed by the actual full product Contract.

Original v54 Contract SHA-256:
`2f66e28e1085d5c412fca6fdebd6d0a6e03f0d55f05173cb5ecf8bfdba95f1ef`.
Diagnostic v54 Contract SHA-256:
`a23240b68ba5522d558ccdc9b4687172a91e77e02c20c2f372ccda0db1862137`.
Original manifest SHA-256:
`d5c79632c9209a100df6aebe031ce28733b49cd979e6d89ccb2ae1d8a5a832cf`.
Diagnostic manifest SHA-256:
`b87ae0c846e3e081f4a3c9115f7758e8d5ce1aad24df74b589819418e03fa9e7`.

The five warnings remain open quality findings: four absolute text width
or max-width constraints can overrun under increased font size, and accent
color cannot tint the stock native select as authored. This is admission,
not product UX, packaging, launch, frame, input or hardware verification.

Raw check receipt SHA-256:
- v53 original: `d11744d8c1eb75358b7eebf703c2e293fd0a7886b7393d33116aab1a83144c8c`
- v53 diagnostic: `c5948dca0f179721653c02b41848f68aacff226653754fb43874248fa69f71e5`
- v54 original: `74269f90d346c51ccecf0523e0e13d3dd66b95d32bccac86cf820dfc71ac2cfd`
- v54 diagnostic: `9ccb72ad7bb5e06c7eb0d6d32fdf432281390f18b7c460c6d087c6e0ee8dd4d7`

## Actual Linux package planning and first build

`exact build linux --plan --json` exit 0; reports `local-cargo`
runner `exact-linux-provider`, protocol `rust-module-script-v1` and
GTK >=4.14 packaging dependencies. Planning is not a package.
The actual `exact build linux --out <fresh-directory> --json` returned
exit 1: missing `linux-sdk/script-Provider.lock`. No package is claimed.

The standalone SDK distribution barrier was reproduced and recovered:
archive the immutable framework source, materialize the 50 safe in-tree
file links, derive the standalone manifest from
`cli/src/ops/linux/providers.rs` (features providers, desktop, script),
start with the exact workspace Cargo.lock and run
`cargo metadata --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu`.
Validate with `cargo metadata --locked --offline` and compare package
name/version/source/checksum. Standalone closure: 221 packages; workspace
852; only the generated local exact-linux-provider package was added.
No external dependency version/source/checksum drift.

Generated script-Provider.lock SHA-256:
`0f183268c99c850b75a70d40e15ddb765d9ca642f9dd2c5f65ce9faaeb1b604a`.
First package plan receipt SHA-256:
`fb99e57fec3540d1131c2cc917cd6accc42fc9890dd037ca848c007979bbf010`.
First real build receipt SHA-256:
`2513dae959220c0c920de93c1779e3489f9bc465a803af2a531d0d862336acf4`.

The real package retry with the restored standalone SDK reached generated
native provider compilation. See the following receipt. The Wawona Linux local/wawona-present provider still needs a genuine
generated native view implementation and reproducible compositor library
link; the current status_message function is not a compositor.
No native launch or client pixels are claimed.

## All Exact demo entry checks

Actual Linux CLI checked every one of the 95 app.contract demo entry points:
79 pass, 16 refused, 0 timeout, 0 unclassified. See
[the per-demo admission inventory](demo-admission-v54.json).
The impacted duo-lab entry specifically refuses unrelated
RespectsSystemMinimumLayoutMargins (44 warnings, 1 error). Web-only fixtures
are not inferred to be portable; the full list records each actual refusal.
No demo screenshot or native launch is inferred from admission.

Native GTK compile, test compilation, full hostless regression and
durable-save limits are documented separately:
[hostless receipt](buttonstyle-hostless-receipt.md),
[native receipt and North Star blocker](buttonstyle-native-receipt.md).
Hosted native display proof is pending:
https://github.com/Wawona/Wawona/actions/runs/51843751272

## Real package retry: generated native provider is the current gate

The actual canonical package build repeated with the verified standalone
SDK lock and signed Debian GTK development sysroot. It compiled 213 package
entries including the exact-linux host and the generated
exact-linux-provider binary. The previous SDK lock failure is resolved.
It returned exit 1 with exactly one Rust compilation error:

```text
error[E0432]: unresolved import super::super::implementation::WaylandPresent
src/provider0/api.rs:9:9
no WaylandPresent in provider0::implementation
```

Raw real SDK-backed package log SHA-256:
`299e8e50e97959c9d8b035ee185fb0aa3f28ad4b6ee92fe27bb6bc6b185ae6cc`.
The native API was separately generated using the compiled exact-module-schema
library with the same actual Wawona module: SHA-256
`c5326c5d6b38b56eb41004817e128bf2ff4fb1f3b4d68e282fd1ebfb68776f9e`.
It requires WaylandPresent's new(Events), widget() -> gtk::Widget, and
update(Props). The product's Linux implementation currently only exports
status_message. Do not add a dummy view to suppress this real error.

The next package checkpoint is a reproducible app-native library closure
and genuine typed view connected to Wawona's actual Rust core and session
lifecycle. Exact's provider staging removes arbitrary RUSTFLAGS and only
links its checked SDK sources; a general explicit pinned native library
input must be source-identified and packaged safely, not injected through
unverified host lookup. Then demonstrate real client pixels, input and
native toplevel/decorations on an actual Linux display.

## Shared product override atomicity blocker

The exact current shared v54 Wawona Contract assigns the persisted socket,
host, port, user, touch, emulation, graphics, scale, launch and decoration
override arrays before sending machineProfilePut in saveProfile. Its
failure handler only sets machinesNotice. Source reference:
https://github.com/Wawona/Wawona/blob/1d60412135635341837a82720fd02f6baad29656/apps/wawona-exact3/app.contract#L650-L680

The deleteMachine action similarly removes profile-related state before
machineProfileDelete acknowledges. These are source-level acceptance
risks. Existing macOS closeout probes remain valid for the exact tested
assertions; do not interpret them as all-override or disk-error proof.
A distinct shared product checkpoint must stage a complete pending mutation
and apply catalog, override and route changes only after successful reply,
then use a genuine durability result rather than a pure encoded-state ack.
Test failure preservation and successful persisted reopen for all relevant
fields in the shared Contract; no Linux-only duplicate or weaker test.
