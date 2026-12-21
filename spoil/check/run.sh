#!/bin/bash
# The stand-in check of spoil against tests/stations.py, with no twin and no docker:
#
#     spoil/check/run.sh WORK REAL_OUT
#
# REAL_OUT is the OUT folder of a run of the twin (its worst-island.json and circuit/), and WORK an empty folder for
# the fixture and the copies. Build //spoil:spoil first. It runs each group twice on a fresh copy of the fixture, with
# Python and with Rattle, with the stand-in twin and docker first on the PATH, and compares what each printed, how each
# ended, and what each gave the stand-ins.
set -u
here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
work=$(mkdir -p "$1" && cd "$1" && pwd)
real=$(cd "$2" && pwd)
mkdir -p "$work/bin"
cp "$here/twin" "$here/docker" "$work/bin/"
chmod +x "$work/bin/twin" "$work/bin/docker"
python3 "$here/make_fixture.py" "$work" "$real" "$top/results/micro-inverter/board.jsonl"
cd "$top"
for side in python rattle; do
  for group in schematic board circuit devices; do
    rm -rf "$work/$side/$group" "$work/$side/$group.log"
    mkdir -p "$work/$side/$group"
    cp -r "$work/fixture/OUT" "$work/$side/$group/OUT"
    if [ "$side" = python ]; then program=(python3 tests/stations.py); else program=(bazel-bin/spoil/spoil); fi
    SPOIL_LOG="$work/$side/$group.log" SPOIL_PRISTINE="$work/fixture/pristine" PATH="$work/bin:$PATH" \
      "${program[@]}" "$work/bin/twin" "$group" "$work/$side/$group/OUT" > "$work/$side/$group.out" 2> "$work/$side/$group.err"
    echo "exit $?" >> "$work/$side/$group.out"
  done
done
python3 "$here/compare.py" "$work" python rattle schematic board circuit devices
