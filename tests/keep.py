#!/usr/bin/env python3
"""Puts a whole run into the results that the repository keeps, and that the viewer reads.

    python3 tests/keep.py CARRIED ROOMS RESULTS

CARRIED is the folder that `carry.py` filled, ROOMS the one of `bench/rooms.py`, and RESULTS such as
`results/micro-inverter`. `verdicts.txt` holds what each room of the twin printed, and `findings.json` the figures of the
rooms that write them one by one.
"""
import json, pathlib, shutil, sys

TWIN = ('schematic', 'firmware', 'trip', 'relay', 'jump', 'sun', 'house', 'wave', 'circuit', 'board', 'factory', 'heat', 'heat-answer')
FILES = ('board.jsonl', 'board.svg', 'heat.svg', 'trip.json', 'worst-island.json', 'firmware.json', 'release.json')


def main():
    carried, rooms, results = map(pathlib.Path, sys.argv[1:4])
    results.mkdir(parents=True, exist_ok=True)
    said = []
    for name in TWIN:
        path = next((p for p in (carried / f'{name}.txt', carried / f'{name}-quick.txt') if p.exists()), None)
        said.append(f'== {name}\n' + (path.read_text().strip() if path else 'not run'))
    text = '\n'.join(said) + '\n'
    found = [json.loads(path.read_text()) for path in sorted(carried.glob('**/findings-*.json'))]
    found += json.loads((rooms / "rooms.json").read_text())["rooms"] if (rooms / 'rooms.json').exists() else []
    told = json.dumps({'device': 'the run that verdicts.txt is of', 'rooms': found}, indent=1)
    for what in (text, told):
        if '/home/' in what or '/tmp/' in what:
            text, told = (w.replace(str(carried), '.').replace(str(rooms), '.') for w in (text, told))
    if '/home/' in text + told:
        raise SystemExit('a path of this machine is in the results')
    (results / 'verdicts.txt').write_text(text)
    (results / 'findings.json').write_text(told + '\n')
    for name in FILES:
        for place in (carried / name, carried / 'firmware' / name, carried / 'circuit' / name):
            if place.exists():
                shutil.copyfile(place, results / name)
                break
    if (carried / 'circuit' / 'circuit.json').exists():
        shutil.copyfile(carried / 'circuit' / 'circuit.json', results / 'circuit.json')
    if (carried / 'factory').is_dir():
        shutil.rmtree(results / 'factory', ignore_errors=True)
        shutil.copytree(carried / 'factory', results / 'factory')
    bad = [room['room'] for room in found if room['verdict'] == 'fail']
    print(f'{len(found)} rooms with figures, {sum(len(r["findings"]) for r in found)} figures. Failing: {", ".join(bad) or "none"}')


if __name__ == '__main__':
    main()
