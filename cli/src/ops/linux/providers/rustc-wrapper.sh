#!/bin/sh
set -eu
rustc=$1
shift
crate=''
out=''
suffix=''
next=''
for arg in "$@"; do
    case "$next" in
        crate) crate=$arg; next=''; continue ;;
        out) out=$arg; next=''; continue ;;
        codegen) case "$arg" in extra-filename=*) suffix=${arg#extra-filename=} ;; esac; next=''; continue ;;
    esac
    case "$arg" in
        --crate-name) next=crate ;;
        --crate-name=*) crate=${arg#--crate-name=} ;;
        --out-dir) next=out ;;
        --out-dir=*) out=${arg#--out-dir=} ;;
        -C) next=codegen ;;
        -Cextra-filename=*) suffix=${arg#-Cextra-filename=} ;;
    esac
done
if [ "$crate" = "exact_linux_provider" ] && [ -n "$out" ] && [ -n "${EXACT_LINUX_NATIVE_LIB_DIR:-}" ]; then
    "$rustc" -L "native=$EXACT_LINUX_NATIVE_LIB_DIR" -C 'link-arg=-Wl,--disable-new-dtags,-rpath,$ORIGIN/lib' "$@"
else
    "$rustc" "$@"
fi
if [ "$crate" = "exact_linux_provider" ] && [ -n "$out" ]; then
    # Cargo receives normal dep-info; preserve the root compiler input set.
    receipt=${EXACT_LINUX_DEP_INFO:?missing direct provider dep-info output}
    pending=$(mktemp "$receipt.tmp.XXXXXXXX")
    trap 'rm -f -- "$pending"' EXIT HUP INT TERM
    cp -- "$out/$crate$suffix.d" "$pending"
    mv -fT -- "$pending" "$receipt"
    trap - EXIT HUP INT TERM
fi
