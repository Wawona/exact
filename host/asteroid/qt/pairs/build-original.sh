#!/usr/bin/env bash
# Independently build the eleven original native apps at audited SHA. Only stage
# artifacts; do not modify a watch or copy upstream source/assets into Exact.
set -euo pipefail
if [ "$#" -ne 3 ]; then
  echo "usage: $0 CASE FRESH_WORK_DIR ASTEROID_SDK_TOOLCHAIN_CMAKE" >&2; exit 2
fi
owner=AsteroidOS
case "$1" in
  hello) name=asteroid-helloworld; rev=5fd04b5d69ed8ca03c999bc05206f5307b7ba277;;
  settings) name=asteroid-settings; rev=20fd1bf46d0a35329b800b969fa638a11a2e15bc;;
  alarm) name=asteroid-alarmclock; rev=3247c71bd1ed1ac09ff0051353d93add53e3e248;;
  timer) name=asteroid-timer; rev=28d3fa8a664c3f8a03ec463fe8de648b4fbc34cc;;
  music) name=asteroid-music; rev=1087453140957314ef7ce20bb79250dd2509dd35;;
  stopwatch) name=asteroid-stopwatch; rev=a07d0a6f30bd343c48b1554fdba606873e708c8a;;
  weather) name=asteroid-weather; rev=814fa9996acb53062b6878661dae8280528aaf25;;
  calculator) name=asteroid-calculator; rev=ca3241af839df6011b8e91d452cdef1e0c64fb98;;
  calendar) name=asteroid-calendar; rev=02b78a66bb2c317212506f87197717b817e12afa;;
  flashlight) name=asteroid-flashlight; rev=d8a01a6a38ff9d95411643f1a388af99a3f0c77d;;
  weatherfetch) owner=beroset; name=asteroid-weatherfetch; rev=70044bb4904d22f521fa7eb7448d5007bd863f97;;
  *) echo "unknown reference case" >&2; exit 2;;
esac
test -f "$3"
toolchain="$(realpath "$3")"
test ! -e "$2" || { echo "work dir must be fresh" >&2; exit 2; }
mkdir -p "$2"; work="$(realpath "$2")"
git init -q "$work/source"
git -C "$work/source" remote add origin "https://github.com/$owner/$name.git"
git -C "$work/source" fetch --depth 1 origin "$rev"
git -C "$work/source" checkout --detach FETCH_HEAD
test "$(git -C "$work/source" rev-parse HEAD)" = "$rev"
cmake -S "$work/source" -B "$work/build" -DCMAKE_TOOLCHAIN_FILE="$toolchain" -DCMAKE_INSTALL_PREFIX=/usr
cmake --build "$work/build" --parallel 2
DESTDIR="$work/staged" cmake --install "$work/build"
find "$work/staged" -type f -name "$name" -exec file {} \;
printf 'source=%s revision=%s executable=%s\n' "$name" "$rev" "$name"
