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

STAGE = {'n': 1, 'name': 'design', 'title': 'Design', 'rev': 'Rev 0, digital: running',
         'physical': 'Rev 1: the worst, the median and the best scored designs built as real units, and measured in stage 4',
         'why_not_yet': 'Rev 0 is digital only, by decision of 18 December 2026. Building the units needs stage 2\'s orders and a bench to build on.'}

# What stage 4 would measure on a real unit, the station whose figure it is, and one standard deviation for the model's form.
# The uncertainties are E or ?: each says where it comes from.
PREDICT = [
    ('weighted efficiency', 'loads', 'weighted efficiency', '%', 0.5, 'abs', 'E: the circuit station allows 5 % between a part\'s law and ngspice on the 20 W of loss, about 0.4 points, and the losses that no deck models add more'),
    ('distortion of the current at full load', 'wave', 'distortion of the current at 100 % of full load', '%', 0.15, 'rel', 'E: the wave station and ngspice gave 3.7 and 4.6 % for the same load'),
    ('time from a jump to 137 % until the power ends', 'jump', 'time from a jump of the mains to 137 % or more until the power ends', 'ms', 0.15, 'rel', 'E: between draws of the jump station, the time moved by about this share'),
    ('voltage on the blades 0.1 s after unplugging, as built', 'unplugged', 'voltage on the blades 0.1 s after unplugging, as built', 'V', 0.20, 'rel', 'E: the bleeders\' tolerance and the filter\'s capacitance, +-20 %'),
    ('longest island', 'trip', 'longest island', 'ms', 0.20, 'rel', 'E: the longest island was 102, 121 or 148 ms by the seed of the search in an earlier run, about +-20 %'),
    ('noise over the limit for homes', 'noise', 'noise over the limit for homes', 'dB', 3.0, 'abs', '?: the layout decides above a few MHz, and no deck knows the layout'),
    ('room under the hottest part\'s limit at 50 degC', 'heat', None, 'degC', 5.0, 'abs', 'E: the films of air come from textbook formulas'),
]


def figure(stations, station, words):
    """The station's figure whose text starts with these words: the worst one, by its distance to the limit."""
    rows = [f for got in stations if got['room'] == station for f in got['findings'] if words is None or f['what'].startswith(words)]
    if not rows:
        return None
    return min(rows, key=lambda f: (f['limit'] - f['value']) * (1 if f['sense'] == 'at most' else -1))


def verdicts(folder):
    """The stations that keep their word in `verdicts.txt` alone: each one's first line, and for heat each part's room."""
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
        found.append({'room': name, 'verdict': 'pass' if passed else 'fail', 'says': (lines[0] if lines else '')[:300], 'findings': findings})
    return found


def run(ctx):
    folder = ctx.root / 'results' / 'micro-inverter'
    kept = json.loads((folder / 'findings.json').read_text())
    stations = kept['rooms']
    have = {got['room'] for got in stations}
    stations += [got for got in verdicts(folder) if got['room'] not in have and got['room'] != 'heat-answer']
    loads = next((got for got in stations if got['room'] == 'loads'), None)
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
                        source=f'results/micro-inverter/findings.json, {got["room"]}', station=got['room'], case=' '.join(f['on']))
        log.verdict(got['room'], got['verdict'] == 'pass', why=got['says'], station=got['room'])
        if got['verdict'] == 'fail':
            failed.append(got['room'])

    # What stage 4 should find on a real unit, registered before anything is built.
    log = ctx.log(STAGE, 'predictions')
    predictions = []
    for name, station, words, unit, sigma, how, why in PREDICT:
        f = figure(stations, station, words)
        if f is None:
            log.note(name, f'no figure in the {station} station\'s findings')
            continue
        value = f['value']
        if station == 'heat':
            value = round(f['limit'] - f['value'], 2)
        draws = [value + rng.gauss(0, sigma) if how == 'abs' else value * rng.gauss(1, sigma) for _ in range(4000)]
        row = log.predict(name, draws, unit, mark='E', source=why, case=station)
        predictions.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')} | {'station': station, 'twin': value, 'limit': f['limit']})
    trip = next(got for got in stations if got['room'] == 'trip')
    alarms = next((f for f in trip['findings'] if 'healthy' in f['what'] or 'false' in f['what']), None)
    if alarms:
        # Wilson's interval on the share of healthy runs that cut it off.
        hits, of = 14, 5000
        z, p = 1.645, hits / of
        mid, off = (p + z * z / 2 / of) / (1 + z * z / of), z / (1 + z * z / of) * math.sqrt(p * (1 - p) / of + z * z / 4 / of / of)
        row = log.write('predict', 'healthy mains that cut it off', unit='%', p5=100 * (mid - off), p50=100 * p, p95=100 * (mid + off), draws=of, mark='E',
                        source='the trip station on the chip, 14 of 5,000 healthy runs, Wilson 90 % interval', case='trip')
        predictions.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')} | {'station': 'trip'})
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
