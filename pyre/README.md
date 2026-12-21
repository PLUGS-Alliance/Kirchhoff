# pyre

Regular expressions as Python 3.11's `re` module reads them, for the part of its language that the viewer and the
papers use. The viewer reads the twin's sentences in `verdicts.txt` by patterns kept in `viewer/viewer.json`; this crate
lets the Rattle port find the same text with the same pattern. It is pure: it reads no file and starts no program.

| What | How |
|---|---|
| The language | literals, `.`, classes with ranges and `\d \s \w \D \S \W`, groups `( )` and `(?: )`, `\|`, `* + ? {n} {n,} {,m} {n,m}` and their lazy forms, `^ $` with `re.M` or without, `\b \B \A \Z`, lookahead `(?= )`, `(?! )`, fixed-width lookbehind `(?<= )`, `(?<! )`. Anything else is refused when compiled. |
| The method | A backtracking machine, as CPython's `sre`: the first alternative first, a greedy repeat gives back one at a time, a lazy one takes one at a time. Lookarounds are atomic and keep their groups, as in Python. Positions are characters, as in a Python `str`. |
| The calls | `match_at_start` (`re.match`), `fullmatch`, `search`, `find_all` (`re.finditer`), `sub` with a function, `split`, `find_texts` (`re.findall`), `escape`. |

## Tests

`src/tests.rs` holds Python 3.11.3's own answers, made by a script kept outside the repository: every pattern in
`viewer/viewer.json` and in the viewer's and papers' code, on the first 14 sections and 45 lines of
`results/micro-inverter/verdicts.txt`, and 18 edge patterns on 15 edge texts; for each, `search`, `match`,
`fullmatch`, `finditer` (each group's span), and on short texts `sub` and `split`. 2,247 cases, all equal.

`bazel test //pyre:pyre_test`. The build proves the crate memory-safe (Rattle's Rust dialect); nothing about what it
matches is proved.

## Tactical calls

- **Its own crate.** A pattern is a fact about another program's text; with this crate the pattern can live in a data
  file that both languages read, and a change of the twin's wording is one change.
- **A part that can repeat and match nothing is refused** (`(a*)*`): Python handles it with a guard this reader
  doesn't have. No pattern here needs it.
- **`\d` is ASCII digits only.** Python's `\d` in a `str` pattern also takes other scripts' digits. The data here are
  ASCII. `\w` and `\s` are Unicode's, as `str.isalnum` and `str.isspace` read them.

## Not done yet

- Named groups, back references, flags inside a pattern (`(?i)`), `re.I`, `re.X`, possessive repeats.
- After an empty match the next search starts one character on. Python's rule (since 3.7) is the same for every pattern
  tried here; patterns that match nothing at many places are not tested.
- No proof of what a pattern matches.
