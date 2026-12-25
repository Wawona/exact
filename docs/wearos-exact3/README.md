# Wear OS native host checkpoint 001

This is an incremental Exact 3 host change, not a claim that the wearable product ships. It targets the shared Android hybrid runtime at base `18f20985fd8dde5e3111e5fe5e55598e6483236e`. Wawona's North Star and all-targets vocabulary apply separately to native controls, UI, UX, input, rendering, packaging and protocol gates.

## Scope and limits

The existing Android host admits watches and exposes Wear OS identity, but treated a round display as a rectangular viewport. The default safe content path now takes the maximum of system window insets, reported display cutouts and a conservative circle-inscribed rectangular margin, rounded outward at device density. The native Android Configuration round flag, rather than a model-name guess, decides whether to use the circle. Non-round watches and phones retain their existing system insets. Cover mode still exposes the full viewport and passes insets to the contract. Explicitly reported occlusions are kept distinct from geometry; do not infer arbitrary cutout shapes or flat-tire hardware from a rectangle. A short-axis clipped synthetic shape is conservative only, not a supported physical device profile.

The square-safe fallback prevents clipping; it is not a substitute for transformed edge-aware scrolling on a round bezel. The next host checkpoint must use native Wear Compose Material 3 Expressive components and actual device metrics, including AppScaffold/TimeText, ScreenScaffold, TransformingLazyColumn and SurfaceTransformation, native Buttons/Cards, EdgeButton, rotary focus/scroll, swipe-to-dismiss back, adaptive font scale, surface/ambient lifecycle and OLED/battery-conscious design. Android remains a distinct adaptive Material 3 Expressive phone/tablet presentation; do not draw the watch layout on phones. There is no WebView requirement or OS screenshot masquerading as native rendering.

The existing Android page lifecycle still sets platform identity after opening the session. Fixing the pre-first-frame race requires passing watch identity through the session BootInputs before initial contract evaluation across JNI creation variants; this checkpoint only centralizes watch detection. No native Compose controls are added yet.

## Native reference provenance

Follow Google's [Wear design guidance](https://developer.android.com/design/ui/wear/guides/get-started), [quality tiers](https://developer.android.com/design/ui/wear/guides/foundations/quality-tiers), [list guidance](https://developer.android.com/training/wearables/compose/lists), [screen size guidance](https://developer.android.com/training/wearables/compose/screen-size) and [Material 3 migration](https://developer.android.com/training/wearables/compose/migrate-to-material3).

