#!/usr/bin/env bash
# A cut, by one command: film/cuts/make.sh kirchhoff | plugs | clip   [rough | final]
# The two cover stills:   film/cuts/make.sh covers
# It writes out/cuts/NAME.mp4, a smaller NAME-phone.mp4 for a page, NAME.srt and NAME-voice.txt. The pictures come from the saved
# runs, so no simulation is run. It needs the program's bytes, firmware.bin, in out/firmware or the folder that IMAGE names.
set -euo pipefail
cd "$(dirname "$0")/../.."
NAME=$1 HOW=${2:-final} OUT=out/cuts
film/build.sh out/film
if [ "$NAME" = covers ]; then node film/render.mjs --cut covers --out "$OUT/cover.jpg" --samples 48 --stills 2,8; exit; fi
python3 film/cuts/words.py "$NAME" "$OUT"
SIZE=$(python3 -c "import json,sys; w,h=json.load(open('film/cuts/$NAME.json')).get('size',[1920,1080]); print(f'{w}x{h}')")
if [ "$HOW" = rough ]; then
  node film/render.mjs --cut "$NAME" --out "$OUT/$NAME-rough.mp4" --size "$(python3 -c "w,h=map(int,'$SIZE'.split('x')); print(f'{w*2//3}x{h*2//3}')")" --samples 4
else
  node film/render.mjs --cut "$NAME" --out "$OUT/$NAME.mp4" --size "$SIZE" --samples 16 --crf 17
  "${FFMPEG:-ffmpeg}" -y -loglevel error -i "$OUT/$NAME.mp4" -vf "scale=trunc(iw*2/3/2)*2:-2" -c:v libx264 -preset slow -crf 23 -pix_fmt yuv420p -movflags +faststart "$OUT/$NAME-phone.mp4"
fi
