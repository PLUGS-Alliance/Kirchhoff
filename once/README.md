# once: each fact is written once

`once/once.json` lists the facts that were once written in more than one place and are now written in one (DATA-MODEL.md,
"Facts written once"). Each fact has its home, and the patterns that found a second copy before. `//once` reads every
file that git tracks and fails when a home no longer holds its fact, or when another file has a copy.

```sh
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //once
bazel-bin/once/once            # from the repository's root, or with KIRCHHOFF_ROOT set
bazel test --disk_cache=$HOME/.cache/kirchhoff-disk-cache //once:live_test
```

It prints one line and exits 0 when each fact is written once. Otherwise it writes each fault to standard error, in
the words bench/test.py used, and exits 1. It exits 2 when it can't read the table or start git.

These files may quote a fact, and are not read: `once/once.json` itself, anything under `results/` or `fixtures/`, any file in a run's own folder under `runs/` (`runs/<run>/...`, what that run found), any
path with a `given/`, `golden/` or `tests/` folder, and files that end in `tests.rs`, `.md`, `.svg`, `.html`, `.jsonl`,
`.woff2`, `.pdf`, `.png` or `.txt`. A file that is not UTF-8 is passed over, as Python passed it over.

To add a fact, add a row to `once/once.json`: the fact in words, its home, and one or more patterns in Python's `re` language as //pyre reads it.

A home is written in one of three ways:

- a file, such as `engine/engine.json`;
- a name with one `*`, such as `devices/*.json`, for a fact that each device or each class has of its own;
- `@` and a key of the class files, such as `@files.family`, for the file that each class names there (classes/README.md).

Of a home that stands for several files, one at least must hold the fact, and each may. So a second class can have its own
family file, and a copy anywhere else is still a fault.

## Where it came from

It was `each_fact_is_written_once` in `bench/test.py`, which was retired on 21 December 2026. The table moved here as it
was, with one change: //pyre has no back references, so `(['"])loss\1` became `(?:'loss'|"loss")`, which finds the same
text.

On 21 December, on the tree of the commit that added it, both found the same two "copies": the table itself, still in
`bench/test.py`, which the Python passed over under its own name. With `bench/test.py` gone, both hold.

## Tactical calls, and why

1. **A package of its own, not a test in checks/.** checks/ holds the design checks, which read a device. This reads
   the repository.
2. **The table is JSON, not Rust.** A fact's home is a data file, and so is the list of facts. The patterns are read by
   //pyre, which reads Python's `re` language, so the table could be read by either language.
3. **It runs on the working tree (`live.bzl`, `tree = True`).** It must read every tracked file of every package and ask
   git which files are tracked; a test's `data` can't name files in other packages' folders. So the test runs outside
   the sandbox and is never cached.
4. **`git ls-files -z`.** The Python split git's output on white space. No tracked name has a space today, so both read
   the same files; `-z` keeps a name with a space whole.
5. **//pyre passes over a place whose character can't begin a match.** Without this, the check took 28 s; with it,
   6 s. What is found is the same: pyre's own tests and the viewer's pass.
