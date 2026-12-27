#!/usr/bin/env bash
# Profile-guided (PGO) release build of rustduck.
#
#   scripts/build-pgo.sh [output-path]      (default: target/release-pgo/rustduck)
#
# 1. builds an instrumented binary (-Cprofile-generate) in target/pgo-gen,
# 2. runs a training workload on it: `bench` at the default and a deeper
#    depth, a short single-threaded `datagen` (the CI datagen hot path) and a
#    `go nodes` search (nothing timed, so the same compiler gives the same
#    profile). On x86-64 it runs once per SIMD path (list below): a
#    kernel the workload never reaches counts as cold and is compiled for size,
#    which would slow the binary down on CPUs that use it. No path can run on a
#    CPU without its instructions, so PGO_REQUIRE_ALL=1 (releases) exits with
#    status 3 unless this CPU has them all (Zen 5, Sapphire Rapids and later),
#    and with 1 if the profile shows that some path's kernels never ran.
#    PGO_PROBE=1 only does the CPU check,
# 3. merges the raw profiles with the toolchain's llvm-profdata,
# 4. rebuilds with -Cprofile-use in target/pgo-use and copies the binary to
#    the output path. target/release is never touched.
#
# Existing RUSTFLAGS (e.g. CI's `-C target-cpu=x86-64-v3`) are passed through
# to both builds. PGO only changes code layout/inlining, never semantics: the
# bench node count and `evalhash` must equal a plain build's. The script
# prints both for the PGO binary; with PGO_REFERENCE=<plain build> it fails on
# any difference (PGO_SKIP_CHECK=1 skips this).
#
# Env knobs: PGO_BENCH_DEPTH (deeper bench in the workload, default 12),
# PGO_DATAGEN_GAMES (default 40), PGO_TARGET (cargo --target triple; the
# binary must run on this machine), CARGO_BUILD_JOBS (cargo -j), PGO_KEEP=1
# keeps target/pgo-gen and the profiles. Also runs in the bash of Windows
# runners (paths for rustc are converted with cygpath).
#
# Needs llvm-profdata matching rustc's LLVM:
#   rustup component add llvm-tools-preview    (done automatically if missing)
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
# Paths given by the caller are relative to the caller's directory.
abspath() { case "$1" in /*) echo "$1" ;; *) echo "$PWD/$1" ;; esac; }
OUT=$(abspath "${1:-$ROOT/target/release-pgo/rustduck}")
if [ -n "${PGO_REFERENCE:-}" ]; then PGO_REFERENCE=$(abspath "$PGO_REFERENCE"); fi
cd "$ROOT"
BENCH_DEPTH=${PGO_BENCH_DEPTH:-12}
DG_GAMES=${PGO_DATAGEN_GAMES:-40}
BASE_FLAGS=${RUSTFLAGS:-}
PROF_DIR="$ROOT/target/pgo-profiles"

CARGO_ARGS=(--release --quiet)
if [ -n "${CARGO_BUILD_JOBS:-}" ]; then CARGO_ARGS+=(-j "$CARGO_BUILD_JOBS"); fi
SUBDIR=release
if [ -n "${PGO_TARGET:-}" ]; then CARGO_ARGS+=(--target "$PGO_TARGET"); SUBDIR="$PGO_TARGET/release"; fi
EXE=""
NATIVE_PROF_DIR=$PROF_DIR   # the profile dir as rustc and the engine see it
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) EXE=.exe; NATIVE_PROF_DIR=$(cygpath -m "$PROF_DIR")
    export MSYS2_ENV_CONV_EXCL=RUSTFLAGS ;;   # flags such as /STACK:n are not paths
esac

# x86 features some SIMD path needs and this CPU lacks ("not-x86" elsewhere).
PROBE=$(mktemp -d)
cat > "$PROBE/probe.rs" <<'EOF'
fn main() {
    #[cfg(target_arch = "x86_64")]
    {
        macro_rules! f { ($($n:tt)*) => { $(if !std::is_x86_feature_detected!($n) { print!("{} ", $n); })* } }
        f!("avx512f" "avx512bw" "avx512vl" "avx512vnni" "avx512vbmi2" "avxvnni");
    }
    #[cfg(not(target_arch = "x86_64"))]
    print!("not-x86");
}
EOF
(cd "$PROBE" && rustc -o "probe$EXE" probe.rs)
missing=$("$PROBE/probe$EXE")
rm -rf "$PROBE"
if [ "${PGO_REQUIRE_ALL:-0}" = 1 ] && [ -n "$missing" ] && [ "$missing" != not-x86 ]; then
  echo "build-pgo: refusing: this CPU lacks $missing; the kernels that need them would be compiled as cold code." >&2
  exit 3
fi
if [ "${PGO_PROBE:-0}" = 1 ]; then exit 0; fi

find_profdata() {
  local sysroot p
  sysroot=$(rustc --print sysroot)
  for p in "$sysroot"/lib/rustlib/*/bin/llvm-profdata$EXE; do
    if [ -x "$p" ]; then echo "$p"; return 0; fi
  done
  return 1
}

