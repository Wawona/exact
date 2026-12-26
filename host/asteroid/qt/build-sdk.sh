#!/usr/bin/env bash
set -euo pipefail
# Explicit installer hash avoids "latest SDK" and unverified setup scripts.
if [[ $# != 4 ]]; then
  echo "usage: $0 SDK_INSTALLER SHA256 INSTALL_DIR BUILD_DIR" >&2
  exit 2
fi
installer=$(realpath "$1")
want=$2
prefix=$(realpath -m "$3")
build=$(realpath -m "$4")
[[ $want =~ ^[0-9a-f]{64}$ ]] || { echo "expected pinned SHA-256" >&2; exit 2; }
actual=$(sha256sum "$installer" | cut -d ' ' -f 1)
[[ $actual == "$want" ]] || { echo "SDK digest mismatch" >&2; exit 1; }
[[ ! -e $prefix && ! -e $build ]] || { echo "use fresh install and build directories" >&2; exit 2; }
source_dir=$(cd "$(dirname "$0")/lab" && pwd)
# Yocto's SDK is relocatable and supports an explicit install directory;
# do not modify the host package manager or install into a system directory.
bash "$installer" -y -d "$prefix"
mapfile -t environments < <(find "$prefix" -maxdepth 1 -name 'environment-setup-*' -type f)
[[ ${#environments[@]} == 1 ]] || { echo "expected exactly one SDK environment script" >&2; exit 1; }
# SDK setup files may refer to unset environment variables.
set +u
source "${environments[0]}"
set -u
: "${OECORE_TARGET_SYSROOT:?SDK target sysroot missing}"
: "${OECORE_TARGET_ARCH:?SDK target architecture missing}"
command -v cmake >/dev/null
: "${OECORE_NATIVE_SYSROOT:?SDK native sysroot missing}"
toolchain="${OECORE_NATIVE_SYSROOT}/usr/share/cmake/OEToolchainConfig.cmake"
[[ -f $toolchain ]] || { echo "SDK CMake toolchain file missing: $toolchain" >&2; exit 1; }
cmake -S "$source_dir" -B "$build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_TOOLCHAIN_FILE="$toolchain"
cmake --build "$build" --parallel
file "$build/exact-asteroid-native-lab"
printf 'SDK sha256: %s\nTarget arch: %s\nTarget sysroot: %s\n' "$actual" "$OECORE_TARGET_ARCH" "$OECORE_TARGET_SYSROOT"
