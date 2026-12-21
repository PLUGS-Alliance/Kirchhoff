#!/usr/bin/env python3
"""Tries what an agent might get wrong, and checks that each try is refused by name and changes nothing.

    python3 tests/refusals.py SERVER

The tries are in server_tests/tries/refusals/, which the Rattle tests in server_tests/ read too. Each file holds
sessions, each on a board of its own, and each step of a session is one of these:

  {"calls": NAME, "with": {...}}            make every call of a named list; each has to be taken. "example" is the
                                            example of example/switched_load.py. {"$": KEY} in a list is the value of
                                            KEY in "with", or else in the list's "defaults"
  {"call": TOOL, "args": {...}}             it has to be taken
  {"try": T, "call": ...}                   it has to be taken, and that is the check
  {"try": T, "call": ..., "says": W}        it has to be taken, and say W
  {"try": T, "call": ..., "refused": W}     it has to be refused with W, and the board has to stay as it was
  {"try": T, "call": ..., "answers": W}     taken or refused, the answer has to say W
  {"try": T, "unwritten": ENDING}           no file with this ending was written beside the log
  "checks": [...]                           more checks on the same call's answer
"""

import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
TRIES = HERE.parent / "server_tests" / "tries" / "refusals"
sys.path[:0] = [str(HERE), str(HERE.parent / "example")]
from client import Refused, Server  # noqa: E402
from switched_load import draw  # noqa: E402

binary = sys.argv[1]
passed = 0


def check(name, good, detail=""):
    global passed
    if not good:
        sys.exit(f"FAIL {name}: {detail}")
    passed += 1
    print(f"ok   {name}")


def refused(server, title, words, tool, /, **args):
    """The call has to be refused with these words, and the board has to stay as it was."""
    before = server.call("describe")
    try:
        said = server.call(tool, **args)
    except Refused as fault:
        check(title, words in str(fault), f"refused, but with: {fault}")
    else:
        check(title, False, f"accepted: {said}")
    check(f"{title}: nothing changed", server.call("describe") == before)


def filled(value, given):
    """A call of a named list, with each {"$": KEY} replaced by its value."""
    if isinstance(value, dict):
        if list(value) == ["$"]:
            return given[value["$"]]
        return {key: filled(item, given) for key, item in value.items()}
    if isinstance(value, list):
        return [filled(item, given) for item in value]
    return value


def calls(server, boards, name, change):
    if name == "example":
        draw(server.call)
        return
    given = dict(boards[name].get("defaults", {}), **change)
    for tool, args in boards[name]["calls"]:
        server.call(tool, **filled(args, given))


def more(said, checks):
    """More checks on one answer."""
    for c in checks:
        if "has" in c:
            check(c["try"], c["has"] in said, said)
        else:
            # A net between resistors, against its worst corner worked out here.
            worst = c["peak"] * c["low"] / (c["low"] + 2 * c["high"])
            pattern = rf"^{re.escape(c['net'])}: (\S+) to (\S+) V, {re.escape(c['proved'])}"
            least, most = map(float, re.search(pattern, said, re.M).groups())
            check(c["try"], worst <= most <= c["wider"] * worst and least == -most, said)


def step(server, folder, log, boards, s):
    if "calls" in s:
        calls(server, boards, s["calls"], s.get("with", {}))
    elif "unwritten" in s:
        check(s["try"], not (folder / (log + s["unwritten"])).exists())
    elif "refused" in s:
        refused(server, s["try"], s["refused"], s["call"], **s.get("args", {}))
    elif "says" in s:
        check(s["try"], s["says"] in server.call(s["call"], **s.get("args", {})))
    elif "answers" in s:
        try:
            said = server.call(s["call"], **s.get("args", {}))
        except Refused as fault:
            said = str(fault)
        check(s["try"], s["answers"] in said, said)
    else:
        said = server.call(s["call"], **s.get("args", {}))
        if "try" in s:
            check(s["try"], True)
        more(said, s.get("checks", []))


with tempfile.TemporaryDirectory() as folder:
    folder = pathlib.Path(folder)

    for name in ("1-example.json", "2-fused.json", "3-schematic.json"):
        tries = json.loads((TRIES / name).read_text())
        for session in tries["sessions"]:
            path = folder / (session["log"] + ".jsonl")
            path.unlink(missing_ok=True)
            with Server(binary, path) as server:
                for s in session["steps"]:
                    step(server, folder, session["log"], tries.get("boards", {}), s)

    server_only = json.loads((TRIES / "4-server.json").read_text())

    # The log is the board: opening it again gives the same one, and a change by hand gets the same checks.
    logs = server_only["logs"]
    path = folder / (logs["log"] + ".jsonl")
    with Server(binary, path) as server:
        calls(server, {}, logs["calls"], {})
        whole = server.call("describe")
    with Server(binary, path) as server:
        check(logs["same"], server.call("describe") == whole)
    moved = logs["moved"]
    lines = path.read_text().splitlines()
    for at, line in enumerate(lines):
        if json.loads(line)["tool"] == moved["tool"]:
            break
    entry = json.loads(lines[at])
    entry["args"].update(moved["set"])
    path.write_text("\n".join(lines[:at] + [json.dumps(entry)] + lines[at + 1:]) + "\n")
    try:
        Server(binary, path)
    except RuntimeError as fault:
        check(moved["try"], f"status {moved['status']}" in str(fault), fault)
    else:
        check(moved["try"], False)

    # Refused calls write nothing to the log: a server opened again on it makes them, and the log keeps its bytes and
    # opens as the board it was.
    refused_calls = server_only["refused"]
    path = folder / (refused_calls["log"] + ".jsonl")
    path.unlink(missing_ok=True)
    with Server(binary, path) as server:
        calls(server, {}, refused_calls["calls"], {})
        before = server.call("describe")
    logged = path.read_bytes()
    said = []
    with Server(binary, path) as server:
        for t in refused_calls["tries"]:
            try:
                said.append((False, server.call(t["call"], **t.get("args", {}))))
            except Refused as fault:
                said.append((True, str(fault)))
    listed = refused_calls["tries"]
    check(refused_calls["each"], all(no and t["refused"] in words for (no, words), t in zip(said, listed)), said)
    check(refused_calls["unlogged"], path.read_bytes() == logged, path.read_text())
    try:
        with Server(binary, path) as server:
            again = server.call("describe")
    except RuntimeError as fault:
        again = str(fault)
    check(refused_calls["same"], again == before, again)

    # Text that isn't a request.
    texts = server_only["texts"]
    with Server(binary, folder / (texts["log"] + ".jsonl")) as server:
        for bad in texts["lines"]:
            if isinstance(bad, dict):
                bad = bad["repeat"] * bad["times"]
            server.process.stdin.write(bad + "\n")
            server.process.stdin.flush()
            if bad in texts["silent"]:
                continue
            answer = json.loads(server.process.stdout.readline())
            check(f"bad text {bad[:12]!r}", "error" in answer, answer)
        check(texts["then"], server.ask("ping", {}) == {})

print(f"{passed} checks passed")
