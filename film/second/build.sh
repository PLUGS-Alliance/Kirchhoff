#!/usr/bin/env bash
# The viewer with a made device of another class, which has no 3D picture, no box drawing and no saved runs of its own.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT=${1:-out/second}
FILM=${FILM:-bazel-bin/film/film}
mkdir -p "$OUT"
cp film/viewer/*.js film/viewer/index.html "$OUT/"
rm -rf "$OUT/vendor"; cp -r product/viewer/vendor "$OUT/vendor"
"$FILM" scene film/film.json film/second/device.json film/second/board.jsonl - - places/houses/new-two-storey.json film/runs/street-day.json "$OUT"
