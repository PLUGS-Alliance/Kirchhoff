#!/usr/bin/env bash
# The film, by one command: film/make.sh rough | final | stills
# It puts the viewer together from the saved runs, checks it, and draws it. PLAYWRIGHT names Playwright's folder where node does not find it.
set -euo pipefail
cd "$(dirname "$0")/.."
film/build.sh out/film
film/second/build.sh out/second
node film/checks.mjs out/film out/second
case "${1:-rough}" in
  rough) node film/render.mjs --out out/rough-cut.mp4 --size 1280x720 --samples 5 ;;
  final) node film/render.mjs --out out/component-to-feeder.mp4 --samples 20 --crf 19 ;;
  stills) node film/render.mjs --out out/stills/shot.jpg --samples 48 --stills 3.5,16.8,20.3,41.5,59.5,73.5,82 ;;
  *) echo "film/make.sh rough | final | stills"; exit 2 ;;
esac
