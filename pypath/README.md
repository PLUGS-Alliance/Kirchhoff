# pypath

Paths and files as Python 3.11's `pathlib`, `shutil` and `subprocess` (text mode) give them, for the ports of the full
run's scripts: `normal` and `join` as `PurePosixPath`, `resolve` as `Path.resolve()` (links followed, also past the
part that is not there yet), `glob_under` and `glob_in` sorted as `sorted()` sorts paths (part by part, not as text),
`read_text` with universal newlines, `said` as `(stdout + stderr).strip()`, `which`, `copy_tree`, `last_chars`.

It reads and writes through Rattle's own library and starts no program, so it is proved memory-safe. Tested by
`bazel test //pypath:pypath_test` against Python's own answers.

Not done: `which` reads the execute bits, where Python asks the kernel; a pattern may hold one `*` only.
