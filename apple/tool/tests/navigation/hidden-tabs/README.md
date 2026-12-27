# UIKit hidden tabs

Xcode 27.3 (27C47), simulator SDK 27.3. The text files are Xcode test
summaries. JSON records selected Xcode result fields, source revisions and
full local console hashes. The first cold run on each device exceeded the
test service's 60 second limit. Only completed runs count. No screenshots
or Wawona product runs are represented here.

The existing ReadoutApplierProbe uses UIKit with fixture scene records.
The test calls the production revision, chrome and accessibility passes.
It checks UIView hit testing and accessibilityElementsHidden directly.
It does not exercise VoiceOver, physical touch or the layer-only paint path.

## Reproduce

On a Mac with CoreSimulator access, run the existing broader probe from Exact.

    CARGO_BUILD_JOBS=1 cargo test -p exact-apple-tool --test navigation readouts::readout_applier_lifecycle_and_refuses_seeds -- --ignored --exact

For the focused runs here, use an isolated copy of Tests/ios-xcuitest from
Wawona d1d2ed6839feaa6a1299ac4eb63fc5b766ccf3f1. Add these apple/swift
sources to the WawonaProductUITests target in that copy.

- ApplierApply.swift
- Chrome.swift
- ChromeReadout.swift
- Accessibility.swift
- ChromeBadge.swift
- NoTestIdentifiers.swift

Define NAVIGATION, NAV_CHROME, ACCESSIBILITY and ACCESSIBILITY_HIDDEN.
Replace the test source in the copy with the contents of the adjacent
ReadoutApplierProbe.swift up to, excluding, its @main line. Append this wrapper.

```swift
import XCTest
final class HiddenTabs: XCTestCase {
  @MainActor func testTransitions() throws {
    try checkHiddenTabs { result, reason in XCTAssertTrue(result, reason) }
  }
}
```

Run HiddenTabs/testTransitions() on each listed destination in Xcode.
For the iPhone negative control use only ApplierApply.swift from the
original revision. Keep the same fixture, flags and wrapper.

| Input | SHA256 |
| --- | --- |
| Original ApplierApply.swift | a67eaa6938efe80c319456c13ad107ebe591a102c5befb1f6d09f51fba868f8c |
| Updated ApplierApply.swift | bb0f6206c0cdf4926857d97374adfab186c2788b0d81cddc9b3711263278122d |
| ReadoutApplierProbe.swift | eb22a8c6ec1f0dbdc8a8f77047cb177b136b3b908450240cc86816c3ed7dad91 |
