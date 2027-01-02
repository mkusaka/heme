#!/usr/bin/env bash
# Test sealed runtime charges, generated recursive cells, or ordinary buffer copies.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 || $# > 5 )); then
    echo 'usage: tests_runtime_budgets.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [sealed|cells|copies|strict|all]' >&2
    exit 2
fi
mode=${5:-sealed}
case $mode in
    sealed|cells|copies|strict|all) ;;
    *) echo "unknown budget fixture group: $mode" >&2; exit 2 ;;
esac
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_BACKTRACE=0

paired_budget() (
    local name=$1 expected=$2 diagnostic=$3 group=${4:-sealed} source=${5:-}
    export BLOOD_CACHE_DIR="$work/$name-cache" TMPDIR="$work/$name-tmp"
    export BLOOD_PKG_CACHE="${BLOOD_PKG_CACHE:-$BLOOD_CACHE_DIR/pkgs}"
    export BLOOD_OBJ_CACHE="${BLOOD_OBJ_CACHE:-$BLOOD_CACHE_DIR/objects}"
    mkdir -p "$TMPDIR" "$work/$name/src"
    cd "$work/$name"
    git init -q
    printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
    if [[ $group == cells ]]; then
        cp "$here/tests/recursive-budgets/$name.blood" src/probe.blood
    elif [[ $group == strict_program ]]; then
        cp "$source" src/probe.blood
    else
        printf 'namespace probe;\npub fn main() -> u8 { std.host_probe.%s() }\n' "$name" > src/probe.blood
        local fixture=deadlines
        if [[ $group == copies ]]; then fixture=buffer_copy; fi
        cp "${source:-$here/tests/sealed-budgets/$fixture.blood}" std/bir_deadline_probe.blood
    fi
    if [[ $group == strict_program || $group == strict_text ]]; then
        export BLOOD_B2R_STRICT_ENTRY=1
    fi
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main rust > conversion.log 2>&1 || { tail -40 conversion.log; return 1; }
    local ref=0 rs=0
    bir_step ./reference > ref.stdout 2> ref.stderr || ref=$?
    bir_step ./rust/program > rust.stdout 2> rust.stderr || rs=$?
    diff -u ref.stdout rust.stdout
    diff -u ref.stderr rust.stderr
    if [[ $ref != "$expected" || $rs != "$expected" ]]; then
        printf '%s: expected status %s, Blood exited %s, Rust exited %s\n' "$name" "$expected" "$ref" "$rs" >&2
        return 1
    fi
    if [[ -n $diagnostic ]]; then grep -F "$diagnostic" ref.stderr; fi
    if [[ $group == cells ]]; then
        grep -Fq 'rt::recursive_cell::alloc' rust/*.rs
        grep -Fq 'TlsWord::HeapDeadline.set' rust/*.rs
    elif [[ $group == copies ]]; then
        grep -Fq 'std_rt_buf_copy_val_aligned(' rust/*.rs
        grep -Fq 'TlsWord::CopyDeadline.set' rust/*.rs
    elif [[ $group == strict_text ]]; then
        awk '
            /^pub[(]crate[)] fn f_[0-9]+_std_rt_bir_static_text_deadline[(]/ { found++; inside = 1 }
            inside && /TlsWord::HeapDeadline[.]set/ { narrowed = 1 }
            /^}/ { inside = 0 }
            END { exit !(found == 1 && !narrowed) }
        ' rust/*.rs
    fi
    printf '%s: matching status %s and stdout/stderr\n' "$name" "$rs"
)

if [[ $mode == sealed || $mode == all ]]; then
    paired_budget nested_deadlines 35 ''
    paired_budget exhausted_heap 101 'heap_budget_exceeded'
    paired_budget exhausted_copies 101 'buffer_copy_budget_exceeded'
    paired_budget exhausted_steps_before_charges 101 'step_budget_exceeded in std.rt.bir_step_before_charge'
fi
if [[ $mode == cells || $mode == all ]]; then
    paired_budget construct_nested 59 '' cells
    paired_budget construct_exhausted 101 'heap_budget_exceeded in probe:probe.prepend' cells
fi
if [[ $mode == copies || $mode == all ]]; then
    paired_budget copy_once 67 '' copies
    paired_budget exhaust_copy 101 'buffer_copy_budget_exceeded in <std.rt>' copies
fi
if [[ $mode == strict || $mode == all ]]; then
    paired_budget copy_nested 65 '' strict_program "$here/tests/managed-budgets/copy_nested.blood"
    paired_budget copy_exhausted 101 'buffer_copy_budget_exceeded in <std.rt>' strict_program "$here/tests/copy_budget_buffer.blood"
    paired_budget probe 57 '' strict_text "$here/tests/sealed-budgets/static_text.blood"
fi
