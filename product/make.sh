#!/bin/bash
# Makes the whole product for one device: the board for KiCad with a model in each part, KiCad's 3D picture of the board,
# the product's own solids and checks, and the viewer. Run it from the repository's root after the twin's board station:
#   product/make.sh products/micro-inverter.json results/micro-inverter
# KiCad runs in its own container because Rattle starts no programs; it is a yardstick and a picture here, never a judge.
set -euo pipefail
PRODUCT=${1:-products/micro-inverter.json}
RESULTS=${2:-results/micro-inverter}
KICAD_IMAGE=${KICAD_IMAGE:-kicad/kicad:10.0.9-full}
BAZEL=${BAZEL:-bazel}
OUT="$RESULTS/product"

"$BAZEL" build //product:product
bazel-bin/product/product kicad "$PRODUCT" "$RESULTS"

# KiCad's own 3D models of the parts are STEP files in its image, under CC-BY-SA 4.0 with an exception for what is made
# with them. They are read there and never copied here.
docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -e KICAD10_3DMODEL_DIR=/usr/share/kicad/3dmodels \
  -v "$PWD/$OUT:/w" -w /w "$KICAD_IMAGE" \
  kicad-cli pcb export glb --subst-models --include-tracks --include-pads --include-zones \
    --include-silkscreen --include-soldermask -o board.glb board3d.kicad_pcb
if [ "${STEP:-0}" = "1" ]; then
  docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -e KICAD10_3DMODEL_DIR=/usr/share/kicad/3dmodels \
    -v "$PWD/$OUT:/w" -w /w "$KICAD_IMAGE" \
    kicad-cli pcb export step --subst-models -o board.step board3d.kicad_pcb
fi

set +e
bazel-bin/product/product check "$PRODUCT" "$RESULTS"
verdict=$?
set -e
# The squeezed 3D files must decode, with meshoptimizer's own decoder, to what the plain ones hold.
node product/viewer/meshopt-check.mjs product/viewer/vendor/meshopt/meshopt_decoder.module.js "$OUT" || exit 2

mkdir -p "$OUT/viewer"
cp product/viewer/index.html "$OUT/viewer/"
cp -r product/viewer/vendor "$OUT/viewer/"
for f in board-view.glb board-view-plain.glb product.glb product-plain.glb labels.json findings-fit.json findings-insulation.json findings-picture.json; do
  [ -f "$OUT/$f" ] && cp "$OUT/$f" "$OUT/viewer/"
done
echo "viewer: $OUT/viewer/index.html"
exit $verdict
