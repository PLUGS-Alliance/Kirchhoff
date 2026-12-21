"""Scores a hand-in: build it, run the stations, look for what is missing, and set what is left beside PLUGS's reference.

    python3 bench/score.py HAND-IN.json OUT [--reference OUT-OF-THE-REFERENCE/score.json] [--twin PATH]

Hard limits come first. A design that breaks one, or lacks a part that it cannot be safe without, has the score 0 and no
rank. `progress` then says how far it got, for a person who wants to know why. A design that passes has the score

    completeness x index,    index = the weighted geometric mean of each figure's ratio to the reference, each held in 1/3 to 3
"""
import argparse, json, math, pathlib, re, subprocess, time
import complete, family, stations, sys
from deck import FAMILY, Circuit, fact, si

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / 'stages'))
import common  # noqa: E402    the stamp: which Specification revision, test list, Bench, pool and weights a score rests on
import spec as specification  # noqa: E402
from spec import L, T  # noqa: E402    every limit comes from the pinned specification, under the run's profile

ROOT = pathlib.Path(__file__).resolve().parent.parent
# The score's facts are written once, in engine/engine.json, which the Rattle engine and gates/ read too: the weights' file,
# which way each figure is better, the clamp, the floor, what the least margin leaves out, the digits, the bill of a
# hand-in's plain parts, and the words of the trip station.
ENGINE = json.loads((ROOT / 'engine' / 'engine.json').read_text())
SCORE, BILL, TRIP, ASKED = ENGINE['score'], ENGINE['bill'], ENGINE['adapters']['trip'], ENGINE['adapters']['python']
TWIN = ENGINE['adapters']['twin']       # the twin's program, and how much of what it says is kept
WEIGHTS = json.loads((ROOT / SCORE['weights']).read_text())[SCORE['weights_key']]    # a placeholder: PLUGS sets them
BETTER = {k: {'more': 1, 'less': -1}[v] for k, v in SCORE['better'].items()}
DIGITS = SCORE['digits']
# The heat estimate's figures, from the heat station's answer for the reference: bench/circuit.json's `heat`.
HEAT = fact('heat')
BOARD_MARK = FAMILY
for _key in BILL['board_mark']:
    BOARD_MARK = BOARD_MARK[_key]
# What a plain part and a core's winding cost, in US$, and weigh, in grams.
PLAIN = {k: (float(v[0].split()[0]), si(v[1]) * 1000) for k, v in BILL['plain'].items()}
WINDING = (float(BILL['winding'][0].split()[0]), si(BILL['winding'][1]) * 1000)


def heat(circuit, lost):
    """An estimate of each part's temperature, with the spread that the heat station found for the reference."""
    total, rows = sum(lost.values()) * HEAT['margin'] + HEAT['board_watts'], []
    box = L('hot_air') + HEAT['box'] * total
    over_box, ceiling = HEAT['over_box'], HEAT['ceiling']
    for ref in circuit.parts:
        if ref.endswith(BOARD_MARK):
            continue
        kind, own = circuit.kind(ref), circuit.types[circuit.parts[ref]['type']]
        watts = lost.get(ref, 0.0) * HEAT['margin']
        if kind == 'relay':
            # Its coil is hotter than the air round it, and the sheet's limit is for that air.
            rows.append((ref, box, circuit.figure(ref, 'ceiling', ceiling[kind])))
            continue
        key = own.get('kind') if own.get('kind') in over_box else HEAT['by_type'].get(circuit.parts[ref]['type'], kind)
        # For a semiconductor the spread is what comes on top of its sheet's figure. For the others it's all there is.
        inside = circuit.figure(ref, 'inside', 0.0) if key in HEAT['on_sheet'] else 0.0
        plain = circuit.parts[ref].get('plain')
        limit = HEAT['plain'][plain] if plain else circuit.figure(ref, 'ceiling', ceiling.get(kind, ceiling['otherwise']))
        rows.append((ref, box + watts * (inside + over_box.get(key, HEAT['otherwise'])), limit - (0 if 'heat' in own else T('cold_margin').get(key if key in T('cold_margin') else kind, 0))))    # a device file has that taken off already
    return rows, box


