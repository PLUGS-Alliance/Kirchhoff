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
# The box's STEP files, read again by OpenCascade in KiCad's container: each as the model of an otherwise empty board,
# written out as triangles, whose volume and size must match the designer's own.
mkdir -p "$OUT/occ"
for part in base lid; do
  cat > "$OUT/occ/$part.kicad_pcb" <<PCB
(kicad_pcb (version 20240108) (generator "pcbnew") (generator_version "8.0")
  (general (thickness 1.6) (legacy_teardrops no))
  (paper "A3")
  (layers (0 "F.Cu" signal) (31 "B.Cu" signal) (25 "Edge.Cuts" user))
  (setup (pad_to_mask_clearance 0))
  (net 0 "")
  (footprint "box:$part" (layer "F.Cu") (at 0 0)
    (property "Reference" "X1" (at 0 0 0) (layer "F.Cu"))
    (attr smd)
    (model "/w/$part.step" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))
  )
  (gr_rect (start -20 -200) (end 320 20) (layer "Edge.Cuts") (stroke (width 0.1) (type solid)))
)
PCB
  docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -v "$PWD/$OUT:/w" -w /w "$KICAD_IMAGE" \
    kicad-cli pcb export glb --no-board-body -f -o "occ/$part.glb" "occ/$part.kicad_pcb" > /dev/null
done
node product/step-check.mjs "$OUT" || exit 2

# The drawing, printed: the sheets name the font, which sits beside them. Set PLAYWRIGHT to Playwright's index.mjs if it
# is not installed where Node finds it.
mkdir -p "$OUT/fonts"
cp product/viewer/vendor/fonts/AtkinsonHyperlegibleNext.ttf "$OUT/fonts/"
node product/drawing-pdf.mjs "$OUT" || exit 2

# The squeezed 3D files must decode, with meshoptimizer's own decoder, to what the plain ones hold.
node product/viewer/meshopt-check.mjs product/viewer/vendor/meshopt/meshopt_decoder.module.js "$OUT" || exit 2

mkdir -p "$OUT/viewer"
cp product/viewer/index.html product/viewer/photo.js "$OUT/viewer/"
cp -r product/viewer/vendor "$OUT/viewer/"
for f in board-view.glb board-view-plain.glb face-top-colour.png face-top-finish.png face-bottom-colour.png face-bottom-finish.png board-kicad.glb board-kicad-plain.glb product.glb product-plain.glb labels.json shapes.json findings-land.json findings-fit.json findings-insulation.json findings-picture.json; do
  [ -f "$OUT/$f" ] && cp "$OUT/$f" "$OUT/viewer/"
done
echo "viewer: $OUT/viewer/index.html"
exit $verdict
