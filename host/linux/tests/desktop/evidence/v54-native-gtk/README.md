# Native GTK comparison, v54 checkpoint

Run [51843751272](https://github.com/Wawona/Wawona/actions/runs/51843751272) passed real native GTK compile/link and actual GSK captures on Weston virtual Wayland output. The Exact and Wawona revisions, artifact hash, dimensions, test gates and limitations are pinned in manifest.json. The downloaded artifact's 26 members were independently hash-verified. The original capture PNGs are copied byte-for-byte, not redrawn; SHA256SUMS lists the full runner artifact's members, some of which remain only in the linked run.

## Actual stock control comparison

![Light: Exact left, stock GTK right](native-button-comparison-light.png)

![Dark: Exact left, stock GTK right](native-button-comparison-dark.png)

Actual controls share native GTK frame and suggested-action semantics; stock reference typography is smaller than Exact labels, so visual parity is not established. Search fixture below has genuine native search/clear affordances and selection, but stretches to the kiosk output rather than the requested 340×42 window. It is a control-interaction receipt, not a usable sidebar geometry reference.

![Light native search fixture](native-search-light.png)

![Dark native search fixture](native-search-dark.png)

The GTK accessibility-state test covers widget states, not external AT-SPI (GTK warned that the D-Bus session was unavailable). The actual v54 product check still refuses the original manifest; the diagnostic version is admitted. Real product SDK packaging separately reaches missing generated WaylandPresent implementation; Machines/Settings and real Wayland client launch, input, lifecycle, GPU and physical display remain unproved. No release or platform capability promotion.
