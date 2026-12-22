#!/usr/bin/env bash
# Build the rustmacs binary with the size profile and fail if it exceeds the limit.
# Usage: scripts/check-size.sh [--macros]
set -euo pipefail

cd "$(dirname "$0")/.."

if [[ "${1:-}" == "--macros" ]]; then
  limit_mb=15
  cargo build --profile release-size -p rustmacs
else
  limit_mb=5
  cargo build --profile release-size -p rustmacs --no-default-features
fi

bin=target/release-size/rustmacs
[[ -f "$bin" ]] || bin="$bin.exe"

size=$(wc -c < "$bin" | tr -d ' ')
limit=$((limit_mb * 1024 * 1024))
echo "binary size: $size bytes (limit: $limit bytes)"
if (( size > limit )); then
  echo "error: binary exceeds ${limit_mb} MB" >&2
  exit 1
fi
