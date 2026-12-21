#!/usr/bin/env python3
"""Makes the viewer: one HTML file that shows a device's board, its schematic, what the stations said, and the board in 3D.

    python3 viewer/build.py DEVICE.json RESULTS_DIR OUT.html
    python3 viewer/build.py --check DEVICE.json RESULTS_DIR OUT.html

Everything on the page comes from the files named here. The same files give the same bytes. `--check` makes the page again
in memory and exits with 1 if OUT.html is another one. Python's standard library is all it needs.
"""

import argparse
import base64
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import model  # noqa: E402

OWN = model.FACTS["own"]      # the viewer's own files, whose sums the stamp holds


class Inputs:
    """Reads files and keeps a sum of all that was read, so that the page can say what it was made from. Each file is
    kept under its path from the repository's root, so that two files of one name (the device, its limits and its hints
    are all micro-inverter.json) are two; a file outside the repository, under its name alone, so that no folder of the
    machine it was made on is on the page."""

    def __init__(self, root):
        self.root, self.sums = os.path.abspath(root), {}

    def key(self, path):
        whole = os.path.abspath(path)
        if whole.startswith(self.root + os.sep):
            return whole[len(self.root) + 1:].replace(os.sep, "/")
        return Path(whole).name

    def text(self, path):
        data = Path(path).read_bytes()
        self.sums[self.key(path)] = hashlib.sha256(data).hexdigest()
        return data.decode("utf-8")

    def note(self, name, text):
        self.sums[name] = hashlib.sha256(text.encode()).hexdigest()

    def stamp(self):
        rows = "".join(f"{k} {v}\n" for k, v in sorted(self.sums.items()))
        return hashlib.sha256(rows.encode()).hexdigest()


def commit_of(root, paths):
    """The commit that the inputs are from, and whether they were changed since."""
    def git(*args):
        return subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True, timeout=20)
    try:
        # The last commit that touched the inputs, so that a commit of something else doesn't change the page.
        last = git("log", "-1", "--format=%h", "--abbrev=7", "--", *map(str, paths))
        if last.returncode or not last.stdout.strip():
            return ""
        dirty = git("status", "--porcelain", "--", *map(str, paths)).stdout.strip()
        return last.stdout.strip() + (model.FACTS["dirty"] if dirty else "")
    except (OSError, subprocess.SubprocessError):
        return ""


def make(device, results, sheets=None, commit=None):
    """The page, as text, and its model."""
    device, results = Path(device).resolve(), Path(results).resolve()
    root = HERE.parent
    inputs = Inputs(root)
    made = model.build(device, results, Path(sheets) if sheets else HERE / "sheets", root, inputs)
    own = ["viewer/" + name for name in OWN]
    for name, kept in zip(OWN, own):
        inputs.note(kept, hashlib.sha256((HERE / name).read_bytes()).hexdigest())
    if commit is None:
        commit = commit_of(root, [device] + [results / n for n in (model.FACTS["board_log"], model.FACTS["verdicts"], model.FACTS["findings"]) if (results / n).exists()])
    made["stamp"] = {"hash": inputs.stamp()[:12], "commit": commit, "files": sorted(n for n in inputs.sums if n not in own)}

    read = lambda name: (HERE / name).read_text(encoding="utf-8")
    data = json.dumps(made, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    page = read("page.html")
    font = base64.b64encode((HERE / "font.woff2").read_bytes()).decode()
    holes = {
        "title": escape(made["title"]),
        "rating": escape(made["rating"]),
        "style": read("style.css").replace("{{font}}", font),
        "data": data.replace("<", "\\u003c").replace("\u2028", "\\u2028").replace("\u2029", "\\u2029"),
        "solid": read("solid.js"),
        "scores": read("scores.js"),
        "app": read("app.js"),
        "blocks": "".join(f"<li><b>{escape(b['name'])}</b> {escape(' '.join(b['says']))}</li>" for b in made["sheet"]["blocks"]),
    }
    page = re.sub(r"\{\{(\w+)\}\}", lambda m: holes[m.group(1)], page)
    return page, made


def escape(text):
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def check(device, results, out, sheets=None):
    """Nothing if the page was made from the present inputs, or why not."""
    out = Path(out)
    if not out.exists():
        return f"{out} isn't there"
    old = out.read_text(encoding="utf-8")
    m = re.search(r'"stamp":(\{[^{}]*\})', old)
    if not m:
        return f"{out} has no stamp"
    stamp = json.loads(m.group(1))
    page, made = make(device, results, sheets, commit=stamp["commit"])
    if made["stamp"]["hash"] != stamp["hash"]:
        return f"{out} was made from other inputs: its stamp is {stamp['hash']}, and the present one is {made['stamp']['hash']}"
    if page != old:
        return f"{out} was changed by hand: its stamp is right and its text isn't"
    return None


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("device")
    ask.add_argument("results")
    ask.add_argument("out")
    ask.add_argument("--check", action="store_true", help="say whether OUT was made from the present inputs")
    ask.add_argument("--sheets", help="the folder of the schematic's hints")
    ask.add_argument("--commit", help="the commit to print on the page, in place of what git says")
    args = ask.parse_args()
    if args.check:
        fault = check(args.device, args.results, args.out, args.sheets)
        print(f"out of step: {fault}" if fault else f"{args.out} is in step with its inputs")
        sys.exit(1 if fault else 0)
    page, made = make(args.device, args.results, args.sheets, args.commit)
    Path(args.out).write_text(page, encoding="utf-8")
    board = made["board"]
    print(f"{args.out}: {len(page.encode()) / 1e6:.2f} MB, {len(made['parts'])} parts, {len(made['nets'])} nets, "
          f"{len(made['stations'])} stations, {len(made['findings'])} figures, "
          + (f"{len(board['plates'])} plates, {len(board['tracks'])} tracks, {len(board['vias'])} vias" if board else "no board yet")
          + f", stamp {made['stamp']['hash']}")
    if made["off"] and board:
        print("  not on the board: " + " ".join(made["off"]))


if __name__ == "__main__":
    main()
