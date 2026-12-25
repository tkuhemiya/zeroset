#!/usr/bin/env bash
# Render and encode one clip as four independent segments, one core each. Prints frames per second.
# usage: e2e.sh <render-spike> <SvtAv1EncApp> <frames per segment> <height> [render-spike flags]
set -euo pipefail
render=$1 enc=$2 n=$3 h=$4; shift 4
out=$(mktemp -d); trap 'rm -rf "$out"' EXIT
start=$(date +%s%N)
for i in 0 1 2 3; do
  "$render" y4m --threads 1 --h "$h" --start $((i * n)) --frames "$n" "$@" 2>/dev/null |
    "$enc" -i stdin -b "$out/$i.ivf" --preset 13 --crf 35 --lp 1 >/dev/null 2>&1 &
done
wait
end=$(date +%s%N)
echo "$((4 * n * 1000000000 / (end - start))) fps, $(($(cat "$out"/*.ivf | wc -c) / 1024)) KiB, h=$h $*"
