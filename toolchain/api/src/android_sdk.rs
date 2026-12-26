//! Android SDK discovery for build planning and APK packaging (LLP 1209.002 D1).
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const TARGET_SDK: u32 = 36;
pub const NDK: &str = "27.1.12297006";

/// Native ABI selection, never an arbitrary compiler target. Existing APK
/// consumers keep ARM64 unless the source hybrid builder explicitly opts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AndroidAbi {
    #[default]
    Arm64,
    X86_64,
}
impl AndroidAbi {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "arm64-v8a" => Ok(Self::Arm64),
            "x86_64" => Ok(Self::X86_64),
            _ => Err(format!("unsupported Android ABI {value:?}; use arm64-v8a or x86_64")),
        }
    }
    pub const fn rust_target(self) -> &'static str {
        match self { Self::Arm64 => "aarch64-linux-android", Self::X86_64 => "x86_64-linux-android" }
    }
    pub const fn elf_machine(self) -> u16 {
        match self { Self::Arm64 => 183, Self::X86_64 => 62 }
    }
    pub const fn elf_arch(self) -> &'static str {
        match self { Self::Arm64 => "AArch64", Self::X86_64 => "x86-64" }
    }
    pub const fn library_prefix(self) -> &'static str {
        match self { Self::Arm64 => "lib/arm64-v8a/", Self::X86_64 => "lib/x86_64/" }
    }
    pub const fn hybrid_library(self) -> &'static str {
        match self { Self::Arm64 => "lib/arm64-v8a/libexact_android.so", Self::X86_64 => "lib/x86_64/libexact_android.so" }
    }
    pub const fn surface_library(self) -> &'static str {
        match self { Self::Arm64 => "lib/arm64-v8a/libexact_surface.so", Self::X86_64 => "lib/x86_64/libexact_surface.so" }
    }
}
#[cfg(test)]
#[test]
fn native_abi_is_explicit_and_closed() {
    assert_eq!(AndroidAbi::default(), AndroidAbi::Arm64);
    assert_eq!(AndroidAbi::parse("x86_64").unwrap().elf_machine(), 62);
    assert_eq!(AndroidAbi::Arm64.elf_machine(), 183);
    assert_eq!(AndroidAbi::X86_64.rust_target(), "x86_64-linux-android");
    assert!(AndroidAbi::parse("x86").is_err());
    assert!(AndroidAbi::parse("aarch64-linux-android").is_err());
    assert!(AndroidAbi::parse("../arm64-v8a").is_err());
}

fn versions(dir: PathBuf, prefix: &'static str) -> impl Iterator<Item = (Vec<u32>, PathBuf)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(move |entry| {
            let entry = entry.ok()?;
            let version = entry
                .file_name()
                .to_str()?
                .strip_prefix(prefix)?
                .split('.')
                .map(str::parse)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            Some((version, entry.path()))
        })
}

/// Windows uses the pinned NDK. The hybrid shell builder selects the newest version.
pub fn hybrid_ndk() -> Option<PathBuf> {
    let dir = root()?.join("ndk");
    if cfg!(windows) {
        return Some(dir.join(NDK));
    }
    versions(dir, "").max().map(|(_, path)| path)
}

/// An explicit SDK location takes precedence over the platform installation directory.
pub fn root() -> Option<PathBuf> {
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .find_map(|key| env::var_os(key).filter(|value| !value.is_empty()))
        .map(PathBuf::from)
        .or_else(default_root)
}

#[cfg(windows)]
fn default_root() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join("AppData/Local")))
        .map(|local| local.join("Android/Sdk"))
}

#[cfg(not(windows))]
fn default_root() -> Option<PathBuf> {
    let path = if cfg!(target_os = "macos") {
        "Library/Android/sdk"
    } else {
        "Android/Sdk"
    };
    env::home_dir().map(|home| home.join(path))
}

/// Prefer the pinned platform. Hybrid products can also use a later installed platform.
pub fn resolve_platform_jar(sdk: &Path, allow_newer: bool) -> Result<PathBuf, String> {
    let exact = sdk.join(format!("platforms/android-{TARGET_SDK}/android.jar"));
    if exact.is_file() {
        return Ok(exact);
    }
    let missing = || {
        format!(
            "Android SDK platform {TARGET_SDK} is missing; run sdkmanager 'platforms;android-{TARGET_SDK}'"
        )
    };
    if !allow_newer {
        return Err(missing());
    }
    versions(sdk.join("platforms"), "android-")
        .filter(|(version, _)| version[0] >= TARGET_SDK)
        .filter_map(|(mut version, dir)| {
            while version.last() == Some(&0) {
                version.pop();
            }
            let jar = dir.join("android.jar");
            jar.is_file().then_some((version, jar))
        })
        .max()
        .map(|(_, jar)| jar)
        .ok_or_else(missing)
}
