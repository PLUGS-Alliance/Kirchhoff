"""Keeps a scored design in the repository, small: the hand-in, the score, and each station's verdict with what broke.

    python3 bench/keep.py OUT NAME HAND_IN SCORE [--round N] [--usd X] [--model M]
    python3 bench/keep.py OUT --table
"""
import argparse, json, pathlib


def keep(hand_in, score, more):
    stations = []
    for station in score.get('stations', []):
        bad = [f for f in station['findings'] if not f['holds']]
        near = sorted((f for f in station['findings'] if f['holds'] and f.get('limit')), key=lambda f: abs(f['limit'] - f['value']) / abs(f['limit']))[:3]
        stations.append({'station': station['station'], 'verdict': station['verdict'], 'says': station['says'], 'broken': bad, 'nearest': near})
    names = ('built', 'score', 'ranked', 'completeness', 'index', 'progress', 'missing', 'figures', 'ratios', 'least_margin', 'faults')
    return {**more, **{name: score[name] for name in names if name in score}, 'stations': stations, 'design': hand_in}


def table(folder):
    rows = ['| Design | Score | Complete | Index | Stations that fail | US$ |', '|---|---|---|---|---|---|']
    for path in sorted(folder.glob('*.json')):
        kept = json.loads(path.read_text())
        bad = [station['station'] + (' (not run)' if station['verdict'] == 'not run' else '') for station in kept['stations'] if station['verdict'] != 'pass']
        spent = f'{kept["usd"]:.2f}' if kept.get('usd') is not None else ''
        rows.append(f'| [{path.stem}]({path.name}) | {kept["score"]:.2f} | {kept["completeness"]:.0%} | {kept["index"]:.2f} | {", ".join(bad) or "none"} | {spent} |')
    return '\n'.join(rows)


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument('out', type=pathlib.Path)
    parse.add_argument('name', nargs='?')
    parse.add_argument('hand_in', nargs='?', type=pathlib.Path)
    parse.add_argument('score', nargs='?', type=pathlib.Path)
    parse.add_argument('--round', type=int)
    parse.add_argument('--usd', type=float)
    parse.add_argument('--model')
    parse.add_argument('--table', action='store_true')
    said = parse.parse_args()
    said.out.mkdir(parents=True, exist_ok=True)
    if said.table:
        print(table(said.out))
        return
    more = {name: value for name, value in (('model', said.model), ('round', said.round), ('usd', said.usd)) if value is not None}
    text = json.dumps(keep(json.loads(said.hand_in.read_text()), json.loads(said.score.read_text()), more), indent=1)
    if '/home/' in text or '/tmp/' in text:
        raise SystemExit('a path of this machine is in the score')
    (said.out / f'{said.name}.json').write_text(text + '\n')


if __name__ == '__main__':
    main()
