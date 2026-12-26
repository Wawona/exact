# Android Gradle SDK assembly candidate

A reusable native APK assembly boundary for pre-resolved, checksum-admitted
Android SDK JAR/AAR closures. This is not a replacement UI runtime. Exact's
Contract, Rust, JNI and host/provider code must still be compiled by the
canonical hybrid build before production integration.

The input directory contains app.properties, AndroidManifest.xml, optional
compiled host/provider JARs (included as named, hashed artifacts),
assets, jniLibs, optional Java sources, and proguard-rules.pro.
artifacts.tsv has exactly three tab-separated fields: immutable module
identity, lowercase SHA-256, and jar/aar. Each raw file is stored at
artifacts/<digest>.<kind>. The Gradle assembler rejects missing, duplicate,
unexpected or changed artifact bytes. The complete transitive release
runtime graph must already have been independently admitted against the
SDK's Gradle dependency lock and strict dependency verification metadata.
This assembler does not replace that admission.

The platform Gradle plugin handles manifest placeholder and component merge,
resource linking, AAR R classes, consumer shrinker rules, baseline profiles
and selected-ABI JNI packaging. No raw contribution is silently discarded.
Native library packaging preserves uncompressed platform libraries.
The application-level manifest and APK must separately be independently
verified against an approved package, permissions, component exports, ABI,
and all actual expected contributions. The standard Exact APK verifier
continues to apply to non-Gradle packages without a behavior change.

The included fixture invokes the genuine Wear Material3 SDK in a native
Activity to make R8 and the Android assembly resolve the actual classes.
It is **not an Exact or Wawona app**, does not prove Contract/native host
integration, and does not establish visual, interaction or device support.
Its output tests the real resolved SDK closure in the platform assembler.