def bill(circuit, offer):
    """Price and mass of what the hand-in brings. The control board is the same for everybody, so it isn't here."""
    price = mass = 0.0
    for ref, part in circuit.parts.items():
        if ref.endswith(BOARD_MARK):
            continue
        plain = part.get('plain')
        if plain:
            price, mass = price + PLAIN[plain][0] * BILL['times'].get(part['type'], 1), mass + PLAIN[plain][1]
            continue
        entry = offer[circuit.types[part['type']].get('catalogue', part['type'])]
        price += float(entry['price'][0].split()[0])
        mass += si(entry['mass']) * 1000
        if entry['kind'] == BILL['wound']:
            price, mass = price + WINDING[0], mass + WINDING[1]
    return price, mass


def drained(circuit):
    """Whether the stage can empty in each period at the mains' peak and full load, as its program takes for granted."""
    stage, device = circuit.device['stage'], circuit.device
    volts, henries = si(device['panel']['best_voltage']), si(stage['magnetising'])
    watts = 2 * si(device['rating']['power']) / si(stage['share']) / si(stage['phases'])
    period = 1 / si(stage['switching'])
    on = math.sqrt(2 * henries * watts * period) / volts
    peak = si(device['rating']['voltage']) * stations.SETTINGS['stage']['low_mains'] * math.sqrt(2)
    off = on * volts * si(stage['secondary']) / si(stage['primary']) / peak
    return on / period, off / period


def told_to_the_twin(device):
    """A copy whose catalogue types hold just what the twin's rig reads, each with a source that the file lists."""
    device, keep = json.loads(json.dumps(device)), TRIP['models']
    for kind in device['types'].values():
        if 'catalogue' in kind or kind.get('part') is None:
            kind['model'] = {name: [kind['model'][said][0].split(TRIP['model_cut'])[0], kind['model'][said][1], TRIP['model_source']] for name, said in keep.get(kind['kind'], {}).items()}
    # The rig finds the relay of the neutral by the terminal's own net, so a fuse in a line is taken as a wire. A relay may be drawn either way round.
    circuit = Circuit(device)
    parts, terminal = device['parts'], next(part['pins'] for part in device['parts'].values() if part['type'] == TRIP['terminal_type'])
    mains = tuple(terminal[pin] for pin in TRIP['terminal_pins'])
    first, second = TRIP['relay_pins']
    for ref in circuit.of('fuse'):
        ends = circuit.ends(ref)
        for mine in mains:
            if mine in ends and parts[ref]['type'] != TRIP['main_fuse_type']:
                gone = ends[1] if ends[0] == mine else ends[0]
                del parts[ref]
                device['paths'] = [path for path in device.get('paths', []) if path.get('part') != ref]
                for part in parts.values():
                    part['pins'] = {pin: mine if net == gone else net for pin, net in part['pins'].items()}
                break
    for ref in circuit.of('relay'):
        pins = parts[ref]['pins']
        if pins.get(second) in mains:
            pins[first], pins[second] = pins[second], pins[first]
    return device


def trip(device, out, twin):
    """The trip station's quick run: islands, bad mains and healthy mains, with the program compiled and the parts' tolerances."""
    path = out / TRIP['device']
    path.write_text(json.dumps(told_to_the_twin(device)))
    done = subprocess.run([str(twin), str(path), TRIP['station'], str(out)], capture_output=True, text=True, timeout=900)
    said = (done.stdout + done.stderr).strip()
    found, words = [], TRIP['findings']
    try:
        told = json.loads((out / TRIP['answer']).read_text())
    except Exception:
        told = {}
    longest = re.search(pattern(TRIP['longest']), said)
    counts = re.search(pattern(TRIP['counts']), said)
    if counts:
        a, b, c, d, e, f, g = (float(x) for x in counts.groups())
        found = [stations.finding('device', words['islands'].replace('{island_ms}', f'{L("island") * 1000:.0f}'), a, 0, f'of {b:.0f}'), stations.finding('device', words['bad'], c, 0, f'of {d:.0f}'),
                 stations.finding('device', words['healthy'], round(e / f * 100, 3), L('nuisance') * 100, '%'), stations.finding('device', words['distortion'], g, L('distortion') * 100, '%')]
    if longest:
        found.append(stations.finding('device', words['longest'], float(longest[1]), L('island') * 1000, 'ms'))
    ok = done.returncode == 0 and bool(found) and all(f['holds'] for f in found)
    return {'station': 'trip', 'verdict': 'pass' if ok else 'fail', 'says': said.splitlines()[0][:TRIP['keep_said']] if said else TRIP['said_nothing'], 'findings': found or [stations.finding('device', 'runs that ended', 0, 1, 'run', 'at least')], 'figures': told if len(json.dumps(told)) < TRIP['figures_under'] else {}}


