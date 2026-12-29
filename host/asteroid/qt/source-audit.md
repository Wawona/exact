# Official AsteroidOS source audit

Snapshot: 2026-12-25 UTC. All 27 listed official repositories were cloned from their own repositories and inspected at the full commit SHA below. For each QML source file we surveyed use of native controls and interaction vocabulary; this is a static source inventory (not execution or a line-by-line security audit). It covers all in-scope official stock and example UI applications found in the organization repository inventory, not every third-party app in the community store. The build layer and native launcher/toolkit are included. License IDs below are GitHub repository metadata, not a review of every source-file license. No GPL app code was copied into Exact. Link to the separately distributed upstream native toolkit; resolve actual packaging/linking license obligations before release.

| Official repository (pinned source) | License metadata | QML files | Observed UI vocabulary |
|---|---|---:|---|
| [asteroid-helloworld](https://github.com/AsteroidOS/asteroid-helloworld/tree/5fd04b5d69ed8ca03c999bc05206f5307b7ba277) | GPL-3.0 | 1 | Application, Label |
| [qml-asteroid](https://github.com/AsteroidOS/qml-asteroid/tree/63bf89d77c8ab05a5296a32885f520256df65614) | LGPL-2.1 | 31 | Application, BorderGestureArea, DeviceSpecs, Dims, FlatMesh, Flickable, IconButton, Label, LayerStack, ListItem, ListView, MouseArea, PageHeader, Switch, TextField, Timer |
| [asteroid-launcher](https://github.com/AsteroidOS/asteroid-launcher/tree/7333a98e267aed22d341d62f7338e351a4d09b2c) | NOASSERTION | 45 | BorderGestureArea, Canvas, DeviceSpecs, Dims, FlatMesh, Flickable, IconButton, Label, LayerStack, ListView, MouseArea, PageHeader, TextField, Timer |
| [asteroid-settings](https://github.com/AsteroidOS/asteroid-settings/tree/20fd1bf46d0a35329b800b969fa638a11a2e15bc) | GPL-3.0 | 22 | Application, Button, DeviceSpecs, Dims, Flickable, IconButton, Label, LayerStack, ListItem, ListView, MouseArea, PageHeader, TextField, Timer |
| [asteroid-stopwatch](https://github.com/AsteroidOS/asteroid-stopwatch/tree/a07d0a6f30bd343c48b1554fdba606873e708c8a) | GPL-3.0 | 2 | Application, DeviceSpecs, Dims, Flickable, Label, ListView, MouseArea |
| [asteroid-calendar](https://github.com/AsteroidOS/asteroid-calendar/tree/02b78a66bb2c317212506f87197717b817e12afa) | GPL-3.0 | 3 | Application, DeviceSpecs, Dims, IconButton, Label, LayerStack, ListView, MouseArea, PageHeader, TextField |
| [asteroid-calculator](https://github.com/AsteroidOS/asteroid-calculator/tree/ca3241af839df6011b8e91d452cdef1e0c64fb98) | GPL-3.0 | 3 | Application, DeviceSpecs, Dims, Label, MouseArea |
| [asteroid-timer](https://github.com/AsteroidOS/asteroid-timer/tree/28d3fa8a664c3f8a03ec463fe8de648b4fbc34cc) | GPL-3.0 | 1 | Application, Dims, IconButton, Label, Timer |
| [asteroid-alarmclock](https://github.com/AsteroidOS/asteroid-alarmclock/tree/3247c71bd1ed1ac09ff0051353d93add53e3e248) | GPL-3.0 | 6 | Application, DeviceSpecs, Dims, IconButton, Label, LayerStack, ListView, MouseArea, PageHeader, Switch, Timer |
| [asteroid-weather](https://github.com/AsteroidOS/asteroid-weather/tree/814fa9996acb53062b6878661dae8280528aaf25) | GPL-3.0 | 1 | Application, Dims, Label, ListView |
| [asteroid-music](https://github.com/AsteroidOS/asteroid-music/tree/1087453140957314ef7ce20bb79250dd2509dd35) | GPL-3.0 | 1 | Application, DeviceSpecs, Dims, IconButton, Timer |
| [asteroid-gps-test](https://github.com/AsteroidOS/asteroid-gps-test/tree/991329e453854593094cea018f6412f7e2e654bd) | GPL-3.0 | 1 | Application, Label |
| [asteroid-compass](https://github.com/AsteroidOS/asteroid-compass/tree/6a5d229d3ffc960ab5369dd692b2b8e73e993d52) | GPL-3.0 | 1 | Application, Dims, Label |
| [asteroid-imu-test](https://github.com/AsteroidOS/asteroid-imu-test/tree/589f12b7fcfbe3777dd9820cdbe429a1131a1007) | GPL-3.0 | 1 | Application, Dims |
| [asteroid-hrm](https://github.com/AsteroidOS/asteroid-hrm/tree/cbf8d8c5316d819b46a03804a5c63c0fdfd2b2b0) | GPL-3.0 | 1 | Application, Canvas, DeviceSpecs, Dims, Label, Timer |
| [asteroid-camera](https://github.com/AsteroidOS/asteroid-camera/tree/53c3e636a4f71b05950d125b622cfd8876985fc9) | GPL-3.0 | 1 | Application |
| [asteroid-flashlight](https://github.com/AsteroidOS/asteroid-flashlight/tree/d8a01a6a38ff9d95411643f1a388af99a3f0c77d) | GPL-3.0 | 5 | Application, DeviceSpecs, Dims, Label, LayerStack, ListView, MouseArea, PageHeader, Timer |
| [asteroid-qmltester](https://github.com/AsteroidOS/asteroid-qmltester/tree/b397ebfa77025ddbf093fa4cbab7d5d218cc8624) | GPL-3.0 | 1 | Application, DeviceSpecs, Dims, Label, LayerStack, ListView, MouseArea, Timer |
| [asteroid-diamonds](https://github.com/AsteroidOS/asteroid-diamonds/tree/857f870dfaccb90c8c0fb4176788bf294b2e1ca8) | GPL-3.0 | 2 | Application, DeviceSpecs, Dims, Label, MouseArea, Timer |
| [asteroid-virtualkeyboard](https://github.com/AsteroidOS/asteroid-virtualkeyboard/tree/666743fc42eaa02b9f82155ff3aff3a40e0d45ac) | GPL-3.0 | 3 | Canvas, Dims, Flickable, IconButton, ListView, TextField, Timer |
| [asteroid-tap2ble](https://github.com/AsteroidOS/asteroid-tap2ble/tree/d5aef89f99b10086d1daeb0b72d2965156e60f9a) | GPL-3.0 | 0 | not a QML UI |
| [asteroid-health](https://github.com/AsteroidOS/asteroid-health/tree/c85390fb9dd643f9b58e73bf698833ed7727b89f) | GPL-3.0 | 18 | Application, DeviceSpecs, Dims, Flickable, IconButton, Label, LayerStack, ListItem, MouseArea, PageHeader, Timer |
| [asteroid-map](https://github.com/AsteroidOS/asteroid-map/tree/8263b2175843e83c32baee2eec5380559db2b735) | GPL-3.0 | 7 | Application, DeviceSpecs, Dims, Flickable, IconButton, Label, LayerStack, ListView, MouseArea, PageHeader, TextField |
| [asteroid-toolwatch](https://github.com/AsteroidOS/asteroid-toolwatch/tree/b26b94572eb2cb4a5e21f2249e9b577575bf8ee4) | GPL-3.0 | 5 | Application, Dims, Flickable, IconButton, Label, LayerStack, MouseArea, PageHeader |
| [watchface-playground](https://github.com/AsteroidOS/watchface-playground/tree/ab0e0216e245f40b8f91a88b3cebead6a75e86e0) | GPL-3.0 | 34 | Application, BorderGestureArea, DeviceSpecs, Dims, FlatMesh, Flickable, IconButton, Label, LayerStack, ListItem, ListView, MouseArea, PageHeader, Switch, TextField, Timer |
| [meta-asteroid](https://github.com/AsteroidOS/meta-asteroid/tree/dfa7d8588297c941f32fc532bc93c4b63a53f29b) | GPL-2.0 | 0 | not a QML UI |
| [asteroid](https://github.com/AsteroidOS/asteroid/tree/63c74974af00cbcab670340afd37a614c2600c9e) | GPL-2.0 | 0 | not a QML UI |

Total: 196 QML files surveyed.

The hello-world source demonstrates native Application/FlatMesh and Label; Settings and Health use drill-down list rows and LayerStack; Stopwatch uses ListView and swipes; calendar/alarm combine compact pages and picker controls; virtual keyboard is separate and not guaranteed on a specific watch. The launcher owns gestures and composition. DeviceSpecs reads round shape, flat-tire, burn-in, WLAN and speaker from the real machine configuration, rather than inferring capabilities from resolution. The source tree is evidence for the native toolkit API; no application was executed here.
