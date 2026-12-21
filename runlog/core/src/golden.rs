//! Python's own answers, written down by a run of `runs/log.py`'s functions (Python 3.11.3) on a small log made for
//! the test: four parts, one done by an agent, one with `--outside` figures, one never finished, a model with no
//! price, and a finish written in another time zone.

pub const LOG: &str = r#"{"at": "2026-12-20T10:00:00-07:00", "event": "start", "part": "a", "commit": "abc1234", "branch": "b", "tokens": {}, "usd": 0, "who": {"session": {"claude-opus-5-5": {"input": 9970, "write_5m": 99700, "write_1h": 199400, "read": 2991000, "output": 39880}}}, "after": "e3b0c44298fc1c14"}
{"at": "2026-12-20T10:05:00-07:00", "event": "start", "part": "b", "commit": "abc1234", "branch": "b", "who": {"session": {"claude-opus-5-5": {"input": 16949, "write_5m": 149550, "write_1h": 259220, "read": 4087700, "output": 76769}}, "x1": {"claude-sonnet-5-5": {"input": 997, "write_5m": 1994, "write_1h": 2991, "read": 3988, "output": 4985}}}, "after": "840c3a1c44128554"}
{"at": "2026-12-20T10:07:30-07:00", "event": "start", "part": "c", "commit": "abc1234", "branch": "b", "who": {"session": {"claude-opus-5-5": {"input": 19940, "write_5m": 169490, "write_1h": 299100, "read": 4985000, "output": 89730}, "claude-haiku-5-5": {"input": 997, "write_5m": 997, "write_1h": 997, "read": 997, "output": 997}}}, "after": "657b8050287bd023"}
{"at": "2026-12-20T10:20:01-07:00", "event": "finish", "part": "b", "verdict": "kept", "agents": ["x1"], "who": {"session": {"claude-opus-5-5": {"input": 30907, "write_5m": 189430, "write_1h": 332001, "read": 6979997, "output": 122631}, "claude-haiku-5-5": {"input": 1994, "write_5m": 1994, "write_1h": 1994, "read": 1994, "output": 1994}}, "x1": {"claude-sonnet-5-5": {"input": 997997, "write_5m": 1995994, "write_1h": 2993991, "read": 39883988, "output": 4989985}}}, "outside": [{"file": "o.json", "model": "m", "usd": 1.25, "output": 900, "minutes": 1.5}, {"usd": null, "output": 7}], "after": "15e3ce1e601b7f28"}
{"at": "2026-12-20T10:40:00-07:00", "event": "note", "part": "a", "note": "mid", "who": {"session": {"claude-opus-5-5": {"input": 39880, "write_5m": 199400, "write_1h": 398800, "read": 8973000, "output": 149550}, "claude-haiku-5-5": {"input": 2991, "write_5m": 2991, "write_1h": 2991, "read": 2991, "output": 2991}, "other-model": {"input": 997, "write_5m": 0, "write_1h": 0, "read": 0, "output": 997}}}, "after": "5be62f4cbfaa60b0"}
{"at": "2026-12-20T17:40:00+00:00", "event": "finish", "part": "a", "verdict": "done", "who": {"session": {"claude-opus-5-5": {"input": 40877, "write_5m": 200397, "write_1h": 399797, "read": 8973997, "output": 150547}, "claude-haiku-5-5": {"input": 2991, "write_5m": 2991, "write_1h": 2991, "read": 2991, "output": 2991}, "other-model": {"input": 997, "write_5m": 0, "write_1h": 0, "read": 0, "output": 997}}}, "after": "b4dbc9a7c6a8aea6"}
{"at": "2026-12-20T11:00:00-07:00", "event": "finish", "part": "c", "verdict": null, "who": {"session": {"claude-opus-5-5": {"input": 49850, "write_5m": 209370, "write_1h": 408770, "read": 9072700, "output": 159520}, "claude-haiku-5-5": {"input": 2991, "write_5m": 2991, "write_1h": 2991, "read": 2991, "output": 2991}, "other-model": {"input": 997, "write_5m": 0, "write_1h": 0, "read": 0, "output": 997}}}, "after": "9e99ce3c49b26663"}
{"at": "2026-12-20T11:30:00-07:00", "event": "note", "part": "z", "who": {"session": {"claude-opus-5-5": {"input": 1046850, "write_5m": 1206370, "write_1h": 1405770, "read": 19042700, "output": 1156520}, "claude-haiku-5-5": {"input": 2991, "write_5m": 2991, "write_1h": 2991, "read": 2991, "output": 2991}, "other-model": {"input": 997, "write_5m": 0, "write_1h": 0, "read": 0, "output": 997}}}, "after": "8d61372c6d807662"}
{"at": "2026-12-20T11:35:00-07:00", "event": "start", "part": "d", "who": {}, "after": "d9ada250c4fb10bc"}
"#;

pub const TABLE: &str = r#"| Part | Minutes | Output tokens | All tokens | USD at list price | Verdict |
|---|---|---|---|---|---|
| a | 40 | 82,751 | 4,335,454 | 3.31 | done |
| b | 15 | 4,985,907 | 50,847,000 | 74.03 | kept |
| c | 52 | 40,877 | 2,241,754 | 0.73 | None |
| d | 0 | 0 | 0 | 0.00 | open |
| between the parts | 0 | 997,000 | 13,958,000 | 0.00 |  |
"#;