def pattern(words):
    """engine.json's words of the twin as a regular expression: {n} a whole number, {N} one that is kept, {x} a kept number with a point."""
    out = ''
    for piece in re.split(r'(\{[nNx]\})', words):
        out += {'{n}': r'\d+', '{N}': r'(\d+)', '{x}': r'([\d.]+)'}.get(piece, re.escape(piece))
    return out


def schematic(device, out, twin):
    """The twin's proved check of the drawing: every pin's voltage beside its limits, and the insulation between nets."""
    path = out / 'schematic-device.json'
    path.write_text(json.dumps(device))
    done = subprocess.run([str(twin), str(path), 'schematic', str(out)], capture_output=True, text=True, timeout=600)
    said = (done.stdout + done.stderr).strip()
    return {'station': 'schematic', 'verdict': 'pass' if done.returncode == 0 else 'fail', 'says': said[:TWIN['keep_said']], 'findings': [stations.finding('device', 'the drawing holds', int(done.returncode == 0), 1, '', 'at least')], 'figures': {}}


def judge(device, out, twin, workers=8, tell=print, drawn=False):
    """Every station that a device file can go through, and what it is missing. `drawn` is for a whole device file, whose drawing the twin can check."""
    circuit = Circuit(device)
    whole = complete.completeness(circuit)
    tell(f'completeness {whole["share"]:.0%}' + ''.join(f'\n    {"MUST " if row["must"] else ""}{row["function"]}: {row["wrong"]}' for row in whole['missing']))
    on, off = drained(circuit)
    stage = [stations.finding('device', 'the share of a period that the stage needs to fill and empty at the peak', (on + off) * 100, L('stage_period') * 100, '%'), stations.finding('device', 'the share of a period that a switch is on', on * 100, L('switch_on_share') * 100, '%')]
    rates = [stations.finding(f'part:{ref}', what, value, round(limit, 3), unit) for ref, what, value, limit, unit in complete.ratings(circuit)]
    found = [schematic(device, out, twin)] if drawn else []
    found += [stations.station('stage', f'at the peak it fills for {on:.0%} and empties for {off:.0%} of a period', stage), stations.station('ratings', 'steady currents and voltages beside the sheets', rates)]
    for got in found:
        tell(f'{got["station"]:10} {got["verdict"]:8} {got["says"]}')
        [tell(f'    {" ".join(f["on"])}: {f["what"]}: {f["value"]:g} {f["unit"]}, {f["sense"]} {f["limit"]:g}') for f in got['findings'] if not f['holds']]
    found += stations.judge(device, out / 'decks', only=stations.STATIONS + stations.MORE if drawn else stations.STATIONS, workers=workers, tell=tell)['stations']
    got = trip(device, out, twin)
    tell(f'trip       {got["verdict"]:8} {got["says"]}')
    found.append(got)
    for got in program(device, out, twin) if drawn else []:
        tell(f'{got["station"]:10} {got["verdict"]:8} {got["says"]}')
        found.append(got)
    loads, temperatures = next(got for got in found if got['station'] == 'loads')['figures'], None
    full = loads.get('loads', {}).get(stations.FULL)
    if full:
        temperatures, box = heat(circuit, full['losses'])
        rows = [stations.finding(f'part:{ref}', 'temperature at 50 degC and full load, estimated', t, limit, 'degC') for ref, t, limit in temperatures]
        # What a resistor may lose falls by a fifth in a box this hot.
        rows += [stations.finding(f'part:{ref}', 'what it loses', full['losses'].get(ref, 0.0), round(circuit.figure(ref, 'watts') * L('resistor_derating'), 3), 'W') for ref in circuit.parts if circuit.parts[ref].get('plain') == HEAT['derated'] and 'watts' in circuit.parts[ref]]
        hot = max(temperatures, key=lambda row: (row[1] - L('hot_air')) / (row[2] - L('hot_air')))
        got = stations.station('heat', f'about {box:.0f} degC in the box; the nearest to its limit is {hot[0]} at {hot[1]:.0f} of {hot[2]:.0f} degC', rows)
        tell(f'heat       {got["verdict"]:8} {got["says"]}')
        found.append(got)
    return circuit, whole, found, loads.get('weighted_efficiency'), temperatures


