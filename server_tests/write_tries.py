#!/usr/bin/env python3
"""Writes the boards that tests/score.py draws, and the example's calls, to files that the Rattle tests read.

    python3 server_tests/write_tries.py

score.py draws its boards from a seed with Python's generator, and judges some of them with exact geometry that the
Rattle tests don't repeat. So this writes, for each board, what was drawn and the label it got:

  tries/score/shapes-N.json  [kind a, kind b, face, shape one, shape two, good, distance over the limit, known]
                             a shape is [plate, x0, y0, x1, y1], [level|upright|slant, x0, y0, x1, y1, width] or
                             [via, x, y, size], in whole nanometres
  tries/score/boards.json    [the change's name, good, across, mirrored, dx, dy, the order of the edits or null]
  tries/score/nudged-N.json  [name, good, [[edit, side, new value], ...]]
  tries/score/sets.json      for each set, how many boards and the sha256 of every board as score.py makes it
  given/example.json         the calls of example/switched_load.py's draw, in order

The limits set is drawn from score.json alone, so it has no file. The Rattle tests make each board again from these
and check it against sets.json byte for byte. Each file is at most 30 kB, since Rattle can't yet prove a function that
holds a string of much more than 48 kB.
"""

import hashlib
import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path[:0] = [str(ROOT / "tests"), str(ROOT / "example")]
import score  # noqa: E402
from switched_load import draw  # noqa: E402

PIECE = 30_000


def canonical(case):
    """One board, as the sha256 in sets.json reads it."""
    name, good, edits, last = case
    return json.dumps([name, good, [[tool, args] for tool, args in edits], last], separators=(",", ":"), ensure_ascii=False) + "\n"


def pieces(stem, rows):
    """Writes rows to files of at most PIECE bytes, one row to a line, and removes the old ones."""
    folder = HERE / "tries" / "score"
    for old in folder.glob(f"{stem}-*.json"):
        old.unlink()
    lines = [json.dumps(row, separators=(",", ":")) for row in rows]
    files, now = [], []
    for line in lines:
        if now and sum(len(x) + 2 for x in now) + len(line) + 4 > PIECE:
            files.append(now)
            now = []
        now.append(line)
    files.append(now)
    names = []
    for number, piece in enumerate(files, 1):
        path = folder / f"{stem}-{number}.json"
        path.write_text("[\n" + ",\n".join(piece) + "\n]\n")
        names.append(path.name)
    return names


def shape_row(kind, item):
    args = item["args"]
    if kind == "plate":
        return [kind, args["x0"], args["y0"], args["x1"], args["y1"]]
    if kind == "via":
        return [kind, args["x"], args["y"], args["size"]]
    return [kind, args["x0"], args["y0"], args["x1"], args["y1"], args["width"]]


