#!/usr/bin/env bash
# The speed check: builds, then runs every timing one after another in a throwaway home and prints the table.
# usage: bash bench/run.sh [--full]     (--full also fills the memory with 50,000 facts, about 20 s more)
set -euo pipefail
full=0
case "${1:-}" in
  "") ;;
  --full) full=1 ;;
  *) echo "usage: bash bench/run.sh [--full]" >&2; exit 2 ;;
esac
root="$(cd "$(dirname "$0")/.." && pwd)"
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
target="$(native "${CARGO_TARGET_DIR:-$root/target}")"
manifest="$(native "$root/bench/Cargo.toml")"

cargo build --release -q --manifest-path "$(native "$root/Cargo.toml")" --target-dir "$target" -p vivianne-cli
cp "$root/Cargo.lock" "$root/bench/Cargo.lock"
cargo build --release -q --manifest-path "$manifest" --target-dir "$target" --bins

tmp="$(native "$(mktemp -d)")"
trap 'rm -rf "$tmp" || echo "could not remove $tmp" >&2' EXIT
mkdir -p "$tmp/home" "$tmp/user" "$tmp/tmp" "$tmp/out"
exe=""
case "${OSTYPE:-}" in msys* | cygwin*) exe=".exe" ;; esac

# Nothing below may see the real home, sign-ins or network.
isolated() {
  env -u VIV_SESSION VIV_BENCH_ROOT="$tmp" VIV_BENCH_OUT="$tmp/out" VIV_BENCH_FULL="$full" \
    VIV_BENCH_VIV="$target/release/viv$exe" VIV_HOME="$tmp/home" VIV_OFFLINE_SIGNINS=1 \
    USERPROFILE="$tmp/user" HOME="$tmp/user" APPDATA="$tmp/user/ar" LOCALAPPDATA="$tmp/user/al" \
    TEMP="$tmp/tmp" TMP="$tmp/tmp" TMPDIR="$tmp/tmp" GIT_CONFIG_NOSYSTEM=1 \
    HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 \
    "$target/release/$1$exe" "${@:2}"
}

failed=0
SECONDS=0
# One at a time: timings taken side by side spoil each other. `cli` reads the threads that `threads` leaves.
for group in memory threads cli tools turn; do
  echo "timing $group..." >&2
  isolated "$group" >/dev/null || { echo "bench: $group failed" >&2; failed=1; }
done
echo "timings took ${SECONDS}s" >&2
isolated report "$(native "$root/bench/baseline.json")" || failed=1
exit "$failed"
