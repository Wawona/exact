# 2026-12-24: Windows Machines detail controls

## Scope

Windows Machines detail uses native buttons, drop-down lists, and a multiline notes edit. Notes and session choices write through the machines store. Start stays unavailable.

This pass shares visual-style helpers across the Windows host: the system message font with a 14 px floor, Segoe MDL2 glyphs for Add, Edit, Pin, and Settings, `WM_CTLCOLOREDIT` colors for Notes, and `IAccPropServices` names for Open in, Decorations, Notes, Search, and Settings. Input and Graphics switches hide the painted checkbox on Windows so the native checkbox can show.

The sidebar tree keeps a paint snapshot so a forced redraw during sync still draws the machine rows. The tree tooltip maximum width is set to 360 px after the tooltip window exists.

## Left open

Server 2022 keeps Aero push buttons and combo boxes light in dark mode. WinUI 3 needs the Windows App SDK runtime, which this host does not load. Session Start stays disabled until an authenticated adapter is proven.
