# Native Linux GTK compile receipt and comparison fixture

Production source: `d946fd0c7c6e8265ad45c613d0bd9bc9bcce7400`.

`cargo check --locked -p exact-linux --features providers,script,wayland-desktop --lib`
completed with exit 0 in 6m56s. It compiled native GTK, AccessKit Unix and
direct Wayland host code. Two preexisting warnings remained.

Dependencies (signed Debian package closure): GTK 4.18.6, libadwaita 1.7.6.
Rust 1.100.1 (20ddd0171 2026-11-25).
Raw compiler log SHA-256:
`1590b4263ef6b0a205eb9893826c84e5c96960515f94a47b8ad3c66c3f0bb61e`.
Downloaded Debian package checksum-list SHA-256:
`072014865ca0af25c4ea980264de948d8751c4bfb72ec333638f85654ecae8ec`.

The new test-only `seeded_button_looks_match_stock_gtk_reference` fixture
mounts actual Contract controls beside independently constructed stock GTK
buttons. It asserts the stock frame and suggested-action class equivalence,
and when EXACT_LINUX_BUTTON_CAPTURE is set, captures the mapped GTK
widget tree via GSK on a real display. The fixture was authored after the
production compile; test compilation has since passed (see below), while
runtime remains pending. It is
not part of the 123 hostless tests already passed.

A hosted Weston headless-output run is required to execute the display
tests and obtain light/dark references. Local AF_UNIX socket creation
returns EPERM before bind. No native display, screenshot, product package,
product launch, client frame or hardware claim is made here.

## North Star behavioral parity: durable save failure remains blocked

This is a shared framework blocker, not a Linux-only appearance issue.
`engine/core-plan/src/state/hooks.rs` declares `RootSettings::save` with no
result. `state/settlement.rs` installs the accepted turn before invoking
that method. The Linux preferences adapter can reject an actual file write
while preserving the preceding file, but cannot report that failure to
the accepted Contract action through this interface. The Wawona app.ts
catalog operation can acknowledge its new encoded state before persistence
has succeeded. This is a source-level durability risk, not a reproduced
Linux product interaction.

The verified Linux private-storage tests establish file integrity and
reopen behavior, not failed-save navigation rollback or explicit optional
field clearing in the product. The macOS closeout's failed-pipe and
optional-tag receipts do not establish those Linux gates:
https://github.com/Wawona/Wawona/blob/1d60412135635341837a82720fd02f6baad29656/docs/evidence/exact3-025/HANDOFF.md

Next shared gate: an atomic durable transaction or typed durable operation
with an explicit failure result before accepting the related catalog,
override and navigation changes. Test deterministic injected write failure
before and after staging, preserve the previous readable file, report the
error without leaving the editor, cancel back to the previous committed
profile, and verify optional tag clear after a successful save and genuine
relaunch. Check multiple hosts using the same behavior contract rather than
creating a Linux-specific success stub. This gate remains open until actual
product interactions and persisted data are verified.

## Follow-up native test compilation and regression receipts

Candidate source: `8fe5afddb6dfd8d171fc210c00f75fcaee6f0c53`.

| Actual command | Result |
| --- | --- |
| `cargo test --locked -p exact-linux-api --features providers,script --lib vertical_chevrons_keep_stock_mapping_and_unmatched_roles_use_portable_paths` | Exit 0, 1/1 |
| `cargo test --locked -p exact-linux --features root-settings --lib root_settings` | Exit 0, 5/5 |
| `cargo check --locked -p exact-linux --features providers,script,wayland-desktop --tests` | Exit 0 after fixture repair, 5m10s; native lab and button checks compile |

The first native test compile correctly caught two E0063 omissions in
worker Channels test fixtures (row_program.rs and projection.rs). Both now
explicitly select no persistent settings scope for these intentionally
transient test workers. The production native --lib did not have this
error. The repaired full native test compilation passed.

Raw log SHA-256 values:
- Linux symbol API: `8ccb72502dd5c4ca7ae29ba8776631dbe108232bfb70b0439a1e493433494cc1`
- Root settings: `1ebe72b208479a46d5fe1da3d5e9b0e743c7fb34a2d48c254af289685e041b19`
- Native tests first refused: `edea4b527cb6defc896f7ac5c2239c80891063f063db40432203ef0fb35fcdd7`
- Native tests repaired: `c4bf57a073b9c08963147ee40d100d381cfc9f6736fce8ef599b33004dbe7ffc`

Hosted native GTK/Weston runtime proof (not yet completed):
https://github.com/Wawona/Wawona/actions/runs/51843751272

The run uses the repaired immutable source and the shared product closeout
`1d60412135635341837a82720fd02f6baad29656`. It reuses one native feature
set for every native test. A prior run was canceled after discovering the
fixture compile fault, rather than spending further runner time on a
known refusal. Runtime and screenshot proof still depend on actual results.
