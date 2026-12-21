"""The scorecard: each score with the run that it's from, and how far the twin's word can be taken.

    python3 bench/scorecard.py RESULTS_DIR [--requirements FILE] [--out FILE]

It scores nothing itself. It reads what `keep.py` kept of each design, what `faults/` says of the twin, and the list of
requirements, and puts them into one file that the viewer shows. A requirement names the station and the figure that checks it,
or a stage of the Bench and the figure in its summary, and this program looks that figure up. If it's gone or has another
name, the program stops.

Its facts are in `bench/scorecard.json` (how each figure is shown, who handed in each design, the states, the draws) and
`bench/classspec.json` (which class row each figure meets), which the Rattle port reads too. Which way each figure is better
is the score's fact, in `engine/engine.json`.
"""
import argparse, json, math, pathlib, re, sys
import score

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / 'stages'))
import common, draw  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
FACTS = json.loads((ROOT / 'bench' / 'scorecard.json').read_text())
CLASS = json.loads((ROOT / 'bench' / 'classspec.json').read_text())
BETTER = score.SCORE['better']      # which way each figure is better, as words: engine/engine.json's score.better
FILES = FACTS['files']
ROW = {mine['figure']: code for code, mine in CLASS['merits'].items() if mine['figure']}
MERITS = {key: (ROW[key], shown['name'], shown['unit'], shown['times'], shown['station']) for key, shown in FACTS['figures'].items()}
PEOPLE = FACTS['people']
STATES = tuple(FACTS['states'])
DIGITS = FACTS['digits']


def design(path, base):
    kept = json.loads(path.read_text())
    named, held, slim_keys, cut = FACTS['named'], FACTS['held'], FACTS['gates']['keys'], FACTS['gates']
    merits = []
    for key, (code, name, unit, times, station) in MERITS.items():
        if key in kept['figures'] and kept.get('ratios'):
            ratio, weight = kept['ratios'][key], score.WEIGHTS[key]
            merits.append({'id': code, 'key': key, 'name': name, 'unit': unit, 'value': round(kept['figures'][key] * times, DIGITS['value']), 'reference': round(base[key] * times, DIGITS['value']), 'better': BETTER[key],
                           'ratio': ratio, 'held': ratio >= held['at_least'] or ratio <= held['at_most'], 'weight': weight, 'adds': round(ratio ** weight, DIGITS['adds']), 'station': station or kept['least_margin'].split(',')[0], 'note': kept['least_margin'] if station is None else ''})
    gates = []
    for got in kept['stations']:
        slim = lambda f: {k: f[k] for k in slim_keys}
        gates.append({'station': got['station'], 'verdict': got['verdict'], 'says': got['says'], 'broken': [slim(f) for f in got['broken']][:cut['broken']], 'more_broken': max(0, len(got['broken']) - cut['broken']), 'nearest': [slim(f) for f in got['nearest']][:cut['nearest']]})
    return {'id': path.stem, 'name': named.get(path.stem) or PEOPLE[kept['model']], 'round': kept.get('round'), 'usd': kept.get('usd'), 'score': kept['score'], 'ranked': kept['ranked'], 'completeness': kept['completeness'], 'index': kept['index'],
            'progress': kept['progress'], 'missing': [{k: row[k] for k in ('function', 'must', 'why')} for row in kept['missing']], 'merits': merits, 'gates': gates, 'file': f'{FILES["bench"]}/{path.name}', 'parts': len(kept['design'].get('parts', {})),
            'class_spec': kept.get('class_spec'), 'specification': kept.get('specification'), 'stamp': (kept.get('stamp') or {}).get('id')}


def steady(designs):
    """How often each ranked design comes first when nobody knows the weights. Each set of weights is as likely as any other:
    each weight is an exponential draw of mean 1, from the Draw port, so the Rattle port draws the same."""
    plan = FACTS['steady']
    runs = plan['runs']
    dice, ranked, first = draw.Draw(plan['seed'], plan['salt']), [d for d in designs if d['ranked']], {}
    for _ in range(runs):
        weights = [-math.log(1.0 - dice.random()) for _ in MERITS]
        index = {d['id']: d['completeness'] * math.exp(sum(w / sum(weights) * math.log(m['ratio']) for w, m in zip(weights, d['merits']))) for d in ranked}
        best = max(index, key=index.get)
        first[best] = first.get(best, 0) + 1
    return {d['id']: round(first.get(d['id'], 0) / runs, DIGITS['first']) for d in ranked}


