#!/usr/bin/env bash
# One-command AI parity & build verification script matching AGENTS.md and
# docs/AI-PARITY-DIFF-HANDOFF.md.
#
# Usage:
#   ./scripts/verify-ai.sh                    # fast unit tests + release ShineNative + cached benchmark
#   ./scripts/verify-ai.sh --full             # also runs Windows cross-builds + all-maps soak sweep
#   ./scripts/verify-ai.sh --maps enter,af    # filter benchmark maps
#   ./scripts/verify-ai.sh --diff-baseline /tmp/ai-baseline.json

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

DATA_DIR="${SHINE_TEST_DATA_DIRECTORY:-../NMG/HTT/Data}"
FULL=0
BENCH_ARGS=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --full)
            FULL=1
            shift
            ;;
        --legacy-og-bugs)
            BENCH_ARGS+=("$1")
            shift
            ;;
        --maps|--diff-baseline|--save-baseline|--fail-on-regression)
            BENCH_ARGS+=("$1" "$2")
            shift 2
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

echo "=== [1/4] Targeted unit & launch tests ==="
SHINE_TEST_DATA_DIRECTORY="$DATA_DIR" cargo test -p shine-launcher --lib -- engine::bot_logic engine::ctf
cargo test -p shine-launcher --test native_launch
python3 scripts/test-progress-report.py

echo "=== [2/4] Release build: ShineNative ==="
cargo build --release --bin ShineNative

if [[ "$FULL" -eq 1 ]]; then
    echo "=== [2b/4] Windows cross-builds ==="
    cargo build --release --bin Shine --target i686-pc-windows-gnu
    cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
fi

echo "=== [3/4] Cached multi-map AI parity benchmark ==="
python3 scripts/ai-benchmark.py "${BENCH_ARGS[@]}"

if [[ "$FULL" -eq 1 ]]; then
    echo "=== [4/4] All-maps soak sweep (informational) ==="
    SHINE_TEST_DATA_DIRECTORY="$DATA_DIR" \
        cargo test -p shine-launcher --lib all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture || true
fi

echo "=== verify-ai.sh complete ==="
