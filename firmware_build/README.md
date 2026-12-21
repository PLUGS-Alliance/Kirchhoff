# firmware_build

firmware/build.py in Rattle: builds the firmware for the chip from the proved control code and the device file.

    bazel-bin/firmware_build/build TWIN OUT [--source FOLDER] [--control FOLDER] [--device FILE] [--level 2]
                                   [--setting OLD NEW]... [--cache FOLDER]

It writes OUT/firmware.bin, OUT/symbols.json and OUT/release.json, and prints `N bytes, by rustc VERSION at level L`,
as build.py does. The twin (for `settings.rs`) and rustc are started through //run. //fullrun's carry and
//firmware_planted call `build` in their own process.

| Part | What it holds |
|---|---|
| `//firmware_build/core` | pure: leaving out the contracts, the ELF file's image and names, the program's sum, symbols.json and release.json |
| `//firmware_build` | the adapter: copies the sources, starts the twin and rustc, writes the files |
| `//firmware_build:build` | the command line, as build.py's `argparse` reads it |

## Where the facts are

firmware/build.json holds what build.py held as literals: the target (`thumbv7em-none-eabi`), the flash's first address,
the control crate's five files, the defaults of the command line, the linker script, the names `main.rs`, `settings.rs`,
`firmware-settings` and `__image_end`, how Rust's core is built for the chip (edition, level, compiler_builtins' folder,
units, features and `--cfg`s), the program's edition, and what release.json says of each piece of software.

The sum's constants (start at all ones, rotate by 5, multiply by 0x9E3779B1) stay in `core/src/sum.rs`: they are the
program's own method, written in firmware/src/main.rs, not a fact of a device.

## Tactical calls

- **Two variables for rustc.** //run gives a child this program's own environment and no way to add to it, so the
  two builds of Rust's core start `env RUSTC_BOOTSTRAP=1 CARGO_MANIFEST_DIR=… rustc …`. They run only when the cache
  for a version of rustc is empty.
- **`which`** reads the mode's execute bits where Python asks the kernel (`os.access`); they agree for the user's own
  files and for files every user may run.
- **The device is composed** through //spec/pinned, as `spec.composed_path` does.
- **Errors** are build.py's messages, written to standard error with exit code 1. Where Python would stop with a
  traceback, this writes its last line.

## What is proved, and what is only checked

Nothing here has a contract of its own: the core is proved memory-safe (a pure Rattle crate), and the adapter calls C
through //run, so it is not proved. Checked:

- `bazel test //firmware_build/core:all`: leaving out the contracts and the sum, against build.py's own functions.
- A whole build against build.py's: firmware.bin, symbols.json, release.json, the composed device and the sources, byte
  for byte, with a warm cache; and the same commands (twin, rustc). Also through //firmware_planted at levels 2 and s,
  with `--setting` and with a changed device and board.

## Not done yet

- A build with an empty cache (the core and compiler_builtins built anew) has not been compared with build.py's.
- firmware/release.py is not ported.