def likely(hits, of, z=FACTS['likely']['z']):
    """Wilson's interval: what the true share could be, when `hits` of `of` were seen."""
    p, n = hits / of, of
    mid, off = (p + z * z / 2 / n) / (1 + z * z / n), z / (1 + z * z / n) * math.sqrt(p * (1 - p) / n + z * z / 4 / n / n)
    return [round(max(0, mid - off), DIGITS['likely']), round(min(1, mid + off), DIGITS['likely'])]


def trust(folder):
    sets, stations = [], {}
    for path in sorted(folder.glob(f'{FILES["faults_glob"]}*.json')):
        told = json.loads(path.read_text())
        caught = told['faults'] - len(told['missed'])
        sets.append({'id': path.stem, 'by': ' and '.join(PEOPLE.get(m, m) for m in told['by']), 'faults': told['faults'], 'caught': caught, 'sound': told['sound'], 'refused': len(told['false_alarms']), 'score': told['score'],
                     'missed': [{'id': row['id'], 'breaks': row['breaks']} for row in told['rows'] if row['id'] in told['missed']], 'alarms': told['false_alarms'], 'file': f'{FILES["faults"]}/{path.name}'})
        for row in told['rows']:
            if row['sound'] or row['id'] in told['disputed'] or not row['stopped']:
                continue
            by = {re.split(r'[:,]| station', word)[0].strip() for word in row['by']}
            for station in by:
                cell = stations.setdefault(station, {'caught': 0, 'alone': 0})
                cell['caught'] += 1
                cell['alone'] += len(by) == 1
    last = sets[-1]
    missed, refused = last['faults'] - last['caught'], last['refused']
    return {'sets': sets, 'stations': dict(sorted(stations.items(), key=lambda item: -item[1]['caught'])), 'newest': {'missed': missed, 'faults': last['faults'], 'missed_likely': likely(missed, last['faults']), 'refused': refused, 'sound': last['sound'], 'refused_likely': likely(refused, last['sound'])}}


def stage(n, check=None):
    """A stage of the Bench, read as a station: its verdict and the figures in results/stages/NN-name/summary.json."""
    hits = sorted((ROOT / FILES['stages']).glob(f'{int(n):02d}-*/{FILES["stages_summary"]}'))
    if not hits:
        raise SystemExit(f'a requirement names stage {n}, and it has no summary: run python3 stages/run.py --only {n}')
    kept = json.loads(hits[-1].read_text())
    name = f'stage {kept["stage"]}, {kept["name"]}' + (f', {check}' if check else '')
    return {'station': name, 'verdict': kept['verdict'], 'findings': kept.get('figures') or []}


def look_up(check, results):
    """The figure that a requirement names, out of the kept findings of this device, or out of a stage's summary when the check
    names a stage: {"stage": 5, "check": "teardown check", "what": "..."}."""
    if 'stage' in check:
        station = stage(check['stage'], check.get('check'))
    else:
        station = next((r for r in results if r['station'] == check['station']), None)
        if station is None:
            raise SystemExit(f'a requirement names the station {check["station"]}, and there is none')
    name = station['station']
    if 'what' not in check:
        return {'station': name, 'verdict': station['verdict']}
    hits = [f for f in station['findings'] if f['what'].startswith(check['what'])]
    if not hits:
        raise SystemExit(f'{name} has no figure that starts with: {check["what"]}')
    worst = next((f for f in hits if not f['holds']), hits[0])
    return {'station': name, 'what': worst['what'], 'value': worst['value'], 'limit': worst['limit'], 'unit': worst['unit'], 'sense': worst['sense'], 'holds': all(f['holds'] for f in hits), 'verdict': station['verdict']}


