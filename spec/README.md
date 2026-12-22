# spec: the specification port, in Rattle

What a design is graded against, kept apart from the design and from the grader. This is the Rattle port of
`bench/spec.py`, and it prints what that printed. `bench/spec.py` was retired on 21 December 2026, with the full run's
Python that imported it (`BENCH-IN-RATTLE.md`); its last version is in git's history. See `ENGINE.md` for the three inputs that meet when a design is graded,
and `DATA-MODEL.md` (on `whole-bench`) for the ports and adapters.

```
bazel run //spec -- check                                  # the pin, PLUGS's files and the limits file agree
bazel run //spec -- limits [--profile NAME]                # every limit of one profile, in SI units
bazel run //spec -- compose DESIGN OUT [--profile NAME]    # the design with the limits that the twin reads
bazel run //spec -- profiles                               # the profiles there are
```

Outside `bazel run`, run `bazel-bin/spec/spec` in the repository, or anywhere with `KIRCHHOFF_ROOT` set. PLUGS's
repository is `$PLUGS_REPOSITORY`, or a folder named `plugs` beside the root or beside its parent.

## Three crates: core, adapter, front door

| Crate | What it holds | Reads files or starts programs | Proved |
| --- | --- | --- | --- |
| `//spec/core:spec_core` | every decision: the pin's checks, the profiles, a limit by key, `compose`, `check`'s problems, what each command prints | no | in part: which figure a limit is (`select.rt`) is proved correct; the rest is proved safe only (memory, no overflow); see "What is proved" |
| `//spec/pinned:spec_pinned` | the first adapter: reads the pin and `requirements/limits/CLASS.json`, and PLUGS's files with `git show COMMIT:PATH` through `//run` | yes | no: it calls the C library through `//run` |
| `//spec:spec` | the command line | through the adapter | no |

The core's port is the trait `Specification`: `limit(key, profile)`, `rules(profile)`, `row(key)`, `profiles()`.
`Spec` is its one implementation today. The core gets its facts from an adapter as JSON values and bytes, so a later
adapter (a `limits` block in PLUGS's own class file, say) hands it the same facts and nothing in the core changes.

## What it does, and the rules behind it

**The pin.** `requirements/specification.json` names PLUGS's class files by commit and by SHA-256 (NIST FIPS 180-4,
*Secure Hash Standard*, 2015; see `//sha256`). The adapter fetches each with `git show COMMIT:PATH`, and the core
refuses one whose digest differs: `PATH at COMMIT has sha256 GOT, and the pin says WANT`. A file that is not at the
commit is refused. Without PLUGS's repository, `check` refuses and the other commands go on, and `compose` writes
`not checked: no copy of PLUGS's repository` into what it writes.

**The limits file.** Where it is, `requirements/limits/CLASS.json` from the repository's root, is the port's to say:
`spec_pinned::limits_path(class)` (and `bench/spec.py`'s `limits_path(cls)`, until 21 December 2026). The stamps of the stages and the engine's disk
adapter ask there; none builds the path itself. It must say, under `of`, that it was read from a file the pin names,
with the pin's sha256 for it. Otherwise it is refused.

**A profile** is one utility's column of the class's `settings_by_utility`. Its rules are the class's rules with the
profile's own over them: a key the profile has takes the profile's figure, in the class's place in the order; a key
only the profile has comes at the end. This is Python's `dict.update`. With no profile named, or an empty name, the
default is used: the limits file's `default`, or its first profile. An unknown profile is refused.

**A limit** by key under a profile is, in order: the profile's rules (as above), then the Bench's own figures
(`bench`). A key in neither is refused, `the CLASS class has no limit 'KEY'`, and never defaulted. A table missing is
refused too.

**An amount.** A figure is `[amount, mark, source]` or the amount alone. The amount is read as
`\s*(-?[0-9.]+(?:e-?\d+)?)\s*(\S*)\s*$`: a decimal number, then a unit.

- The number is read as the nearest double, ties to even (IEEE 754's round to nearest; Python's `float()` and Rattle's
  `f64::from_str` both promise it).
- `%` divides by 100. No unit, `degC`, `K`, `readings`, `half-cycles`, `cycles` and `x` keep the number. `min` is
  60 s and `h` 3600 s.
- Otherwise the unit is an SI prefix and a base unit. The prefixes are those of the SI Brochure (BIPM, 9th edition,
  2019, section 3): p 10^-12, n 10^-9, u (for micro) 10^-6, m 10^-3, k 10^3, M 10^6, G 10^9. The base units are `Hz`,
  `V`, `A`, `W`, `s`, `ohm`, `F`, `H`, `J`, `A2s`, `VA` and `Wh`, tried longest first. The number is multiplied by the
  prefix's double once, so `160 ms` is the double nearest 160 times the double nearest 0.001. `Wh` stays watt-hours.
- Anything else is refused: `'5 furlongs' has a unit that this reader does not know`.
- A number in the file is read through Python's `str()`, so 1e16 and up, which Python writes `1e+16`, are refused as
  an unknown unit `e+16`. This port keeps that, to stay equal; it is a fault of the Python reader worth fixing in both.

**compose** copies the design, refuses one that holds its own `rules` (a design says what it is and carries; its
limits come from the specification), adds the profile's `rules`, gives each profile that the design carries settings
for (named in its `profiles.order`, and a profile of the limits file) that profile's own rules, and adds
`graded_against`: the specification's line, the profile, the limits file by path and sha256, and how the pin was
checked. It writes JSON as Python's `json.dumps(indent=2, ensure_ascii=False)` does, and a newline.

**check** also finds: a limit's row that names an id (`[A-Z]+[0-9]+`) the class's hard, merit and common rows don't
have; a rule, Bench figure or table with no row, unless marked `ours` or `method`; an amount that can't be read under
any profile; a profile whose column the class's `settings_by_utility` lacks.

**JSON** is RFC 8259, read by the repository's `//json` crate. It keeps a number's text, so a number is read once, by
the reader that needs it.

## Equal to the Python

The two were run side by side on 58 cases by a script kept outside the repository: every command on the worktree's own
files; `compose` of the device file and of two built hand-ins (`bench/reference.json`, `bench/last-night.json`, built
by `family.build`) with their rules removed, under each of four profiles; the same with their rules (refused); a
fixture of numbers and texts that JSON readers often differ on; a fixture with four profiles; another default; a pinned
file with another sha256; a limits file read from another file, or with no `of`; no PLUGS repository; a repository
without the commit; and a limits file with each kind of problem. Standard output, standard error and the exit status
were compared byte for byte, and `compose`'s files as bytes and as parsed JSON, numbers to 1e-12 relative.

On 20 December 2026, 56 of the 58 were the same in every byte, and every file that `compose` wrote was the same in every
byte. The other two differ only in standard error, as "Known differences" says: a command line with no command, and
`limits` on a figure that can't be read (the same lines on standard output, then a traceback in Python and a
`refused:` line here). The SHA-256 of the limits file and of PLUGS's class file agree with `sha256sum`.

