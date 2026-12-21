#!/usr/bin/env python3
"""Builds the firmware anew, twice, and compares it with a record that was kept. Anyone can run this.

    python3 firmware/release.py TWIN [--record results/micro-inverter/release.json]

It says whether the image has the SHA-256 that the record names. Another version of the compiler gives another image, and
then it says which version the record needs. A match shows that the record is of these sources. It can't show what a chip
in somebody's house holds: nothing on the device tells that yet.
"""
import argparse, json, pathlib, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('twin')
    ask.add_argument('--record', type=pathlib.Path, default=HERE.parent / 'results/micro-inverter/release.json')
    given = ask.parse_args()
    kept = json.loads(given.record.read_text())
    made = []
    with tempfile.TemporaryDirectory() as folder:
        for turn in ('one', 'two'):
            place = pathlib.Path(folder) / turn
            subprocess.run([sys.executable, str(HERE / 'build.py'), given.twin, str(place / 'made'), '--cache', str(place / 'cache')], check=True, capture_output=True)
            made.append(json.loads((place / 'made/release.json').read_text()))
    if made[0]['sha256'] != made[1]['sha256']:
        raise SystemExit('FAIL: two builds on this computer differ')
    if made[0]['compiler'] != kept['compiler']:
        raise SystemExit(f'not compared: the record is by {kept["compiler"]}, and here is {made[0]["compiler"]}')
    other = sorted(name for name in {*kept['sources'], *made[0]['sources']} if kept['sources'].get(name) != made[0]['sources'].get(name))
    if made[0]['sha256'] != kept['sha256']:
        raise SystemExit(f'FAIL: {made[0]["sha256"]} is not the record\'s {kept["sha256"]}. Sources that differ: {", ".join(other) or "none"}')
    print(f'PASS: two builds, each with its own library, and the record agree: {kept["sha256"]}')


if __name__ == '__main__':
    main()
