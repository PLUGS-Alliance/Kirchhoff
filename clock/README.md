# clock

The local clock as Python's `datetime` reads it, with no C library call: the time now, the offset of the local zone,
and ISO 8601 both ways. The run log stamps each line with
`datetime.datetime.now().astimezone().replace(microsecond=0).isoformat()`, and its table reads them back with
`datetime.fromisoformat`; this crate does both.

| Module | What it does | Method and source |
|---|---|---|
| `civil.rs` | days from a date and back; leap years; weekdays | Howard Hinnant, *chrono-Compatible Low-Level Date Algorithms* (`days_from_civil`, `civil_from_days`) |
| `zone.rs` | the offset of the local zone at any instant | TZif files, RFC 8536 (version 1 skipped, the 64-bit data and the footer read); a POSIX `TZ` rule (POSIX.1-2017 §8.3) for instants past the last transition; glibc's choices where the RFC leaves one (before the first transition, the first type that is not daylight time; the rule `M3.2.0,M11.1.0` when none is given) |
| `iso.rs` | `isoformat` and `fromisoformat` of `datetime` and `date` | after CPython 3.11 `Modules/_datetimemodule.c`, with its message `Invalid isoformat string: '...'` |
| `lib.rs` | `now()`, `now_text()`, `today()` | `SystemTime::now()`, and the zone from `$TZ`, else `/etc/localtime` |

The zone comes from `$TZ` (a name under `/usr/share/zoneinfo`, a path after `:`, or a POSIX rule), else
`/etc/localtime`, else UTC, as glibc's `tzset` takes it.

## Tests

`bazel test //clock:clock_test`: dates and days agree on every 997th day over about 10,000 years; moments written and read as Python 3.11.3 writes
and reads them; offsets under POSIX rules as `date` gives them (the change hours of `MST7MDT` and of a southern rule
with `/3`).

## Not done yet

- `fromisoformat` of Python 3.11 only: 3.12 reads more forms.
- Leap seconds in a TZif file (the `right/` zones) are skipped.
- No proof beyond memory safety: the day arithmetic would be a good first contract.