def program(device, out, twin):
    """The twin's stations for the program beside the trip: the relays' timing, the fast stop, the sun and the ramp, the shape of the
    current. Each takes seconds. The house with a motor isn't here, for the reference fails it."""
    path, found = out / 'program-device.json', []
    path.write_text(json.dumps(told_to_the_twin(device)))
    for name in ('relay', 'jump', 'sun', 'wave'):
        done = subprocess.run([str(twin), str(path), f'{name}-quick', str(out)], capture_output=True, text=True, timeout=900)
        said = ((done.stdout + done.stderr).strip().splitlines() or [TRIP['said_nothing']])[0][:TRIP['keep_said']]
        found.append(stations.station(name, said, [stations.finding('device', f'the {name} station holds', int(done.returncode == 0), 1, '', 'at least')]))
    return found


def least_margin(found):
    """The least headroom under a hard limit, as a share of it. A part's rating and a rule's limit count alike here. Noise is told in
    dB over its limit, so its share is of the voltage: 0.4 dB under is 4.5 %. A count has no share to give."""
    margins, leave = [], SCORE['margin']
    for got in found:
        for f in got['findings']:
            if f['sense'] != 'at most' or got['station'] in leave['leave_out_stations'] or any(word in f['what'] for word in leave['leave_out_words']):
                continue
            if f['unit'] == leave['decibels']:
                margins.append((1 - 10 ** ((f['value'] - f['limit']) / 20), got['station'], f))
            elif f['limit']:
                margins.append((1 - f['value'] / f['limit'], got['station'], f))
    share, station, f = min(margins, key=lambda row: row[0])
    return share, f'{station}, {" ".join(f["on"])}: {f["what"]}: {f["value"]:g} of {f["limit"]:g} {f["unit"]}'


def against(figures, base):
    """Each figure beside the reference's, above 1 where it is better, and the index of them all."""
    ratios = {k: min(SCORE['most_ratio'], max(SCORE['least_ratio'], (figures[k] / base[k]) ** BETTER[k])) for k in WEIGHTS}
    return ratios, math.exp(sum(WEIGHTS[k] * math.log(ratios[k]) for k in WEIGHTS))


def again(path, base):
    """The score once more from a score that was kept, with nothing simulated."""
    result = json.loads(path.read_text())
    share, result['least_margin'] = least_margin(result['stations'])
    result['figures']['margin'] = round(max(SCORE['floor'], share), DIGITS['figures'])
    ratios, index = against(result['figures'], base)
    result |= {'ratios': {k: round(v, DIGITS['ratios']) for k, v in ratios.items()}, 'index': round(index, DIGITS['index']), 'score': round(result['completeness'] * index, DIGITS['score']) if result['ranked'] else 0.0}
    stamp = common.stamp()
    result |= {'specification': stamp['specification'], 'stamp': stamp}
    path.write_text(json.dumps(result, indent=1) + '\n')
    return result