PROFDATA=$(find_profdata || true)
if [ -z "$PROFDATA" ]; then
  echo "build-pgo: installing llvm-tools-preview" >&2
  rustup component add llvm-tools-preview >&2
  PROFDATA=$(find_profdata) || { echo "build-pgo: llvm-profdata not found" >&2; exit 1; }
fi

t0=$(date +%s)
rm -rf "$PROF_DIR"
mkdir -p "$PROF_DIR"

echo "build-pgo: [1/4] instrumented build (RUSTFLAGS='$BASE_FLAGS')" >&2
RUSTFLAGS="$BASE_FLAGS -Cprofile-generate=$NATIVE_PROF_DIR" \
  cargo build "${CARGO_ARGS[@]}" --target-dir target/pgo-gen
GEN=target/pgo-gen/$SUBDIR/rustduck$EXE

# The settings of each pass; the finished binary is checked with the same ones.
# RUSTDUCK_FEWER_LINES picks between two ways through the 256-bit kernels: 1 on Intel, 0 on AMD
# (nnue_head.rs, `fewer_lines`). Set in every pass that uses them, or the machine that builds would choose.
PLAIN_FEWER="RUSTDUCK_NO_AVX512=1 RUSTDUCK_NO_VNNI=1 RUSTDUCK_FEWER_LINES=1"   # Haswell to Comet Lake
PLAIN_MORE="RUSTDUCK_NO_AVX512=1 RUSTDUCK_NO_VNNI=1 RUSTDUCK_FEWER_LINES=0"    # Zen 1 to Zen 3
case "$missing" in
  not-x86) PASSES=(PGO_PASS=default) ;;
  *avx512f*|*avx512bw*) PASSES=(PGO_PASS=default "$PLAIN_FEWER" "$PLAIN_MORE") ;;
  *) PASSES=(
    "RUSTDUCK_PW512=1"                                                  # Zen 5
    "RUSTDUCK_PW512=0 RUSTDUCK_FEWER_LINES=1"                           # Sapphire Rapids
    "RUSTDUCK_PW512=0 RUSTDUCK_NO_AVXVNNI=1 RUSTDUCK_FEWER_LINES=1"     # Ice Lake
    "RUSTDUCK_PW512=0 RUSTDUCK_NO_AVXVNNI=1 RUSTDUCK_FEWER_LINES=0"     # Zen 4
    "RUSTDUCK_PW512=0 RUSTDUCK_NO_VNNI=1 RUSTDUCK_FEWER_LINES=1"        # Skylake-X
    "RUSTDUCK_NO_AVX512=1 RUSTDUCK_FEWER_LINES=1"                       # Alder Lake
    "$PLAIN_FEWER"
    "$PLAIN_MORE"
  ) ;;
esac

echo "build-pgo: [2/4] training workload" >&2
workload() {  # number [VAR=value ...]: one pass with these environment settings, its profiles named by number
  set -- "LLVM_PROFILE_FILE=$NATIVE_PROF_DIR/pass$1-%m-%p.profraw" "${@:2}"
  printf 'bench\nbench %s\nquit\n' "$BENCH_DEPTH" | env "$@" "$GEN" | grep -E 'Nodes searched|SIMD' >&2
  echo "datagen $NATIVE_PROF_DIR/datagen.txt $DG_GAMES 5000 1 7 0" | env "$@" "$GEN" 2>&1 | grep 'datagen done' >&2
  printf 'uci\nisready\nposition startpos\ngo nodes 500000\nquit\n' | env "$@" "$GEN" | grep bestmove >&2
}
for i in "${!PASSES[@]}"; do workload "$i" ${PASSES[$i]}; done

