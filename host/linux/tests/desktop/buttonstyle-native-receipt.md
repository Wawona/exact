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
