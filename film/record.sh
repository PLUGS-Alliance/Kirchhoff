#!/usr/bin/env bash
# Runs the simulations that the film shows and saves them in film/runs. About ten minutes; film/build.sh needs none of it.
#   bazel build //twin //homecheck //film //firmware_build:build //scale/trial
# TWIN, HOMECHECK, FILM and TRIAL name other builds of the programs. DEVICE is the device file composed with its rules, and
# IMAGE the folder that holds the program's bytes, firmware.bin.
set -euo pipefail
cd "$(dirname "$0")/.."
TWIN=${TWIN:-bazel-bin/twin/twin} HOMECHECK=${HOMECHECK:-bazel-bin/homecheck/homecheck} FILM=${FILM:-bazel-bin/film/film}
TRIAL=${TRIAL:-bazel-bin/scale/trial/trial} DEVICE=${DEVICE:-out/firmware/micro-inverter.json} IMAGE=${IMAGE:-out/firmware}
RUNS=film/runs
"$TWIN" "$DEVICE" film-wait "$RUNS" "$IMAGE" &
"$TWIN" "$DEVICE" film-start "$RUNS" "$IMAGE" &
"$TWIN" "$DEVICE" film-wave "$RUNS" "$IMAGE" &
"$HOMECHECK" year stations/home-gridlabd.json new-two-storey-heat-pump-calgary-sun-year film/film.json devices/micro-inverter.json places/house.json "$RUNS/home-year.csv"
mkdir -p out && "$TRIAL" case scale/made.json 18 1 out/street.case
"$FILM" street out/street.case film/film.json devices/micro-inverter.json places/house.json "$RUNS/street-day.json"
wait