def traced_shapes(rng, pairs):
    """score.shapes, yielding what it drew as well."""
    wanted = {True: pairs - pairs // 2, False: pairs // 2}
    while any(wanted.values()):
        a, b = rng.choice(score.KINDS), rng.choice(score.KINDS)
        side = "back" if score.through(a, b) and rng.random() < 0.3 else "front"
        kind_one, one = score.shape(rng, 45 * score.MM, 45 * score.MM)
        kind_two, two = score.shape(rng, rng.randrange(25 * score.MM, 70 * score.MM), rng.randrange(25 * score.MM, 70 * score.MM))
        if side == "back" and "via" in (kind_one, kind_two):
            continue
        least, both = score.apart(a, b), one["radius"] + two["radius"]
        far = score.square(one["corners"], two["corners"])
        if not max(0, least + both - score.MM // 2) ** 2 <= far <= (least + both + score.MM // 2) ** 2:
            continue
        good = far >= (least + both) ** 2
        if not wanted[good]:
            continue
        wanted[good] -= 1
        over = float(far) ** 0.5 - least - both
        known = set(score.DATA["known"]["shapes"]) == {kind_one, kind_two} and 0 <= over <= score.DATA["known"]["within"] * score.MM
        row = [a, b, side, shape_row(kind_one, one), shape_row(kind_two, two), good, f"{over / score.MM:+.4f}", known]
        yield row


def traced_nudged(rng, wanted):
    """score.nudged, yielding what it moved as well."""
    whole, left = score.recorded(), {True: wanted // 2, False: wanted // 2}
    mains = [k for k, (tool, _) in enumerate(whole) if tool == "add_plate"]
    while any(left.values()):
        edits, said, moves = list(whole), [], []
        for k in rng.sample(mains, rng.choice([1, 1, 2, 3])):
            side, by = rng.choice(["x0", "y0", "x1", "y1"]), rng.randrange(-1200, 1201) / 1000
            edits[k] = ("add_plate", dict(edits[k][1], **{side: round(edits[k][1][side] + by, 3)}))
            said.append(f"{edits[k][1]['net']} {side} by {by}")
            moves.append([k, side, edits[k][1][side]])
        good = score.keeps(edits)
        if left[good]:
            left[good] -= 1
            yield ["; ".join(said), good, moves]


def main():
    calls = []
    draw(lambda tool, /, **args: calls.append([tool, args]))
    (HERE / "given").mkdir(exist_ok=True)
    (HERE / "given" / "example.json").write_text("[\n" + ",\n".join(json.dumps(c) for c in calls) + "\n]\n")

    # Two generators from one seed: one for score.py's own sets, one for the traced copies, which have to agree.
    ours, twin = random.Random(score.DATA["seed"]), random.Random(score.DATA["seed"])
    sets = {}

    def record(title, cases):
        text = "".join(canonical(case) for case in cases)
        sets[title] = {"boards": len(cases), "sha256": hashlib.sha256(text.encode()).hexdigest()}

    record("limits", list(score.limits()))

    pairs = score.DATA["pairs"]
    cases, rows = list(score.shapes(ours, pairs)), list(traced_shapes(twin, pairs))
    for case, row in zip(cases, rows):
        assert case[1] == row[5] and case[0].endswith(f", {row[2]}, {row[6]} mm from the limit"), (case[0], row)
    assert len(cases) == len(rows)
    record("shapes", cases)
    files = {"shapes": pieces("shapes", rows)}

    # boards: what moved and shuffled were given, as score.boards calls them.
    given, orders = [], []
    moved, shuffled = score.moved, score.shuffled

    def moved_traced(edits, flip, mirror, dx, dy):
        given.append([flip, mirror, dx, dy])
        return moved(edits, flip, mirror, dx, dy)

    def shuffled_traced(rng, edits):
        tagged = [(tool, args, at) for at, (tool, args) in enumerate(edits)]
        out = shuffled(rng, tagged)
        orders.append([at for _, _, at in out])
        return [(tool, args) for tool, args, _ in out]

    score.moved, score.shuffled = moved_traced, shuffled_traced
    try:
        cases = list(score.boards(ours))
        given.clear(), orders.clear()
        twins = list(score.boards(twin))
    finally:
        score.moved, score.shuffled = moved, shuffled
    assert [canonical(c) for c in cases] == [canonical(c) for c in twins]
    rows, shuffles = [], iter(orders)
    names = [(good, name) for _ in range(4) for good, changes in ((True, score.GOOD), (False, score.BAD)) for name in changes]
    for (good, name), case, (flip, mirror, dx, dy) in zip(names, cases, given):
        turned = flip or mirror or dx or dy
        rows.append([name, good, flip, mirror, dx, dy, next(shuffles) if turned else None])
        assert case[0].startswith(name + ", ") and case[1] == good
    record("boards", cases)
    (HERE / "tries" / "score" / "boards.json").write_text("[\n" + ",\n".join(json.dumps(r, separators=(",", ":")) for r in rows) + "\n]\n")

    nudges = score.DATA["nudged"]
    cases, rows = list(score.nudged(ours, nudges)), list(traced_nudged(twin, nudges))
    assert [(c[0], c[1]) for c in cases] == [(r[0], r[1]) for r in rows] and len(cases) == len(rows)
    record("nudged", cases)
    files["nudged"] = pieces("nudged", rows)

    (HERE / "tries" / "score" / "sets.json").write_text(json.dumps({
        "about": "For each set, how many boards it has, and the sha256 of every board as tests/score.py makes it: one line each of "
                 "json.dumps([name, good, [[tool, args], ...], last call], separators=(',', ':'), ensure_ascii=False).",
        "sets": sets, "files": files}, indent=1) + "\n")
    for title, made in sets.items():
        print(f"{title:8}{made['boards']:6}  {made['sha256']}")


if __name__ == "__main__":
    main()