def score(hand_in, out, reference=None, twin=ROOT / TWIN['program'], workers=8, tell=print, profile=None):
    out.mkdir(parents=True, exist_ok=True)
    begun = time.time()
    result = {'name': hand_in.get('name') if isinstance(hand_in, dict) else None}
    try:
        device = family.build(hand_in)
    except family.Wrong as wrong:
        faults = wrong.args[0]
        tell('it cannot be built:\n  ' + '\n  '.join(faults))
        result |= {'built': False, 'faults': faults, 'score': 0.0, 'ranked': False, 'progress': 0.0, 'why': 'it cannot be built'}
        stamp = common.stamp()
        result |= {'specification': stamp['specification'], 'stamp': stamp}
        (out / 'score.json').write_text(json.dumps(result, indent=1) + '\n')
        return result
    # The design says what it is; the limits that it is judged by come from the specification, under one profile.
    profile = specification.use(profile)
    device.pop('rules', None)
    device = specification.default().compose(device, profile)
    (out / 'device.json').write_text(json.dumps(device, indent=1))
    circuit, whole, found, efficiency, temperatures = judge(device, out, twin, workers, tell)
    figures = {}
    if temperatures:
        figures['heat'] = max(SCORE['floor'], min((limit - t) / (limit - L(SCORE['hot_air'])) for _, t, limit in temperatures))
        figures['loss'] = 1 - efficiency
    share, least = least_margin(found)
    figures['margin'] = max(SCORE['floor'], share)
    figures['price'], figures['mass'] = bill(circuit, family.catalogue())
    gates = [got for got in found if got['verdict'] != 'not run']
    failed = [got['station'] for got in gates if got['verdict'] == 'fail']
    # What the design has no part for was not run, and the list of functions speaks for it.
    skipped = [got['station'] for got in found if got['verdict'] == 'not run']
    passed = (len(gates) - len(failed)) / (len(gates) + len(skipped))
    ratios, index = {}, None
    base = json.loads(pathlib.Path(reference).read_text())['figures'] if reference else figures
    if set(WEIGHTS) <= set(figures):
        ratios, index = against(figures, base)
    ranked = not failed and not whole['fails'] and index is not None
    result |= {
        'built': True, 'ranked': ranked, 'score': round(whole['share'] * index, DIGITS['score']) if ranked else 0.0,
        'progress': round(whole['share'] * passed, DIGITS['progress']), 'completeness': whole['share'], 'index': round(index, DIGITS['index']) if index else None,
        'failed_stations': failed, 'not_run': skipped, 'missing_musts': whole['fails'], 'figures': {k: round(v, DIGITS['figures']) for k, v in figures.items()}, 'ratios': {k: round(v, DIGITS['ratios']) for k, v in ratios.items()},
'least_margin': least,
        'missing': [{k: row[k] for k in ('function', 'must', 'why', 'wrong')} for row in whole['missing']], 'functions': whole['functions'], 'stations': found, 'seconds': round(time.time() - begun, DIGITS['seconds'])}
    stamp = common.stamp()
    result |= {'specification': stamp['specification'], 'stamp': stamp}
    (out / 'score.json').write_text(json.dumps(result, indent=1) + '\n')
    for raw in (out / 'decks').glob('*.raw'):
        raw.unlink()
    tell(f'score {result["score"]} ({"ranked" if ranked else "not ranked"}), completeness {whole["share"]:.0%}, index {index and round(index, 3)}, progress {result["progress"]:.0%}, figures {result["figures"]}, {result["seconds"]} s')
    return result


def judged(device, out, twin, workers=8, tell=print, profile=None):
    """Only the stations of a device file already composed with the specification, for the Rattle engine (engine/), which
    builds, composes, scores and stamps a hand-in itself and asks Python for the stations it can't run yet. Writes
    OUT/judged.json: the completeness, every station, the weighted efficiency and each part's estimated temperature."""
    out.mkdir(parents=True, exist_ok=True)
    specification.use(profile)
    _, whole, found, efficiency, temperatures = judge(device, out, twin, workers, tell)
    # The answer's name and keys are what the engine reads: engine/engine.json's adapters.python.
    told = {said: value for said, value in ((ASKED['completeness'], whole), (ASKED['stations'], found), (ASKED['efficiency'], efficiency),
                                            (ASKED['temperatures'], [list(row) for row in temperatures] if temperatures else None))}
    (out / ASKED['answer']).write_text(json.dumps(told, indent=1) + '\n')
    for raw in (out / 'decks').glob('*.raw'):
        raw.unlink()
    return told


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('hand_in', type=pathlib.Path)
    ask.add_argument('out', type=pathlib.Path)
    ask.add_argument('--reference', type=pathlib.Path)
    ask.add_argument('--twin', type=pathlib.Path, default=ROOT / TWIN['program'])
    ask.add_argument('--workers', type=int, default=8)
    ask.add_argument('--judge', action='store_true', help='HAND_IN is a device file composed with the specification: run its stations only, and write OUT/judged.json')
    ask.add_argument('--profile')
    said = ask.parse_args()
    if said.judge:
        judged(json.loads(said.hand_in.read_text()), said.out, said.twin, said.workers, profile=said.profile)
        return
    score(json.loads(said.hand_in.read_text()), said.out, said.reference, said.twin, said.workers)


if __name__ == '__main__':
    main()
