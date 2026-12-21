"""Writes STATIONS.md from bench/stations.json: each test station with the rig it copies and the standard's test it runs, and
each design check with what it reads. A laboratory reads the first table to see what equipment running the Bench for real needs.

    python3 bench/stations_table.py          # writes STATIONS.md
    python3 bench/stations_table.py --check  # exit 1 if STATIONS.md is not what stations.json says
"""
import json, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def cell(text):
    return str(text or '').replace('|', '/').replace('\n', ' ')


def table():
    data = json.loads((ROOT / 'bench' / 'stations.json').read_text())
    stations = [s for s in data['stations'] if s['kind'] == 'test station']
    checks = [s for s in data['stations'] if s['kind'] == 'design check']
    lines = ['# Test stations and design checks', '',
             'Generated from [`bench/stations.json`](bench/stations.json) by `python3 bench/stations_table.py`. Do not edit by hand.', '',
             data['about'], '',
             f'**{len(stations)} test stations and {len(checks)} design checks.** In the code, files and the viewer, the word `station` names either kind.', '',
             '## Test stations', '',
             '| Station | What it asks | The rig it copies | The standard\'s test | How we know the test |',
             '| --- | --- | --- | --- | --- |']
    for s in stations:
        lines.append(f"| `{s['id']}` | {cell(s.get('asks'))} | {cell(s.get('rig'))} | {cell(s.get('test'))} | {cell(s.get('read'))} |")
    lines += ['', '## Design checks', '', '| Check | What it asks | What it reads | Who answers |', '| --- | --- | --- | --- |']
    for s in checks:
        lines.append(f"| `{s['id']}` | {cell(s.get('asks'))} | {cell(s.get('of'))} | {cell(s.get('by'))} |")
    lines += facility()
    lines += word(data)
    return '\n'.join(lines) + '\n'


def word(data):
    """How the word changed: what was decided when the old word became test station and design check, with why. The
    lines are kept in stations.json beside the ids, so that both generators write the same."""
    told = data.get('word')
    if not told:
        return []
    return ['', f"## {told['title']}", ''] + [str(line) for line in told['lines']]


def facility():
    """Stage 4's simulated test facility: the end-of-line tests on a built unit, each on a rig, with its limit from the
    specification. They sit in stages/s04_test.py, and are listed here so that a laboratory sees them beside the rest."""
    import sys
    sys.path.insert(0, str(ROOT / 'stages'))
    import s04_test as test
    test.limits_from_specification()
    lines = ['', '## Stage 4\'s test facility', '',
             f'Stage 4 tests built units in a simulated facility of {len(test.STATIONS)} test stations on {len(test.RIGS)} rigs. Each limit is read from the specification under the default profile.', '',
             '| Station | What it reads | Limit | The rig | The standard\'s test |', '| --- | --- | --- | --- | --- |']
    for name, st in test.STATIONS.items():
        limit = f"{st['sense']} {st['limit']:g} {st['unit']}" if st.get('limit') is not None else 'the known-good mean and 25 %'
        lines.append(f"| `{name}` | {cell(st['reads'])} | {limit} | {cell(test.RIGS[st['rig']]['rig'])} | {cell(st.get('clause'))} |")
    return lines


def main():
    text, path = table(), ROOT / 'STATIONS.md'
    if '--check' in sys.argv:
        same = path.exists() and path.read_text() == text
        print('STATIONS.md is what stations.json says' if same else 'STATIONS.md is not what stations.json says: run bench/stations_table.py')
        sys.exit(0 if same else 1)
    path.write_text(text)
    print(f'wrote {path.relative_to(ROOT)}')


if __name__ == '__main__':
    main()