echo "build-pgo: [3/4] merging profiles" >&2
"$PROFDATA" merge -o "$PROF_DIR/merged.profdata" "$PROF_DIR"/*.profraw
counts() { "$PROFDATA" show --all-functions --counts "$1" | tr -d '\r'; }
if [ "$missing" != not-x86 ]; then
  # Both settings of RUSTDUCK_FEWER_LINES must be in the profile: with 1 the net code runs blocks that 0
  # never reaches (86 on 26 December 2026). None would mean the setting was ignored.
  for i in "${!PASSES[@]}"; do
    case "${PASSES[$i]}" in "$PLAIN_FEWER") n=fewer ;; "$PLAIN_MORE") n=more ;; *) continue ;; esac
    "$PROFDATA" merge -o "$PROF_DIR/$n.profdata" "$PROF_DIR/pass$i"-*.profraw
    counts "$PROF_DIR/$n.profdata" > "$PROF_DIR/$n.txt"
  done
  only=$(awk '
    FNR == 1 { file++ }
    /^  [^ ].*:/ { f = $0 }
    /Block counts:/ && f ~ /4nnue/ {
      sub(/.*\[/, ""); sub(/\].*/, ""); n = split($0, c, /, */)
      for (i = 1; i <= n; i++) if (c[i] > 0) { if (file == 1) ran[f, i] = 1; else delete ran[f, i] }
    }
    END { for (k in ran) blocks++; print blocks + 0 }' "$PROF_DIR/fewer.txt" "$PROF_DIR/more.txt")
  echo "build-pgo: both RUSTDUCK_FEWER_LINES settings trained; 1 runs $only blocks of net code that 0 does not" >&2
  if [ "$only" -lt 20 ]; then
    echo "build-pgo: refusing: the two RUSTDUCK_FEWER_LINES passes ran the same code" >&2; exit 1
  fi
fi
if [ "${PGO_REQUIRE_ALL:-0}" = 1 ] && [ "$missing" != not-x86 ]; then
  # The kernels of the embedded net on each path (the plain AVX2 ones are inlined). Renamed one? Update the list.
  # A net without a linear output has no update_pw_v1 / _v2: those only add up that output.
  counts "$PROF_DIR/merged.profdata" > "$PROF_DIR/counts.txt"
  kernels="l1_rest_v1 l1_rest_v2 l1_rest_v3 update_pw512_vnni_c refresh_pw512 fused_avx512"
  # A net with relation rows (src/rel.rs).
  if [ -s net/rel.bin ]; then kernels="$kernels 3rel6sum512 3rel6sum256 3rel4fast11attack_sets 3rel4fast11differences"; fi
  for k in $kernels; do
    awk -v k="$k" '/^  [^ ].*:/ { f = $0 } /Block counts:/ && f ~ k && /[1-9]/ { ok = 1 } END { exit !ok }' "$PROF_DIR/counts.txt" ||
      { echo "build-pgo: refusing: the workload never ran the $k kernels" >&2; exit 1; }
  done
fi

echo "build-pgo: [4/4] optimized build" >&2
RUSTFLAGS="$BASE_FLAGS -Cprofile-use=$NATIVE_PROF_DIR/merged.profdata" \
  cargo build "${CARGO_ARGS[@]}" --target-dir target/pgo-use
mkdir -p "$(dirname "$OUT")"
cp "target/pgo-use/$SUBDIR/rustduck$EXE" "$OUT"

if [ "${PGO_KEEP:-0}" != 1 ]; then rm -rf target/pgo-gen "$PROF_DIR"/*.profraw "$PROF_DIR"/{datagen,fewer,more,counts}.txt; fi

if [ "${PGO_SKIP_CHECK:-0}" != 1 ]; then
  signature() {  # binary [VAR=value ...]: bench nodes and eval hashes on that path
    local bin=$1 out; shift
    out=$(printf 'bench\nevalhash\nquit\n' | env "$@" "$bin" | tr -d '\r' |
      awk -F' *: *' '/^Nodes searched/ {printf "bench %s", $2} /^(NNUE )?[Ee]val hash/ {printf " %s", $2}')
    if ! grep -qE '^bench [0-9]+ [0-9a-f]{16} [0-9a-f]{16}$' <<<"$out"; then
      echo "build-pgo: no bench/evalhash from $bin ($*): '$out'" >&2
      return 1
    fi
    echo "$out"
  }
  for p in "${PASSES[@]}"; do
    s=$(signature "$OUT" $p)
    echo "build-pgo: PGO $s ($p)" >&2
    if [ -n "${PGO_REFERENCE:-}" ]; then
      r=$(signature "$PGO_REFERENCE" $p)
      if [ "$s" != "$r" ]; then
        echo "build-pgo: MISMATCH vs plain build $PGO_REFERENCE: $r" >&2
        exit 1
      fi
    fi
  done
  if [ -n "${PGO_REFERENCE:-}" ]; then echo "build-pgo: identical to plain build $PGO_REFERENCE on ${#PASSES[@]} path(s)" >&2; fi
fi
echo "build-pgo: done in $(( $(date +%s) - t0 ))s -> $OUT" >&2
