# Current item admission checkpoint

`aria-current` marks the current item in a set. It is independent of selection, pressed state and focus. The native GTK accessible API has no exact current-item state. GTK and direct Wayland AccessKit therefore project its value to an accessible description, preserving other role descriptions and clearing the current-item annotation when state changes. This is not a claim of native AT-SPI `current` attribute or screen reader equivalence.

References: [WAI-ARIA current](https://www.w3.org/TR/wai-aria/#aria-current), [GTK accessibility](https://docs.gtk.org/gtk4/section-accessibility.html).

Commands to verify this revision:

```sh
cargo test --locked -p exact-linux --test desktop current_item
cargo test --locked -p exact-linux --features desktop --lib seeded_current_description_does_not_conflate_selection
cargo check --locked -p exact-linux --features providers,script,wayland-desktop --lib
GDK_BACKEND=wayland cargo test --locked -p exact-linux --features desktop --lib seeded_current_description_clears_the_same_native_control -- --ignored --nocapture
```

Local build receipt, 2026-12-25: rustc 1.100.1, x86_64 Linux 6.18.64, stock Debian Trixie GTK 4.18.6 and libadwaita 1.7.6. Hostless test compilation started from clean dependencies but was interrupted (130) during dependency compilation to protect a shared disk from exhaustion. No test passed or failed yet for these changes. The historical product diagnostic `unsupported Linux property AccessibilityCurrent` is from Wawona PR #258 pin `92c22d2bab434852765c6ba9c2d3f196e26440c1`; it has not been rerun against this revision.

Native display check: stock Weston 14.0.2 loaded the headless Pixman renderer, then failed `fatal: failed to add socket: No such file or directory`; `weston-simple-shm` could not connect (134). Independent Python `socket.socket(AF_UNIX, SOCK_STREAM)` failed with `PermissionError: [Errno 1] Operation not permitted` even in the permitted command environment, before bind. Real native GUI, product Wayland client presentation and user interaction remain unverified. No screenshot is promoted to native evidence.

Product SDK linking and the actual WaylandPresent provider need separate proof. Do not advance the product framework pin or public North Star ledger until actual product Contract admission and native host checks run.
