#!/usr/bin/env python3
"""Puts a whole run into the results that the repository keeps, and that the viewer reads.

    python3 tests/keep.py CARRIED STATIONS RESULTS

CARRIED is the folder that `carry.py` filled, STATIONS the one of `bench/stations.py`, and RESULTS such as
`results/micro-inverter`. `verdicts.txt` holds what each station of the twin printed, and `findings.json` the figures of the
stations that write them one by one.
"""
import json, pathlib, shutil, sys

# The stations whose words are kept, and the files copied: tests/run.json's keep.
KEEP = json.loads((pathlib.Path(__file__).resolve().parent / 'run.json').read_text())['keep']
TWIN = tuple(KEEP['twin'])
FILES = tuple(KEEP['files'])
# A path of this machine starts in one of these top folders; the first is refused in the results.
MACHINE = tuple(f'/{top}/' for top in KEEP['paths']['machine'])
REFUSED = f"/{KEEP['paths']['refused']}/"


def main():
    carried, stations, results = map(pathlib.Path, sys.argv[1:4])
    results.mkdir(parents=True, exist_ok=True)
    said = []
    for name in TWIN:
        path = next((p for p in (carried / f'{name}.txt', carried / f'{name}-quick.txt') if p.exists()), None)
        said.append(f'== {name}\n' + (path.read_text().strip() if path else 'not run'))
    text = '\n'.join(said) + '\n'
    found = [json.loads(path.read_text()) for path in sorted(carried.glob('**/findings-*.json'))]
    found += json.loads((stations / "stations.json").read_text())["stations"] if (stations / 'stations.json').exists() else []
    told = json.dumps({'device': 'the run that verdicts.txt is of', 'stations': found}, indent=1)
    for what in (text, told):
        if any(mark in what for mark in MACHINE):
            text, told = (w.replace(str(carried), '.').replace(str(stations), '.') for w in (text, told))
    if REFUSED in text + told:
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
    bad = [station['station'] for station in found if station['verdict'] == 'fail']
    print(f'{len(found)} stations with figures, {sum(len(r["findings"]) for r in found)} figures. Failing: {", ".join(bad) or "none"}')


if __name__ == '__main__':
    main()
