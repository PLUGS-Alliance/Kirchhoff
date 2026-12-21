# pyjson

JSON, numbers, texts and command lines as Python 3.11 reads and writes them, so that a Rattle port of a Bench tool
prints what the Python tool printed, byte for byte. It is pure: it reads no file and starts no program.

| Module | What it does | Method and source |
|---|---|---|
| `value.rs` | `json.loads` with Python's messages and positions; `json.dumps` with and without `indent` | after CPython 3.11 `Modules/_json.c` (the C scanner) and `Lib/json/encoder.py`: `ensure_ascii`, `', '` and `': '` separators, `NaN` and `Infinity`, a name given twice keeps its first place and its last value |
| `format.rs` | `repr` of a float; the formats `.Nf`, `,.Nf`, `.N%`, `g`; `round(x, n)` and `round(x)`; `int` and `float` arithmetic | every double written as its exact decimal (m·2^e as m·5^−e·10^e), then rounded half to even, as CPython's `dtoa.c` does |
| `text.rs` | `str.splitlines`, `str.strip`, text-mode newlines, `repr` and `str` of a value | the line ends and blanks of CPython's `unicodeobject.c` |
| `args.rs` | `argparse`'s reading of a command line, its messages, and its wrapping of a usage line | after CPython 3.11 `Lib/argparse.py`: `_parse_optional`, `_match_arguments_partial`, `consume_optional`, `_format_usage` |

## Tests

`src/golden.rs` holds Python 3.11.3's own answers, made by a script kept outside the repository: 223 doubles in 11
formats each, 38 JSON texts (read or refused, with the message), texts written as JSON, and texts split into lines.
`src/tests.rs` checks each against them, and checks `argparse`'s answers for `runs/log.py`'s command line.

`bazel test //pyjson:pyjson_test`. The build proves the crate memory-safe (Rattle's Rust dialect).

## Tactical calls

- **Its own JSON parser.** The `json` crate refuses a name given twice and more than 32 levels; Python takes both.
- **`int` within 128 bits.** Python's `int` has no bound. Token counts and dollars are far inside 2^127.
- **`int / int` through doubles.** Exact for both below 2^53, which covers every count here.
- **The usage and help texts are the caller's.** `argparse` writes them from the parser; `args::usage` wraps the
  usage line as `argparse` does, at `$COLUMNS` − 2 or 78.

## Not done yet

- A lone surrogate such as `"\ud800"` becomes U+FFFD; Python keeps it. Rattle's text is UTF-8 and can't hold one.
- Nesting deeper than 990 levels is refused with a message; Python raises `RecursionError` near 1000.
- `argparse` reads the terminal's width when `$COLUMNS` is not set; this takes 80. A help text is not wrapped here.
- `argparse`: prefix matching of single-dash options (`-hx`), `nargs='+'`, and `fromfile_prefix_chars` are not read.
- `float(text)` reads through Rust's parser after Python's checks of `_`; text that Python reads and Rust refuses
  (none found) would be refused.