In the repository, `bazel test //spec/core:spec_core_test` checks the core's promises on a small specification built
in the test, with no file and no Python: a limit is the file's value under the profile; a missing key is refused; an
unknown profile is refused; a profile's rules keep the class's order; a design with rules is refused; `compose` adds
each carried profile's rules; a file with another sha256 is refused; limits read from another file are refused; each
kind of problem that `check` finds; and the exact lines of `limits` and `profiles`.

## Known differences from the Python

- **A command line that can't be read** exits with 2 as `argparse` does, with the same reason, but the usage line names
  `spec` and is not wrapped.
- **An amount that can't be read in `limits`** ends Python with a traceback after the lines before it; this prints the
  same lines, then `refused: ...` with the same reason. Both exit 1.
- **JSON that Python reads and `//json` refuses**: an object with the same name twice (Python keeps the last), nesting
  deeper than 32, `NaN` and `Infinity`.
- **Digits of other scripts** in an amount's exponent, and the few characters Python's `\s` and Rust's
  `is_whitespace` disagree on (U+001C to U+001F), are read differently. No file has them.
- **Python's `repr` of a text** escapes the characters it can't print; this escapes controls, separators and the common
  format characters, which is the same for every text in the files.

## What is proved

`bazel test //spec/core:spec_core_test` builds the core proved, so a build that passes has checked these:

- **Which figure a limit is** (`src/select.rt`, proofs in `proofs/`). `Spec::limit` takes its figure from
  `select::choose`, whose contract holds for every list of keys and every key: it answers the profile's own rule `i`
  only if that rule's key is the key; the class's rule `i` only if its key is the key and the profile has none; the
  Bench's figure `i` only if its key is the key and neither the profile nor the class has one; and `Missing`, which
  `limit` refuses, only if none of the three has the key. `position` underneath it is proved the same way, with a loop
  invariant: every place before the one it is at holds another key. The check was shown to bite: a `choose` that
  answers the class for the profile's key, and a `position` with its comparison turned round, each fail the build.
- **The rest of the core is proved safe**: no read out of bounds, no overflow, no use after free. Not correct.

What the proof does not cover: that `own`, `class` and `bench` are the right three lists (the profile's `rules`, the
limits file's `rules` and its `bench`), and that the figure is read correctly as an amount. Those are plain code,
tested in `src/tests.rs` and side by side with the Python.

## Not done yet

1. **More of the core proved.** Next: an amount, as a function from the text to a rational number, proved against
   the grammar above; `compose` adds nothing but `rules`, the carried profiles' `rules` and `graded_against`; a file
   whose digest differs from the pin's is refused. Each needs the JSON value modelled in AnTT, which the `json`
   crate does not have yet.
2. **An amount's value as exact arithmetic.** It is a double today, as in Python. The `units` crate holds amounts as
   whole steps; a limit could be read there, exactly, with the double kept only for the comparison with Python.
3. **SHA-256 against FIPS 180-4 as a proof** (see `sha256/README.md`).
4. **The callers.** Done on 21 December 2026: the grading group's Python and the full run's went that day, and with
   them `bench/spec.py`. The engine, `classspec/`, `place/`, //fullrun, //firmware_build, //spoil and //planted read
   this port.
5. **The adapter's proof.** It starts `git` through `//run`, which no proof covers (see `run/README.md`).