* Official Android [ComposeStarter source](https://github.com/android/wear-os-samples/tree/38242717a0b173bf7e1fd562e14277907056da91/ComposeStarter), pin `38242717a0b173bf7e1fd562e14277907056da91`. The original MainActivity uses AppScaffold, ScreenScaffold, TransformingLazyColumn, ListHeader, TitleCard, Button/ButtonGroup, EdgeButton and swipe back. Preserve its original screens; use the [32 upstream Robolectric goldens](https://github.com/android/wear-os-samples/tree/38242717a0b173bf7e1fd562e14277907056da91/ComposeStarter/app/src/test/screenshots) for small/large round and vendor/font variation comparisons, not device execution claims. Keep their license provenance intact; no upstream source/assets are copied into Exact.
* Community [Compose Wear Kit](https://github.com/halilozel1903/compose-wear-kit/tree/442256b57163573e3e33e5a6d1fbe2db15d16acc), MIT, pin `442256b57163573e3e33e5a6d1fbe2db15d16acc`. The project's published emulator [list screenshot](https://github.com/halilozel1903/compose-wear-kit/blob/442256b57163573e3e33e5a6d1fbe2db15d16acc/docs/screenshots/list.png) shows centered time/header, full-width center rows and attenuated edge rows. Its [stopwatch screenshot](https://github.com/halilozel1903/compose-wear-kit/blob/442256b57163573e3e33e5a6d1fbe2db15d16acc/docs/screenshots/stopwatch.png) shows circular progress, centered values, rounded action and curved text. These are external design references personally inspected, not captures of Exact.
* Community [Wear M3 catalog](https://github.com/yschimke/wear-m3-catalog/tree/fab80889e94288af87e015895c0f1e93d09204bb) is a supplemental preview catalog, not physical watch proof.

Pair each original official/reference screen with a corresponding unmodified Exact contract where applicable, pin both sources and record device identity, SDK/toolkit, density, screen shape and capture hashes. Do not equate geometric screenshots or previews with native interaction. The [inventory](demo-inventory.tsv) is generated from pinned Git tree entries and includes **every 263 app.contract source** (95 in apps/, including demo and app roots; 168 elsewhere, including fixtures). No row has been tested for Wear OS launch or interaction yet. Check/launch/interact independently, with explicit refusal when source requires capabilities the device lacks. Reconcile the inventory from each new base tree. Test representative native pairs first, then all compatible originals; do not edit demos to make their evidence pass.

## Local executable evidence

Kotlin JVM 2.3.0, JRE 21.0.13.1, Android platform API 36, on Linux. Actual WearViewport.kt and WearViewportTest.kt compiled against the installed android.jar and Java executed the standalone main:

```sh
kotlinc -jvm-target 17 -cp "$ANDROID_HOME/platforms/android-36/android.jar" \
  android/hybrid/app/src/main/java/exact/android/WearViewport.kt \
  android/hybrid/tests/jvm/WearViewportTest.kt -d /tmp/wear-viewport-tests.jar
java -cp "/tmp/wear-viewport-tests.jar:$ANDROID_HOME/platforms/android-36/android.jar:$KOTLIN_HOME/lib/kotlin-stdlib.jar" exact.android.WearViewportTest
```

* Exit 0: `Wear viewport: 11 profile/invalid-input cases passed`. Test artifact SHA256 `84729066b648c0f4fdc99be1a458112d14f5a4721eeb67d86e40922d5b55906f`; output SHA256 `f782e7e3ed0aeb5c2ccd6dbc3b1ebc120cc472bc6f3449fadd6af362c6ccce8f`. Coverage includes square/phone, small and large round watches, nonintegral density, synthetic shortened-axis profiles and invalid geometry.
* Mutation control: replacing the round inset with a zero result causes the same test to fail (exit 1, output SHA256 `bc36b61a35bdabd78192ac4e284b7e441992f6330aa833566fd44a15fd2d1162`).
* Actual changed native adapter `ExactWindowInsets.kt`, `WearViewport.kt` and original `WindowFont.kt` type-checked against the real Android API 36 jar: exit 0, artifact SHA256 `7c00e2a5350b1dabfe7c21dfe9f311733fc5a39aa0a14b52ed6e1211274750c4`. Changed page lifecycle also compiled with original owner/wake/screen lifecycle classes and the original FieldSettlement interface extracted verbatim: exit 0, artifact SHA256 `f24e86548084dabd525076b635d24e79940196f1bcd7a53c00c537e524152ba3`. These are bounded native API type checks, not a full APK build.
* The regression is wired into the existing JVM suite. Whole suite not run. No uploaded APK, native screenshot, actual emulator, physical display, native Material 3 control, QML/desktop mock or product Wayland frame is claimed.

## Next verification

The current Linux worker has no `/dev/kvm`, adb or Wear emulator image. Android SDK API 36 and Kotlin are available, but shared disk budget prevents downloading a full image without starving concurrent jobs. Use a reproducibly pinned Wear emulator on a suitable host; stock and Exact captures must run on the same actual emulator serial with matched screen size/density, round shape, font scale, user state and theme. Exercise small and large round profiles, rectangular profiles only when the SDK/device actually provides them, and reported cutouts independently. Capture scroll transformations, rotary movement, accessibility, back, gestures, keyboard where supported, lifecycle, frame/surface, and power. Native screenshot and interaction verification, packaging, Wawona Machines/Settings and authenticated bridge client frame/input remain open. Full device and protocol support must not be promoted until North Star evidence exists.
