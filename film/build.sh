#!/usr/bin/env bash
# Puts the viewer together in OUT (out/film if none is given): the page, its scene, the 3D pictures and the saved runs.
# Nothing is simulated here; film/record.sh does that.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=${1:-out/film}
FILM=${FILM:-bazel-bin/film/film}
mkdir -p "$OUT/runs"
cp film/viewer/*.js film/viewer/index.html "$OUT/"
rm -rf "$OUT/vendor"; cp -r product/viewer/vendor "$OUT/vendor"
cp results/micro-inverter/product/board-view.glb results/micro-inverter/product/product.glb "$OUT/"
cp film/runs/*.csv "$OUT/runs/"
"$FILM" scene film/film.json devices/micro-inverter.json results/micro-inverter/board.jsonl results/micro-inverter/product/labels.json \
  viewer/sheets/micro-inverter.json places/houses/new-two-storey.json film/runs/street-day.json "$OUT"
# What the cuts add (film/cuts): their words, the published figures, the name, and the program's own bytes.
mkdir -p "$OUT/cuts"; cp film/cuts/*.json film/cuts/mark.svg "$OUT/cuts/"
cp "${IMAGE:-out/firmware}/firmware.bin" "$OUT/cuts/program.bin"
