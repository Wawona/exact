# Native WatchKit projection trial — 2026-12-28

Target: Apple Watch SE 3 (40mm), watchOS 27.2 simulator, Xcode 27.3 SDK.
Parent: e6de00d3ece2617db72161f4dac779a955f63523.
The existing generated native Scene ABI, Rust exact-apple-session static
archive and compiled Counter.plan were reused, not rebuilt or replaced.
The storyboard contains two reusable stock native row templates; the Rust
session decides labels, enabled states, identity, and input targets. The
native table is updated in place for equal IDs/types. Search uses public
WatchKit text input and the existing typed nonsecure search admission.

* ibtool compile: exit 0; generated Interface.plist staged at bundle root.
* Swift link: exit 0; codesign --verify --strict: exit 0.
* otool direct dependencies: WatchKit, Foundation/CoreText; no SwiftUI.
* simctl install and launch: exit 0, PID 71049.
* Native screenshot: Laps: 0, Add enabled, Reset disabled, from Counter.plan,
  not a separately coded counter model.
* SHA256 Counter.plan 20759b9d128591b62d7176531cb2be577529e41a55ddfea6af38e9a434b06ba2.
* Counter screenshot SHA256 1be2cbbcd922ca65e635d789d2397498f9fccab62f6896cb6dd0b12d1c462cbd.
* Debug binary stripped of symbols: 129 MiB; not a production size or speed claim.

The previous SwiftUI experiment remains historical evidence only. The
ordinary simulator target now uses WatchKit. This is an admitted subset
of the Exact scene, not Wawona product support. Native input callbacks,
text entry, long list scrolling, density, accessibility, release size and
timing, product scenes, physical watch and Store eligibility remain open.
No App Store/physical-device claim. No assertion that native stock widget
style automatically meets Wawona's quality bar.

Search fixture subsequently installed using the identical executable and
compiled Search.plan (SHA256 31bfc19d9faac164fe169a980339a5c7f3144166bb5ec5eb6c96c616fe9db6b6).
Signed and launched successfully PID 71809, capture shows Search, empty Query,
and disabled Clear. SHA256 9165d222189dea2c10565df550a629da64c279b3d53a336b5ae8ff5f5d32a8b2.
No simulated user tap or actual system text entry was attempted because
Astra was using Device Hub for iPad testing. Simulator was shut down.
