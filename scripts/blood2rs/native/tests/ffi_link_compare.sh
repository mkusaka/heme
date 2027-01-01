#!/bin/bash
# Offline native-link acceptance slice on macOS arm64. The caller reserves
# one build slot and sets BLOOD_PKG_CACHE to a disposable populated cache.
set -euo pipefail
reader=${1:?blood-native-link executable}
b2r=${2:?native converter executable}
original=${3:?original checkout}
scratch=${4:?new scratch directory outside the original checkout}
: "${BLOOD_PKG_CACHE:?set BLOOD_PKG_CACHE to the disposable locked package cache}"
export DEVELOPER_DIR=${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws="$scratch/workspace"
mkdir "$ws"
# Keep the original sources unmodified and give the resolver a checkout marker.
cp -cR "$original/." "$ws/"
if [[ ! -d "$ws/.git" ]]; then git -C "$ws" init -q; fi
plan="$scratch/link.json"
"$reader" "$ws" src/main.blood macos-arm64 > "$plan"
jq -ce '{native_units:(.units|length),native_sources:([.units[].sources[]]|length),frameworks:(.frameworks|length),libs}' "$plan"
mkdir -p "$scratch/probe/src"
"$b2r" --native-build-script "$plan" "$scratch/probe/build.rs"
cat > "$scratch/probe/Cargo.toml" <<'EOF'
[package]
name = "ffi-link-probe"
version = "0.0.0"
edition = "2024"
EOF
cat > "$scratch/probe/src/main.rs" <<'EOF'
#![deny(unsafe_code)]

// This is the test harness, not an emitted adapter. The real C headers
// are type-checked independently below.
#[allow(unsafe_code)]
mod native {
    // SAFETY: these signatures are checked against the project and locked
    // archive headers before the probe is built.
    unsafe extern "C" {
        fn switchblade_mac_tz_offset_s() -> i64;
        #[link_name = "anomaly_awslc_OpenSSL_version_num"]
        fn locked_ssl_version_num() -> core::ffi::c_ulong;
    }
    pub fn read() -> (i64, core::ffi::c_ulong) {
        // SAFETY: both functions take no arguments and have no handle,
        // initialization, permission, thread, or memory preconditions.
        unsafe { (switchblade_mac_tz_offset_s(), locked_ssl_version_num()) }
    }
}

fn main() {
    let (timezone_offset_seconds, ssl_version) = native::read();
    assert!((-86_400..=86_400).contains(&timezone_offset_seconds));
    assert_eq!(ssl_version, 0x1010107f);
    println!("timezone offset={timezone_offset_seconds}s; AWS-LC compatibility version={ssl_version:#x}");
}
EOF
cat > "$scratch/signatures.c" <<'EOF'
#include "switchblade_abi.h"
#define BORINGSSL_PREFIX anomaly_awslc
#include <openssl/crypto.h>
_Static_assert(_Generic(&switchblade_mac_tz_offset_s, int64_t (*)(void): 1, default: 0), "host timezone signature");
_Static_assert(_Generic(&OpenSSL_version_num, unsigned long (*)(void): 1, default: 0), "locked library version signature");
EOF
archive_headers=$(jq -er '[.units[].archive_roots[]] | unique | if length==1 then .[0] else error("expected locked archive headers") end' "$plan")
xcrun --sdk macosx clang -arch arm64 -std=c23 -Wall -Wextra -Werror \
    -I "$ws/libs/switchblade_host/mac" -I "$archive_headers" -c "$scratch/signatures.c" -o "$scratch/signatures.o"
( cd "$scratch/probe"; cargo run --offline --target aarch64-apple-darwin )

refuse() {
    local label=$1 filter=$2 expected=$3
    jq -ce "$filter" "$plan" > "$scratch/$label.json"
    if "$b2r" --native-build-script "$scratch/$label.json" "$scratch/$label.rs" 2> "$scratch/$label.stderr"; then
        echo "accepted unsupported native link plan: $label" >&2; exit 1
    fi
    test ! -e "$scratch/$label.rs"
    grep -F "$expected" "$scratch/$label.stderr"
}
refuse target '.target="linux-x64"' 'unsupported target'
refuse callback '.callbacks=["bad callback"]' 'invalid or duplicate native callback symbol'
refuse flag '(.units[] | select(.sources|length>0).c_flags) |= . + ["-load"]' 'unsupported C compiler flag -load'
refuse duplicate '(.units[] | select(.sources|length>0).sources) |= . + [.[0]]' 'duplicate native source'
printf '%s\n' 'linked and ran the real host and locked native archive; four link plan refusals passed'