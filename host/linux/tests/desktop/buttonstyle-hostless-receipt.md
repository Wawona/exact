# Native Linux button appearance: hostless proof

Source candidate: `d946fd0c7c6e8265ad45c613d0bd9bc9bcce7400`
Shared framework parent: `75bdb420d9406ffa33b0328dfd855e8c7a7094ab`
Rust: `rustc 1.100.1 (20ddd0171 2026-11-25)`

- `cargo test --locked -p exact-linux --test desktop native_button_style`: exit 0; two passed, zero failed, 121 filtered. Clean compilation took 15m31s.
- `cargo test --locked -p exact-linux --test desktop`: exit 0; 123 passed, zero failed, zero ignored (1.92s).
- `cargo test --locked -p exact-schema reorder_chevrons_have_distinct_vertical_native_roles`: exit 0; one passed, zero failed.
- Desktop test executable SHA-256: `3436190896b3b9245464515b4026ea2a15282082c118903170cfba5e2db066c2`
- Original focused command log SHA-256: `098d0b48deab8cfe60a7316811e374d1ed7da77ad4335fb9e79a88ca519b82b4`
- Original full command log SHA-256: `3d8c9d7361369c0e033e1cc5d9dc861634676684b4ce98034aaef93cbcee87c3`

The scope is Contract admission and actual shared hostless engine metadata.
The tests admit authored default/flat/prominent stock GTK looks and decline
unsupported soft/glass styles. Dynamic closed style changes carry the
requested appearance without creating toggle metadata.

Native GTK compilation, direct Wayland fallback tests, GTK widgets under a
real display, actual Wawona product check, product package, client pixels,
native input and hardware verification are separate gates. They are not
claimed here. The local environment refuses AF_UNIX socket creation
with EPERM, before bind. No screenshot is claimed.
