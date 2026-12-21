# page_safe

The promises of the viewer's page, proved. `specs/Lib.antt` says what each one means.

| Function | Proved: |
| --- | --- |
| `escape(text)` | No byte of the result is `<`, `>` or `"` (`Escaped`). |
| `guard(data)` | No byte of the result is `<` (`Without ... 60`). |
| `takes(ours, theirs)` | If it is true, `ours ≤ theirs`. If it is false, `theirs < ours`. |

viewer_build's `page.rs` writes the page's words through `escape`, and the model's JSON through `guard`. Its
`model.rs` merges findings.json's verdicts through `takes`.

## How it is proved

- `proofs/Invariants.antt` gives each loop's invariant: the bytes written so far already keep the promise.
- `proofs/Lib.antt` proves each round of each loop, one pushed byte at a time. It uses one lemma: a byte other than
  `b`, pushed onto a text without `b`, leaves it without `b`.
- The tactic proves the rest: each loop's start and end, and `takes`.

## What is not proved here

- That viewer_build calls these functions where the page needs them. Its tests and the byte-for-byte comparison with
  the Python check that.
- How a browser reads the page.
