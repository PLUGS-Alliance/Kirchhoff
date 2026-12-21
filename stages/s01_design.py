"""Stage 1, design: the twin's test stations and design checks on the device, the Bench's score for each design that a model
handed in, and the twin's own score on faults that another model planted.

This stage runs the least itself. The stations take half an hour (`tests/carry.py`), and the Bench's loop with ngspice takes
longer, so this reads what they kept in `results/micro-inverter/` and `results/bench/`, and writes it in the stages' form:
every figure beside its limit, every score with its stamp. It also registers, before anything is built, the range in which
each quantity that stage 4 would measure on a real unit should fall.

The ranges are the twin's own figure with an uncertainty for the model's form, set by hand and marked E: how far two of the
twin's own ways of working a figure out lie apart, or how far a figure moved between seeds. Nothing has been measured, so
nothing says these ranges are right. That is what stage 4's physical half is for (Rev 1).
"""
import json, math, re

import common

WORLD = common.world('design')       # worlds/design.json: the facts of this stage
STAGE = WORLD['stage']

def figure(stations, station, words):
    """The station's figure whose text starts with these words: the worst one, by its distance to the limit."""
    rows = [f for got in stations if got['station'] == station for f in got['findings'] if words is None or f['what'].startswith(words)]
    if not rows:
        return None
    return min(rows, key=lambda f: (f['limit'] - f['value']) * (1 if f['sense'] == 'at most' else -1))


def verdicts(folder):
    """The stations that keep their word in `verdicts.txt` alone: each one's first line, and for heat each part's station."""
    sections, name = {}, None
    for line in (folder / 'verdicts.txt').read_text().splitlines():
        if line.startswith('== '):
            name = line[3:].strip()
            sections[name] = []
        elif name:
            sections[name].append(line)
    found = []
    for name, lines in sections.items():
        text = ' '.join(lines)
        passed = 'FAIL' not in text.split('\n')[0] and ('PASS' in text or 'pass' in text.lower())
        findings = []
        if name == 'heat':
            for ref, temp, most in re.findall(r'^\s+(\w+)\s+[\d.]+ W\s+([\d.]+) degC inside, and ([\d.]+) at most', '\n'.join(lines), re.M):
                findings.append({'on': [f'part:{ref}'], 'what': 'temperature inside at 50 degC and full load', 'value': float(temp), 'limit': float(most), 'unit': 'degC', 'sense': 'at most', 'holds': float(temp) <= float(most)})
            passed = passed and all(f['holds'] for f in findings)
        found.append({'station': name, 'verdict': 'pass' if passed else 'fail', 'says': (lines[0] if lines else '')[:300], 'findings': findings})
    return found


