# KiCad footprints

These 24 footprint files come from the KiCad 10 footprint libraries, as the image `kicad/kicad:10.0.9-full` holds them under `/usr/share/kicad/footprints`. They are copied here unchanged so that the product designer can match each part's KiCad model to the land the board room drew: `product/src/kicad.rs` reads their pads and finds the turn and offset that put KiCad's pads on the land's pads.

The 3D models (STEP files) are not copied. `product/make.sh` has KiCad read them from its own image when it exports the board in 3D.

## Licence

The KiCad libraries are under the Creative Commons CC-BY-SA 4.0 licence with an exception. As the KiCad library licence page puts it, using a footprint or a model to make a design, or making a board from one, does not make that design a derived work. The licence binds only the library files themselves. These copies keep that licence. See https://www.kicad.org/libraries/license/.

Each part type's file in `catalogue/parts` names the footprint and the model under `body.kicad`.
