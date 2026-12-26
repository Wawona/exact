# Wear Material 3 Expressive reference (candidate)

This Exact Contract uses a native Android provider of genuine Wear Compose
Material 3 controls. The Contract holds the routes, text and action events.
The provider does not implement a second application state machine. It
contains no web view, static drawing substitute or hardcoded product data.
The two screens are deliberately comparable to the greeting and initial list
in the official Android ComposeStarter reference, pinned at
`38242717a0b173bf7e1fd562e14277907056da91`. The reference is independently
built and never modified.

The provider uses native ComposeView, MaterialTheme dynamic colors,
AppScaffold, ScreenScaffold, EdgeButton and TransformingLazyColumn,
rather than imitating these controls in the generic Canvas painter.
The app opts into full viewport so the actual Wear scaffold accounts
for round display boundaries, native status/time and edge button geometry.
No keyboard, pointer, or physical watch capability is inferred from size.

This is a *candidate* awaiting compilation and SDK admission. Existing
Exact Android SDK staging requires an immutable Gradle lockfile and strict
dependency verification metadata; the first hosted run discovers candidate
locks and AAR contributions. No manifest or consumer rules are removed to
make a package pass. The generated lock is not accepted until checked and
committed; actual Exact Contract check, native APK build, signed x86_64
emulator capture, stock and Exact action/list/back proof remain required.
The app implements the first three list sections, not all of the stock
sample's button group/dialog. It is not a full sample equivalence claim.

References:
- https://github.com/android/wear-os-samples/tree/38242717a0b173bf7e1fd562e14277907056da91/ComposeStarter
- https://developer.android.com/codelabs/compose-for-wear-os
- https://developer.android.com/training/wearables/compose/migrate-to-material3
- https://developer.android.com/reference/kotlin/androidx/wear/compose/material3/ScreenScaffold.composable

Version pins match the stock project's Wear Compose 1.6.0, Android Gradle
Plugin 9.1.0, Kotlin Compose compiler 2.3.20, Compose BOM 2026.03.01,
Gradle 9.4.1, Android SDK 36. The shared Android host's existing ABI and
Kotlin runtime checks must remain strict.
