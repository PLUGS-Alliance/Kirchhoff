# The drawing server

An MCP server for one board, over standard input and output: `bazel-bin/server/server FILE.jsonl`. Every edit it takes
is one line of that log, and opening the log replays its lines through the same API, so a log changed by hand gets the
same checks as an agent does.

| Path | What it is |
|---|---|
| `src/main.rs` | the server: it opens the log, then reads each line of input and writes each answer. Nothing else |
| `session/src/` | the `drawing_server` crate, which the server and `//server_tests` both use |
| `session/src/session.rt` | `Session` and `call`, the dispatch of a tool call, with its proved claims |
| `session/src/dispatch.rs` | each tool as a call to `drawing::api`, and the replay of a log |
| `session/src/protocol.rs` | the MCP messages: one line of JSON-RPC in, at most one line out |
| `session/src/files.rs` | the only code in the crate that reads or writes a file |
| `specs/`, `proofs/` | the crate's specifications and proofs, at the package's root as Rattle reads them |

## What is proved

Building `//server:drawing_server` proves three claims of `call`, whatever the tool, its arguments, the drawing crate's
answers, and whether the disk takes a write:

- `unchanged`: a call refused by the rules (`Refusal::Rules`) leaves the session as it was: its board, its log, and the
  files it wrote.
- `kept`: no refused call changes the board or the log, even one refused because the disk wouldn't take a file
  (`Refusal::Disk`).
- `logged`: a call either leaves the board and the log as they were, or adds exactly one line to the log.

The log in these claims is `Session::log`, the lines this session appended. On disk the same lines go to the file, and
only through `append` in `session.rt`, which adds a line to `log` once the file has taken it, and not before.

What the proofs leave out:

- That the file holds what `files.rs` writes. That is the disk's part.
- That `call` writes nothing but through `append` and `files::write_all`. The crate calls `drawing`, which is in
  Rattle's Rust dialect, so it is unconfined: Rattle would let it do other IO, and proves only what it does to the
  session. The tests in `//server_tests` reopen the log after refused calls, so a server that wrote a refused call to
  the log any other way fails them.
- What `drawing::api` answers, and the MCP messages. The tests check those.

The server's tests are in `../server_tests/`, whose README says what each checks and which faults each catches.
