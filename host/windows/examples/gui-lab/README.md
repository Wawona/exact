# Win32 Machines GUI lab

Standalone Rust Win32 window. It does not load the Exact runtime, Wawona, or a webview.

```
cargo build --release
cargo run --release -- --width 1024 --height 728
cargo run --release -- list --width 1024 --height 728
```

The default sidebar is a `SysTreeView32` with custom-drawn rows. Pass `list` to use a grouped `SysListView32`.

The lab uses the Common Controls 6 manifest, `InitCommonControlsEx`, Per-Monitor V2 DPI, the system message font, and Segoe MDL2 Assets. Server 2022 does not ship Segoe Fluent Icons, WinUI 3, or a DWM system backdrop.
