# run: start a program and collect what it says

Rattle's standard library can't start a process. This crate can. It is the adapter behind every port of the Bench that
reaches another program: `git` for the pinned specification today, and later ngspice in Docker, the twin, and the
`claude` command.

```rust
let done = run::run("git", &["-C", "../plugs", "show", "a3e957b:specification/common.json"], None, None)?;
if done.status == run::Status::Exited(0) { /* done.stdout holds the file */ }
```

| Item | What it is |
| --- | --- |
| `run(program, arguments, folder, input) -> Result<Output, String>` | Starts `program` (found on `PATH` if its name has no `/`) with `arguments`, in `folder` or this program's own, with `input` as all of its standard input (`None` is empty). Waits for it to end. `Err` only if it could not be started or a pipe failed. |
| `Output { status, stdout, stderr }` | How it ended, and both outputs, whole. `succeeded()` is `status == Exited(0)`. |
| `Status::Exited(code)`, `Status::Killed(signal)` | As `waitpid` reports it. |
| `error_name(errno)` | A short name for an error's number. |

The child inherits the environment. Every signal is set back to its default and none is blocked, because Rattle's
runtime ignores `SIGPIPE` and a child would inherit that across `exec`.

## How it works

1. Three pipes, made with `O_CLOEXEC` by Rattle's own `pipe2` (`std::os::linux`), so no end leaks into the child but
   the three it is given.
2. `posix_spawnp` (POSIX.1-2008, `<spawn.h>`), with file actions that copy the pipes' ends to 0, 1 and 2, glibc's
   `posix_spawn_file_actions_addchdir_np` for the folder, and attributes that reset the signals.
3. One loop on `poll` that writes the input in pieces of at most `PIPE_BUF` (4096) bytes while it reads both outputs,
   so neither the child nor this program waits on the other however much each writes. A child that closes its input
   early ends the writing (`EPIPE`), not the run.
4. `waitpid` for the status.

## What is proved: nothing

The crate is `proved = False`, as the build rules require of a crate that calls foreign code without listing axioms.
Rattle checks its types and borrows, but no theorem covers it:

- `posix_spawnp`, the file actions and attributes, the signal sets, `waitpid` and `__errno_location` are the C
  library's, called through Rattle's C interface. The interface takes a foreign function's contract as an axiom, and
  these have none.
- The structs that stand for glibc's `posix_spawn_file_actions_t` (80 bytes), `posix_spawnattr_t` (336) and
  `sigset_t` (128) are byte arrays with margin to spare. Nothing checks those sizes against the headers.
- `pipe2`, `read`, `write`, `poll` and `close` are Rattle's own system calls, with contracts, but this crate is in
  the Rust dialect and proves none of their `requires`.

The tests (`bazel test //run:run_test`) run `git --version`, a program that writes to both streams and exits 3, `cat`
with an input, 3 MB each way through `tee`, an empty input, a folder, a missing program, a signal, and a child that
stops reading.

## Not done yet

1. **A proof.** Closing it would take: contracts on each C import, stating only what POSIX promises (that
   `posix_spawnp` either returns an error number or a child's id; that `waitpid` fills the status), listed as
   `axioms` on the binaries that use the crate so a verdict names them; the loop moved to `.rt` with its invariant (what
   was read is a prefix of what the child wrote; the input sent is a prefix of the input); and a check of the three
   struct sizes against glibc's headers at build time.
2. **Without the C library.** Rattle's `std::os::linux` has no `clone`, `fork` or `execve`. With `clone3` and
   `execve` there, the spawn could be Rattle's own, and its contract a statement about system calls like the rest of
   `os::linux`. The FFI README says an import can't return twice, so `fork` itself is not the way.
3. **A timeout.** ngspice and `claude` can hang. `poll` takes one already; `run` needs a deadline and a `kill`.
4. **An environment of its own.** The child gets this program's. Docker and `claude` may want variables added or
   removed.
