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
production compile and its test compilation/runtime are pending. It is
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