def run(ctx):
    folder = ctx.root / 'results' / 'micro-inverter'
    kept = json.loads((folder / 'findings.json').read_text())
    stations = kept['stations']
    have = {got['station'] for got in stations}
    stations += [got for got in verdicts(folder) if got['station'] not in have and got['station'] != 'heat-answer']
    loads = next((got for got in stations if got['station'] == 'loads'), None)
    mean = re.search(r'([\d.]+)% on the weighted mean', loads['says']) if loads else None
    if mean:
        loads['findings'].append({'on': ['device'], 'what': 'weighted efficiency, on the weighted mean', 'value': float(mean[1]), 'limit': 0.0, 'unit': '%', 'sense': 'at least', 'holds': True})
    rng = ctx.rng('design')

    # The twin's verdicts, station by station.
    log = ctx.log(STAGE, 'stations')
    failed = []
    for got in stations:
        for f in got['findings']:
            log.measure(f['what'], f['value'], f['unit'], limit=f['limit'], better=f['sense'], passed=f['holds'], mark='E',
                        source=f'results/micro-inverter/findings.json, {got["station"]}', station=got['station'], case=' '.join(f['on']))
        log.verdict(got['station'], got['verdict'] == 'pass', why=got['says'], station=got['station'])
        if got['verdict'] == 'fail':
            failed.append(got['station'])

    # What stage 4 should find on a real unit, registered before anything is built.
    log = ctx.log(STAGE, 'predictions')
    predictions = []
    n = WORLD['draws']['value']
    for p in WORLD['predict']:
        name, station, words, unit = p['what'], p['station'], p['words'], p['unit']
        sigma, how, why = p['sigma']['value'], p['sigma']['how'], p['sigma']['source']
        f = figure(stations, station, words)
        if f is None:
            log.note(name, f'no figure in the {station} station\'s findings')
            continue
        value = f['value']
        if station == 'heat':
            value = round(f['limit'] - f['value'], 2)
        draws = [value + rng.gauss(0, sigma) if how == 'abs' else value * rng.gauss(1, sigma) for _ in range(n)]
        row = log.predict(name, draws, unit, mark=p['mark'], source=why, case=station)
        predictions.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')} | {'station': station, 'twin': value, 'limit': f['limit']})
    false = WORLD['false_trips']
    trip = next(got for got in stations if got['station'] == false['station'])
    alarms = next((f for f in trip['findings'] if false['finding'] in f['what'] or 'false' in f['what']), None)
    if alarms:
        # Wilson's interval on the share of healthy runs that cut it off. The count and the runs are the trip station's own,
        # summed over its healthy groups in its file; they were typed here as 14 and 5,000 until 21 December 2026.
        groups = [g for g in json.loads((ctx.root / false['file']).read_text())['groups'] if g['name'].startswith(false['groups'])]
        hits, of = sum(g['wrong'] for g in groups), sum(g['runs'] for g in groups)
        z, p = false['z']['value'], hits / of
        mid, off = (p + z * z / 2 / of) / (1 + z * z / of), z / (1 + z * z / of) * math.sqrt(p * (1 - p) / of + z * z / 4 / of / of)
        row = log.write('predict', false['what'], unit=false['unit'], p5=100 * (mid - off), p50=100 * p, p95=100 * (mid + off), draws=of, mark=false['mark'],
                        source=f'the trip station on the chip, {hits} of {of:,} healthy runs, Wilson 90 % interval', case=false['station'])
        predictions.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')} | {'station': false['station']})
    digest = common.register(ctx, STAGE, predictions)

    # The Bench's score for each design that a model handed in, with the class specification's view beside it.
    log = ctx.log(STAGE, 'designs')
    designs = {}
    for path in sorted((ctx.root / 'results' / 'bench').glob('*.json')):
        kept = json.loads(path.read_text())
        spec = kept.get('class_spec', {})
        log.score(path.stem, kept['score'], 'completeness x the weighted geometric mean of each figure against PLUGS\'s reference; 0 if a gate fails',
                  ranked=kept['ranked'], index_reference=kept.get('index'), index_best=spec.get('index_best'),
                  builds_that_pass=(spec.get('core') or {}).get('builds_that_pass'), model=kept.get('model'), round=kept.get('round'))
        designs[path.stem] = {'score': kept['score'], 'ranked': kept['ranked'], 'index_best': spec.get('index_best')}

    # How far the stations can be trusted: the sets of faults that another model planted, and a third judged blind.
    log = ctx.log(STAGE, 'pool')
    sets = []
    for path in sorted((ctx.root / 'results' / 'faults').glob('set-*.json')):
        told = json.loads(path.read_text())
        misses, faulty, alarms_, sound = len(told['missed']), told['faults'], len(told['false_alarms']), told['sound']
        value = common.detection(misses, faulty, alarms_, sound)
        log.score(path.stem, round(value, 4), '1 - missed/faulty - refused/sound', misses=misses, faulty=faulty, false_alarms=alarms_, sound=sound, by=told['by'])
        sets.append({'set': path.stem, 'score': round(value, 4), 'missed': misses, 'faulty': faulty, 'refused': alarms_, 'sound': sound})
    latest = sets[-1]['score'] if sets else None
    log.score('stage 1, the stations on the newest set of planted faults', latest, 'the newest set: the stations were frozen before it ran')

    return common.summary(ctx, STAGE, 'fail' if failed else 'pass', latest, ['stations', 'predictions', 'designs', 'pool'],
                          failed=failed, stations=len(stations), predictions=len(predictions), predictions_sha256=digest,
                          designs=designs, pool=sets, why_not_yet=STAGE['why_not_yet'],
                          figures={'stations passed': len(stations) - len(failed), 'stations': len(stations)})
