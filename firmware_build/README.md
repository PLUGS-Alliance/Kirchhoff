# firmware_build

firmware/build.py and firmware/release.py in Rattle: builds the firmware for the chip from the proved control code and
the device file, and checks that a build is the release on record. Both Python files were retired on 21 December 2026,
once these had matched them on a full run (`BENCH-IN-RATTLE.md`). Their last version is in git's history.

    bazel-bin/firmware_build/build TWIN OUT [--source FOLDER] [--control FOLDER] [--device FILE] [--level 2]
                                   [--setting OLD NEW]... [--cache FOLDER]
    bazel-bin/firmware_build/release TWIN [--record RECORD]

It writes OUT/firmware.bin, OUT/symbols.json and OUT/release.json, and prints `N bytes, by rustc VERSION at level L`,
as build.py did. The twin (for `settings.rs`) and rustc are started through //run. //fullrun's carry and
//firmware_planted call `build` in their own process.

`release` builds the firmware twice, each time with a library of Rust's core of its own, built anew in a temporary
folder, and compares the two builds with each other and with the record (by default firmware/build.json's
`release.record`, `results/micro-inverter/release.json`). It prints `PASS: ...` and exits 0, or says why not and exits 1:
the two builds differ; another compiler made the record (not compared); or the image is not the record's, with the
sources whose hashes differ.

| Part | What it holds |
|---|---|
| `//firmware_build/core` | pure: leaving out the contracts, the ELF file's image and names, the program's sum, symbols.json and release.json, and release's verdict (`release.rs`) |
| `//firmware_build` | the adapter: copies the sources, starts the twin and rustc, writes the files |
| `//firmware_build:build` | the command line, as build.py's `argparse` read it |
| `//firmware_build:release` | release.py's command line: two builds in a temporary folder, then the verdict |

## Where the facts are

firmware/build.json holds what build.py held as literals, and the record that `release` reads by default: the target (`thumbv7em-none-eabi`), the flash's first address,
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
- **`release` builds in its own process**, through the same `build` as the command line, where release.py started
  `python3 firmware/build.py` twice. A build that fails ends `release` with the build's own message and 1; release.py
  ended with a traceback of `CalledProcessError`.
- **The record's default is data**: firmware/build.json's `release.record`, where release.py held the path as a literal.

## What is proved, and what is only checked

Nothing here has a contract of its own: the core is proved memory-safe (a pure Rattle crate), and the adapter calls C
through //run, so it is not proved. Checked:

- `bazel test //firmware_build/core:all`: leaving out the contracts and the sum, against build.py's own functions; and
  release's verdict on eight cases, each with release.py's own answer (a stand-in build.py gave it the release.json files):
  a pass, two builds that differ, another compiler, another image with three sources that differ and with none, and a
  record or a build without `sha256`, `sources` or `compiler`, which end with Python's `KeyError`.
- A whole build against build.py's: firmware.bin, symbols.json, release.json, the composed device and the sources, byte
  for byte, with a warm cache; and the same commands (twin, rustc). Also through //firmware_planted at levels 2 and s,
  with `--setting` and with a changed device and board.
- Again on 21 December 2026, before the Python went, on the tree of that day's full run (a6bcdcf, the firmware of
  13,176 bytes): `build` and build.py into the same folder in turn, the same 14 files byte for byte and the same line;
  `release` and release.py against the run's own record, each `PASS` with its sha256 (54710bb0…), the same line,
  nothing on stderr, exit 0.

## Not done yet

- A build with an empty cache was compared with build.py's only through `release`: on 21 December 2026, twice, both
  languages built the image twice with a library of their own, built anew, and each got the record's sha256. The
  library's own files were not compared.