def fill(text, kept, found):
    """Puts the run's own figures where a requirement's text says {firmware.waits_s}, {sha:12}, {share%} or {station: what}."""
    def one(m):
        word = m.group(1)
        if ': ' in word:
            station, what = word.split(': ', 1)
            got = look_up({'station': station, 'what': what}, found)
            return f'{got["value"]:.4g} {got["unit"]}'
        path, _, cut = word.partition(':')
        share, at = path.endswith('%'), kept
        for step in path.rstrip('%').split('.'):
            at = at[int(step)] if isinstance(at, list) else at[step]
        return f'{at:.0%}' if share else str(at)[:int(cut)] if cut else str(at)
    return re.sub(r'\{([^{}]+)\}', one, text)


def demands(path, found, kept):
    told = json.loads(path.read_text())
    rows = []
    for row in told['rows']:
        if row['state'] not in STATES:
            raise SystemExit(f'{row["title"]}: there is no state {row["state"]}')
        checks = [look_up(check, found) for check in row.get('checks', [])]
        if (row['state'] == 'checked') != bool(checks):
            raise SystemExit(f'{row["title"]}: it is {row["state"]} and has {len(checks)} checks')
        row = {**row, 'how': fill(row['how'], kept, found)}
        rows.append({**{k: v for k, v in row.items() if k != 'checks'}, 'checks': checks, 'holds': all(c.get('holds', c['verdict'] == 'pass') for c in checks) if checks else None})
    parts = {}
    for row in rows:
        cell = parts.setdefault(row['part'], {k: 0 for k in FACTS['parts']})
        if row['state'] != 'not asked':
            cell['asked'] += 1
            cell['broken' if row['holds'] is False else row['state']] += 1
    return {'about': told['about'], 'parts': parts, 'rows': rows}


def stages(path):
    """The ten stages of the Bench, as `stages/run.py` left them: each one's verdict, score and parts, without the stamp each repeats."""
    if not path.exists():
        return None
    told = json.loads(path.read_text())
    return {'specification': told['specification'], 'stamp': told['stamp']['id'],
            'stages': [{k: v for k, v in row.items() if k not in ('stamp', 'specification')} for row in told['stages']]}


def loop(path):
    """The loop review's record: each finding with its fate, or the fate that a session proposes for David to decide."""
    if not path.exists():
        return None
    told = json.loads(path.read_text())
    rows = told['findings']
    count = lambda key: sum(1 for f in rows if (f.get('fate') or {}).get('fate') == key)
    return {'about': told.get('about'), 'reviews': told.get('reviews', []), 'decided': {k: count(k) for k in FACTS['fates']},
            'waiting': sum(1 for f in rows if not f.get('fate')), 'findings': rows}


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('results', type=pathlib.Path)
    ask.add_argument('--requirements', type=pathlib.Path, default=ROOT / FILES['requirements'])
    ask.add_argument('--out', type=pathlib.Path)
    said = ask.parse_args()
    folder = ROOT / FILES['bench']
    base = json.loads((folder / f'{FILES["reference"]}.json').read_text())['figures']
    designs = sorted((design(path, base) for path in folder.glob('*.json')), key=lambda d: (-d['score'], -d['progress'], d['name']))
    found = json.loads((said.results / FILES['findings']).read_text())['stations']
    kept = {'device': json.loads((ROOT / FILES['devices'] / said.requirements.name).read_text()), **{p.stem: json.loads(p.read_text()) for p in said.results.glob('*.json') if p.stem in FILES['kept']}}
    if (said.results / FILES['box']).exists():
        kept['box'] = json.loads((said.results / FILES['box']).read_text())
    stamp = common.stamp()
    card = {'specification': stamp['specification'], 'stamp': stamp,
            'designs': designs, 'first_under_any_weights': steady(designs), 'trust': trust(ROOT / FILES['faults']), 'requirements': demands(said.requirements, found, kept),
            'stages': stages(ROOT / FILES['stages_all']), 'loop': loop(ROOT / FILES['loop'])}
    out = said.out or said.results / FILES['out']
    out.write_text(json.dumps(card, indent=1) + '\n')
    print(f'{len(designs)} designs, {sum(d["ranked"] for d in designs)} of them ranked. First under any weights: {card["first_under_any_weights"]}')
    for part, cell in card['requirements']['parts'].items():
        print(f'  {part:10} {cell}')


if __name__ == '__main__':
    main()
