# Community AsteroidOS UI references

Discovery: the official [Applications guide](https://wiki.asteroidos.org/index.php/Applications), [Application list](https://wiki.asteroidos.org/index.php/Application_list), and [community packaging layer](https://github.com/AsteroidOS/meta-asteroid-community/tree/f6772e5ddcf666c15186f867bee589af3ef3debc). The wiki lists eight community entries: unofficial watchfaces, Blaster, Dodger, Health, Map, QMLTester, Skedaddle and Weatherfetch. Health and Map were already inspected in [official source audit](source-audit.md). The other six are cloned here. The original community QMLTester has the same source commit as the official fork. Additional native applications were located in the current community layer, fetched at exact recipe-pinned commits, and separately surveyed. Non-native general Linux game ports are not native wearable UI oracles.

| Source repository (actual inspected revision) | License evidence | QML files | Native vocabulary observed |
|---|---|---:|---|
| [beroset/asteroid-weatherfetch](https://github.com/beroset/asteroid-weatherfetch/tree/70044bb4904d22f521fa7eb7448d5007bd863f97) | GPL-3.0 license file observed | 2 | Application, Dims, Flickable, IconButton, Label, LayerStack, ListView, MouseArea, PageHeader, TextField |
| [beroset/asteroid-skedaddle](https://github.com/beroset/asteroid-skedaddle/tree/f5620c7b0c6f7ca06e2ee483ed2a0377204b6682) | GPL-3.0 license file observed | 4 | Application, CircularSpinner, IconButton, Label, LabeledSwitch, LayerStack, Timer |
| [MagneFire/asteroid-qmltester](https://github.com/MagneFire/asteroid-qmltester/tree/b397ebfa77025ddbf093fa4cbab7d5d218cc8624) | GPL-3.0 license file observed | 1 | Application, DeviceSpecs, Dims, Label, LayerStack, ListView, MouseArea, Timer |
| [eLtMosen/asteroid-dodger](https://github.com/eLtMosen/asteroid-dodger/tree/9643d40db9c609a006ed89a87dc1afd907492af1) | GPL-3.0 license file observed | 6 | Dims, Label, ListView, MouseArea, OptionCycler, Timer |
| [eLtMosen/asteroid-blaster](https://github.com/eLtMosen/asteroid-blaster/tree/7947938807d5de4ea7cb918b0241377aac9d3216) | GPL-3.0 license file observed | 5 | Dims, MouseArea, Timer |
| [AsteroidOS/unofficial-watchfaces](https://github.com/AsteroidOS/unofficial-watchfaces/tree/9e3098a12e8e1c9d3a75d1d69ecf7bf154b680ca) | mixed asset-specific; no blanket SPDX assertion | 106 | Button, Canvas, DeviceSpecs, Dims, Label, ListView, MouseArea, Slider, Switch, Timer |
| [AsteroidOS/meta-asteroid-community](https://github.com/AsteroidOS/meta-asteroid-community/tree/f6772e5ddcf666c15186f867bee589af3ef3debc) | recipe-specific | 0 | not a QML UI |
| [moWerk/asteroid-shopper](https://github.com/moWerk/asteroid-shopper/tree/c0eea7e655611d060071fa213a64fa03f03de0ff) | GPL-3.0 license file observed | 5 | Application, DeviceSpecs, Dims, Flickable, IconButton, Label, LayerStack, ListView, Marquee, MouseArea, OptionCycler, PageHeader, RemorseTimer, TextField, Timer |
| [moWerk/asteroid-beatfork](https://github.com/moWerk/asteroid-beatfork/tree/e3fbc5dd6da40868e0f338c9a0d3f6e877afca25) | GPL-3.0 license file observed | 4 | Application, CircularSpinner, DeviceSpecs, Dims, Flickable, Label, ListView, MouseArea, PageHeader, Timer |
| [moWerk/asteroid-horizon](https://github.com/moWerk/asteroid-horizon/tree/3339b36ab549e11949f3399e49ced07e1035ee96) | GPL-3.0 license file observed | 3 | Application, Dims, Label, MouseArea, OptionCycler, Timer |
| [moWerk/asteroid-pulsar](https://github.com/moWerk/asteroid-pulsar/tree/a7b9339bc6ba882ec0717a45e2edddc1e304cd84) | GPL-3.0 license file observed | 2 | Application, DeviceSpecs, Dims, Label, MouseArea, PageHeader, Timer |
| [moWerk/asteroid-heliograph](https://github.com/moWerk/asteroid-heliograph/tree/612fd6b1e9229cbacb5f724bc21e239cd034f632) | GPL-3.0 license file observed | 4 | Application, DeviceSpecs, Dims, Label, MouseArea, OptionCycler, PageHeader, Timer |
| [moWerk/asteroid-touchdown](https://github.com/moWerk/asteroid-touchdown/tree/52fcb8ee61edd890089d517cf2f580c992c12a52) | GPL-3.0 license file observed | 7 | Application, Dims, Label, ListView, MouseArea, OptionCycler, Timer |
| [moWerk/asteroid-meteormatch](https://github.com/moWerk/asteroid-meteormatch/tree/3a597047d1e4021d8eddf715e4c6e110c04080d1) | GPL-3.0 license file observed | 3 | Application, Dims, Label, MouseArea, Timer |
| [Snoarlax/asteroid-hack](https://github.com/Snoarlax/asteroid-hack/tree/b2af485c78e26e18e950e3e064584b0765c163e5) | GPL-3.0 license file observed | 5 | Application, DeviceSpecs, Dims, Flickable, Label, LayerStack, ListItem, MouseArea, PageHeader |
| [moWerk/benchymark](https://github.com/moWerk/benchymark/tree/11e90920e76e6c62fe1076d4c3927b81b1154e96) | GPL-3.0-or-later (recipe) | 13 | Application, FlatMesh, MouseArea, Timer |

Community audit: 16 repositories, 170 QML files surveyed (one duplicate QMLTester revision from the official audit; community-layer recipe files are separate). Source-token survey is not execution or license certification. No source, assets or screenshots were copied into Exact.

## Actual reference images reviewed

These are genuine upstream files, not images of Exact or Wawona. Their device OS/firmware versions were not independently established. They are useful design examples and not benchmark artifacts.

- [Skedaddle, round 400 × 400](https://github.com/beroset/asteroid-skedaddle/blob/f5620c7b0c6f7ca06e2ee483ed2a0377204b6682/screenshot.jpg): a dark blue native mesh, prominent centered distance/time, large play/settings icons, sparse status values and a bottom action. Use the hierarchy and direct action affordances for watch-sized machine status; avoid cramming full desktop inspectors into the viewport.
- Weatherfetch [top](https://github.com/beroset/asteroid-weatherfetch/blob/70044bb4904d22f521fa7eb7448d5007bd863f97/screenshot20250131_145414.jpg) and [scrolled](https://github.com/beroset/asteroid-weatherfetch/blob/70044bb4904d22f521fa7eb7448d5007bd863f97/screenshot20250131_145515.jpg), round 400 × 400: large native outline glyphs and label/action arrangement on a brown mesh; the bright white table rows and clipped text at the top illustrate pitfalls to avoid, not a standard to copy.
- Heliograph [reference 1](https://github.com/user-attachments/assets/8dca63bb-8d0a-435a-8e39-efda23f1d08e) and [reference 2](https://github.com/user-attachments/assets/0a5bd018-4f57-43c8-af13-07426617e796), round 400 × 400, linked in the [pinned README](https://github.com/moWerk/asteroid-heliograph/tree/612fd6b1e9229cbacb5f724bc21e239cd034f632): strong dark/white contrast, central message focus and concise heading. Favor clear text and unambiguous controls instead of visual density.

## Design synthesis, not copy-and-paste

- The [official Quick Start Guide](https://wiki.asteroidos.org/index.php/Quick_Start_Guide#Navigating_the_UI) assigns left edge to back and top edge to closing the app. Exact must pass those lifecycle/navigation gestures through the shared route model and native launcher, not invent desktop window chrome or intercept the OS gesture.
- QMLTester explicitly accounts for round screen curvature when positioning list text. Its middle-of-row calculation is only a useful visual reference: Exact's conservative full-band safe span protects the whole control, including touch area and label, for round, flat-tire, rectangular and square displays. Native toolkit DeviceSpecs/Dims still own actual device metrics.
- Shopper's list, category pages, swipe navigation, check controls and remorse timer inform machine organization, configuration and destructive-action confirmation. Navigation belongs to shared Contract routes; native LayerStack should project them, not own a second route stack.
- Beatfork emphasizes swipeable peer pages and a large centered readout. Horizon and games use tilt *when a sensor is available*. The compositor must not equate a watch with accelerometer, speaker, rotary encoder, multitouch, keyboard or GPU support. Machine capabilities are verified, not guessed.
- Skedaddle's tracking mode deliberately keeps the display active for a specific use case. Wawona should instead suspend unnecessary work while idle/hidden, maintain state on resume and request sustained display/connection only under an explicit supported active-session policy. Never infer this behavior from a screen capture.
- Calculator adapts to round and rectangular displays per the official guide. Official qml-asteroid Application itself handles the flat-tire bottom margin through DeviceSpecs; no actual square or flat-tire community UI was run here. Use all three shapes in the next emulator/device capture matrix, do not claim parity today.

## Concrete Exact 3 mapping

| Contract semantic | Real qml-asteroid target | Checkpoint |
|---|---|---|
| Machine/navigation list row | ListItem, stock icon, native label | ExactActionRow.qml; typed node/generation event; reference fixture; native execution blocked |
| Settings command/action | LabeledActionButton, right-hand glyph | ExactCommandRow.qml; typed event; fixture; native execution blocked |
| Boolean preference | LabeledSwitch, native checkbox visuals | ExactSwitchRow.qml; plan-owned value, native request event and accessibility; fixture; native execution blocked |
| Page title/list navigation | PageHeader, LayerStack, native Flickable/ListView | Lab title and scrolling only; route projection pending |
| Choice/int/edit text | OptionCycler, IntSelector, TextField/HandWritingKeyboard if available | Pending native projection and real input verification |
| Session surface | Actual compositor buffer through host-native Qt presentation | Product integration pending, no UI texture workaround |
| Back/close/display lifecycle | Native border gestures and launcher events | Pending, shared route and session state must remain consistent |

On-device reference acceptance: compare same image/toolkit and logical dimensions, inspect start/focus/stop and settings affordances, invoke controls by touch and accessible action, swipe between pages and back/close, test empty/loading/disconnected/unsupported states, scroll without clipping, then suspend/resume and measure idle/frame behavior. Actual product screenshot proof is still required.
