"""One engine for the Bench: grade any design against the pinned class specification, under one profile.

    python3 bench/grade.py DESIGN OUT [--profile NAME] [--reference SCORE.json] [--stations trip-quick,relay-quick]
    python3 bench/grade.py --list                     # the profiles, and the stations that a design can go through

DESIGN is a hand-in in the Bench's answer form (`bench/brief.md`) or a whole device file (`devices/*.json`). The engine
reads its three inputs from three places, and none of them from code:

- the design, from DESIGN;
- the limits, from the pinned specification and the profile (`bench/spec.py`);
- the stations that judge it, from `bench/stations.json`, run by the twin and the Bench's Python stations.

It writes OUT/grade.json: every station's verdict and findings, the score where the design can be scored, and a stamp
that names the Specification revision, the profile, the limits file, the test list, the graders, the pool and the
weights. `bench/mcp.py` offers the same call to an agent over MCP.

A hand-in goes through `bench/score.py`, as before. A whole device file goes through the twin's stations that the
command names, each on the design composed with the profile's rules (`bench/spec.py compose`), and nothing else.
"""
import argparse, json, pathlib, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / 'stages'))
import spec as specification
import common

# What a device goes through, by which program, and how a device is told from a hand-in: written once, in
# engine/engine.json, which the Rattle engine reads too.
ENGINE = json.loads((ROOT / 'engine' / 'engine.json').read_text())
TWIN_SAYS = ENGINE['adapters']['twin']
TWIN = ROOT / TWIN_SAYS['program']
QUICK = tuple(ENGINE['stations']['device']['run'])


def kind(design):
    """A device file says its types and nets. A hand-in names parts and the control numbers alone."""
    return 'device' if isinstance(design, dict) and all(key in design for key in ENGINE['design']['device_has']) else 'hand-in'


def stations():
    return json.loads((ROOT / ENGINE['stations']['list']).read_text())['stations']


def stamped(result, spec, profile):
    stamp = common.stamp()
    stamp['profile'] = profile
    stamp['limits'] = spec.limits_name()
    stamp['id'] = common.sha(json.dumps({k: v for k, v in stamp.items() if k != 'id'}, sort_keys=True), 12)
    result |= {'specification': stamp['specification'], 'profile': profile, 'checked': spec.checked, 'stamp': stamp}
    return result


def twin_station(device_path, station, out, twin, program=None):
    """One station of the twin on a composed device file: its exit code and its findings file."""
    words = [str(twin), str(device_path), station, str(out)] + ([str(program)] if program else [])
    begun = time.time()
    done = subprocess.run(words, capture_output=True, text=True)
    base = station.split(TWIN_SAYS['base_ends_at'])[0]
    found = out / TWIN_SAYS['answer'].replace('{base}', base)
    got = json.loads(found.read_text()) if found.exists() else {'verdict': 'not run', 'says': (done.stderr or done.stdout)[-TWIN_SAYS['keep_said']:], 'findings': []}
    got['station'] = station
    got['exit'] = done.returncode
    got['seconds'] = round(time.time() - begun, 1)
    return got


def grade(design, out, profile=None, reference=None, twin=TWIN, workers=8, only=None, tell=print, strict=False):
    """Grade one design. `design` is a dict or a path. Returns the stamped result, and writes it to OUT/grade.json."""
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    if not isinstance(design, dict):
        design = json.loads(pathlib.Path(design).read_text())
    spec = specification.load(strict=strict) if strict else specification.default()
    profile, _ = spec.profile(profile)
    begun = time.time()
    tell(f'graded against {spec.line()}, profile {profile} ({spec.checked})')
    if kind(design) == 'hand-in':
        import score
        result = score.score(design, out, reference, twin, workers, tell, profile=profile)
        result['kind'] = 'hand-in'
    else:
        composed = out / 'device.json'
        composed.write_text(json.dumps(spec.compose(design, profile), indent=2, ensure_ascii=False) + '\n')
        found = []
        for station in only or QUICK:
            got = twin_station(composed, station, out, twin)
            tell(f'{station:14} {got["verdict"]:8} {got.get("says", "")[:120]}')
            found.append(got)
        ran = [g for g in found if g['verdict'] != 'not run']
        result = {'name': design.get('name'), 'kind': 'device', 'stations': found, 'passed': sum(g['verdict'] == 'pass' for g in ran),
                  'failed': [g['station'] for g in ran if g['verdict'] == 'fail'], 'not_run': [g['station'] for g in found if g['verdict'] == 'not run'],
                  'verdict': 'pass' if ran and all(g['verdict'] == 'pass' for g in ran) and len(ran) == len(found) else 'fail'}
    result['seconds'] = round(time.time() - begun, 1)
    stamped(result, spec, profile)
    (out / 'grade.json').write_text(json.dumps(result, indent=1, ensure_ascii=False) + '\n')
    return result


def main():
    ask = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ask.add_argument('design', type=pathlib.Path, nargs='?')
    ask.add_argument('out', type=pathlib.Path, nargs='?')
    ask.add_argument('--profile')
    ask.add_argument('--reference', type=pathlib.Path)
    ask.add_argument('--stations', help='the twin\'s stations for a whole device file, by name, with commas')
    ask.add_argument('--twin', type=pathlib.Path, default=TWIN)
    ask.add_argument('--workers', type=int, default=8)
    ask.add_argument('--strict', action='store_true', help='refuse to grade unless PLUGS\'s files are here and match the pin')
    ask.add_argument('--list', action='store_true')
    said = ask.parse_args()
    try:
        if said.list:
            spec = specification.default()
            print(spec.line(), '\n', spec.checked)
            print('profiles:', ', '.join(f'{n}{" (default)" if n == spec.default else ""}' for n in spec.order))
            for s in stations():
                print(f"  {s['kind']:13} {s['id']:18} {s.get('asks', '')[:90]}")
            return
        if not said.design or not said.out:
            ask.error('DESIGN and OUT, or --list')
        result = grade(said.design, said.out, said.profile, said.reference, said.twin, said.workers,
                       said.stations.split(',') if said.stations else None, strict=said.strict)
        print(json.dumps({k: result.get(k) for k in ('name', 'kind', 'verdict', 'score', 'ranked', 'failed', 'failed_stations', 'profile', 'specification')}, ensure_ascii=False))
    except specification.Refused as why:
        raise SystemExit(f'refused: {why}')


if __name__ == '__main__':
    main()
