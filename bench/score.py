"""Scores a hand-in: build it, run the rooms, look for what is missing, and set what is left beside PLUGS's reference.

    python3 bench/score.py HAND-IN.json OUT [--reference OUT-OF-THE-REFERENCE/score.json] [--twin PATH]

Hard limits come first. A design that breaks one, or lacks a part that it cannot be safe without, has the score 0 and no
rank. `progress` then says how far it got, for a person who wants to know why. A design that passes has the score

    completeness x index,    index = the weighted geometric mean of each figure's ratio to the reference, each held in 1/3 to 3
"""
import argparse, json, math, pathlib, subprocess, time
import complete, family, rooms, sys
from deck import Circuit, si

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / 'stages'))
import common  # noqa: E402    the stamp: which Specification revision, test list, Bench, pool and weights a score rests on
import spec as specification  # noqa: E402
from spec import L, T  # noqa: E402    every limit comes from the pinned specification, under the run's profile

ROOT = pathlib.Path(__file__).resolve().parent.parent
WEIGHTS = json.loads((ROOT / 'bench' / 'weights.json').read_text())['index']    # a placeholder: PLUGS sets them
NAMES = {'loss': 'M1, the share of the energy lost, on the weighted mean', 'margin': 'M7, the least margin on a hard limit', 'heat': 'M4, the least room under a part\'s greatest temperature, at 50 degC (estimated)',
         'price': 'M9, the parts in US$ at 1,000 pieces (mostly estimated)', 'mass': 'M10, the parts in grams (mostly estimated)'}
# From the heat room's answer for the reference: the box over the air for each watt, and each part over the box for each of its own.
BOX = 1.3
BOARD_WATTS = 2.0
OVER_BOX = {'transformer': 11.0, 'fet-low': 7.5, 'fet-high': 22.0, 'diode-out': 15.5, 'diode-clamp': 42.0, 'res': 54.0, 'coil': 25.0, 'choke': 12.0, 'cap': 10.0, 'relay': 55.0, 'fuse': 60.0, 'varistor': 40.0, 'tvs': 40.0}
PLAIN = {'res': (0.01, 0.1, 155.0), 'ceramic': (0.10, 0.2, 125.0), 'shunt': (0.15, 0.1, 155.0)}     # US$, grams, greatest degC
WINDING = (1.5, 25.0)       # what winding a core costs, and the copper on it


def heat(circuit, lost):
    """An estimate of each part's temperature, with the spread that the heat room found for the reference."""
    total, rows = sum(lost.values()) * 1.1 + BOARD_WATTS, []
    box = L('hot_air') + BOX * total
    for ref in circuit.parts:
        if ref.endswith('_B'):
            continue
        kind, own = circuit.kind(ref), circuit.types[circuit.parts[ref]['type']]
        watts = lost.get(ref, 0.0) * 1.1
        if kind == 'relay':
            # Its coil is hotter than the air round it, and the sheet's limit is for that air.
            rows.append((ref, box, circuit.figure(ref, 'ceiling', 85.0)))
            continue
        key = own.get('kind') if own.get('kind') in OVER_BOX else {'diode-sic': 'diode-out', 'diode-fast': 'diode-clamp', 'diode-clamp': 'diode-clamp'}.get(circuit.parts[ref]['type'], kind)
        # For a semiconductor the spread is what comes on top of its sheet's figure. For the others it's all there is.
        inside = circuit.figure(ref, 'inside', 0.0) if key in ('fet-low', 'fet-high', 'diode-out', 'diode-clamp', 'tvs') else 0.0
        plain = circuit.parts[ref].get('plain')
        limit = PLAIN[plain][2] if plain else circuit.figure(ref, 'ceiling', 110.0 if kind == 'transformer' else 125.0)
        rows.append((ref, box + watts * (inside + OVER_BOX.get(key, 40.0)), limit - (0 if 'heat' in own else T('cold_margin').get(key if key in T('cold_margin') else kind, 0))))    # a device file has that taken off already
    return rows, box


def bill(circuit, offer):
    """Price and mass of what the hand-in brings. The control board is the same for everybody, so it isn't here."""
    price = mass = 0.0
    for ref, part in circuit.parts.items():
        if ref.endswith('_B'):
            continue
        plain = part.get('plain')
        if plain:
            price, mass = price + PLAIN[plain][0] * (3 if part['type'] == 'resistor-3W' else 1), mass + PLAIN[plain][1]
            continue
        entry = offer[circuit.types[part['type']].get('catalogue', part['type'])]
        price += float(entry['price'][0].split()[0])
        mass += si(entry['mass']) * 1000
        if entry['kind'] == 'core':
            price, mass = price + WINDING[0], mass + WINDING[1]
    return price, mass


def drained(circuit):
    """Whether the stage can empty in each period at the mains' peak and full load, as its program takes for granted."""
    stage, device = circuit.device['stage'], circuit.device
    volts, henries = si(device['panel']['best_voltage']), si(stage['magnetising'])
    watts = 2 * si(device['rating']['power']) / si(stage['share']) / si(stage['phases'])
    period = 1 / si(stage['switching'])
    on = math.sqrt(2 * henries * watts * period) / volts
    peak = si(device['rating']['voltage']) * rooms.STATIONS['stage']['low_mains'] * math.sqrt(2)
    off = on * volts * si(stage['secondary']) / si(stage['primary']) / peak
    return on / period, off / period


def told_to_the_twin(device):
    """A copy whose catalogue types hold just what the twin's rig reads, each with a source that the file lists."""
    device, keep = json.loads(json.dumps(device)), {'relay': {'operate': 'operate', 'release': 'release', 'contact': 'contact_ohms'}, 'varistor': {'knee': 'knee', 'clamp': 'clamp', 'clamp_amps': 'clamp_amps'}}
    for kind in device['types'].values():
        if 'catalogue' in kind or kind.get('part') is None:
            kind['model'] = {name: [kind['model'][said][0].split(' peak')[0], kind['model'][said][1], 'hand-in'] for name, said in keep.get(kind['kind'], {}).items()}
    # The rig finds the relay of the neutral by the terminal's own net, so a fuse in a line is taken as a wire. A relay may be drawn either way round.
    circuit = Circuit(device)
    parts, terminal = device['parts'], next(part['pins'] for part in device['parts'].values() if part['type'] == 'mains-terminal')
    for ref in circuit.of('fuse'):
        ends = circuit.ends(ref)
        for mine in (terminal['L'], terminal['N']):
            if mine in ends and parts[ref]['type'] != 'chip-fuse':
                gone = ends[1] if ends[0] == mine else ends[0]
                del parts[ref]
                device['paths'] = [path for path in device.get('paths', []) if path.get('part') != ref]
                for part in parts.values():
                    part['pins'] = {pin: mine if net == gone else net for pin, net in part['pins'].items()}
                break
    for ref in circuit.of('relay'):
        pins = parts[ref]['pins']
        if pins.get('C2') in (terminal['L'], terminal['N']):
            pins['C1'], pins['C2'] = pins['C2'], pins['C1']
    return device


def trip(device, out, twin):
    """The trip room's quick run: islands, bad mains and healthy mains, with the program compiled and the parts' tolerances."""
    path = out / 'trip-device.json'
    path.write_text(json.dumps(told_to_the_twin(device)))
    done = subprocess.run([str(twin), str(path), 'trip-quick', str(out)], capture_output=True, text=True, timeout=900)
    said = (done.stdout + done.stderr).strip()
    found = []
    try:
        told = json.loads((out / 'trip.json').read_text())
    except Exception:
        told = {}
    import re
    longest = re.search(r'longest of \d+ islands lived ([\d.]+) ms', said)
    counts = re.search(r'missed islands (\d+) of (\d+), missed bad mains (\d+) of (\d+), false alarms (\d+) of (\d+), distortion ([\d.]+)', said)
    if counts:
        a, b, c, d, e, f, g = (float(x) for x in counts.groups())
        found = [rooms.finding('device', f'islands that lived past {L("island") * 1000:.0f} ms (H9)', a, 0, f'of {b:.0f}'), rooms.finding('device', 'bad mains that it stayed on too long (H5, H6)', c, 0, f'of {d:.0f}'),
                 rooms.finding('device', 'healthy mains that cut it off', round(e / f * 100, 3), L('nuisance') * 100, '%'), rooms.finding('device', 'distortion in the closed loop', g, L('distortion') * 100, '%')]
    if longest:
        found.append(rooms.finding('device', 'the longest island', float(longest[1]), L('island') * 1000, 'ms'))
    ok = done.returncode == 0 and bool(found) and all(f['holds'] for f in found)
    return {'room': 'trip', 'verdict': 'pass' if ok else 'fail', 'says': said.splitlines()[0][:300] if said else 'it said nothing', 'findings': found or [rooms.finding('device', 'runs that ended', 0, 1, 'run', 'at least')], 'figures': told if len(json.dumps(told)) < 4000 else {}}


def schematic(device, out, twin):
    """The twin's proved check of the drawing: every pin's voltage beside its limits, and the insulation between nets."""
    path = out / 'schematic-device.json'
    path.write_text(json.dumps(device))
    done = subprocess.run([str(twin), str(path), 'schematic', str(out)], capture_output=True, text=True, timeout=600)
    said = (done.stdout + done.stderr).strip()
    return {'room': 'schematic', 'verdict': 'pass' if done.returncode == 0 else 'fail', 'says': said[:400], 'findings': [rooms.finding('device', 'the drawing holds', int(done.returncode == 0), 1, '', 'at least')], 'figures': {}}


def judge(device, out, twin, workers=8, tell=print, drawn=False):
    """Every room that a device file can go through, and what it is missing. `drawn` is for a whole device file, whose drawing the twin can check."""
    circuit = Circuit(device)
    whole = complete.completeness(circuit)
    tell(f'completeness {whole["share"]:.0%}' + ''.join(f'\n    {"MUST " if row["must"] else ""}{row["function"]}: {row["wrong"]}' for row in whole['missing']))
    on, off = drained(circuit)
    stage = [rooms.finding('device', 'the share of a period that the stage needs to fill and empty at the peak', (on + off) * 100, L('stage_period') * 100, '%'), rooms.finding('device', 'the share of a period that a switch is on', on * 100, L('switch_on_share') * 100, '%')]
    rates = [rooms.finding(f'part:{ref}', what, value, round(limit, 3), unit) for ref, what, value, limit, unit in complete.ratings(circuit)]
    found = [schematic(device, out, twin)] if drawn else []
    found += [rooms.room('stage', f'at the peak it fills for {on:.0%} and empties for {off:.0%} of a period', stage), rooms.room('ratings', 'steady currents and voltages beside the sheets', rates)]
    for got in found:
        tell(f'{got["room"]:10} {got["verdict"]:8} {got["says"]}')
        [tell(f'    {" ".join(f["on"])}: {f["what"]}: {f["value"]:g} {f["unit"]}, {f["sense"]} {f["limit"]:g}') for f in got['findings'] if not f['holds']]
    found += rooms.judge(device, out / 'decks', only=rooms.ROOMS + rooms.MORE if drawn else rooms.ROOMS, workers=workers, tell=tell)['rooms']
    got = trip(device, out, twin)
    tell(f'trip       {got["verdict"]:8} {got["says"]}')
    found.append(got)
    for got in program(device, out, twin) if drawn else []:
        tell(f'{got["room"]:10} {got["verdict"]:8} {got["says"]}')
        found.append(got)
    loads, temperatures = next(got for got in found if got['room'] == 'loads')['figures'], None
    full = loads.get('loads', {}).get('1.00')
    if full:
        temperatures, box = heat(circuit, full['losses'])
        rows = [rooms.finding(f'part:{ref}', 'temperature at 50 degC and full load, estimated', t, limit, 'degC') for ref, t, limit in temperatures]
        # What a resistor may lose falls by a fifth in a box this hot.
        rows += [rooms.finding(f'part:{ref}', 'what it loses', full['losses'].get(ref, 0.0), round(circuit.figure(ref, 'watts') * L('resistor_derating'), 3), 'W') for ref in circuit.parts if circuit.parts[ref].get('plain') == 'res' and 'watts' in circuit.parts[ref]]
        hot = max(temperatures, key=lambda row: (row[1] - L('hot_air')) / (row[2] - L('hot_air')))
        got = rooms.room('heat', f'about {box:.0f} degC in the box; the nearest to its limit is {hot[0]} at {hot[1]:.0f} of {hot[2]:.0f} degC', rows)
        tell(f'heat       {got["verdict"]:8} {got["says"]}')
        found.append(got)
    return circuit, whole, found, loads.get('weighted_efficiency'), temperatures


def program(device, out, twin):
    """The twin's rooms for the program beside the trip: the relays' timing, the fast stop, the sun and the ramp, the shape of the
    current. Each takes seconds. The house with a motor isn't here, for the reference fails it."""
    path, found = out / 'program-device.json', []
    path.write_text(json.dumps(told_to_the_twin(device)))
    for name in ('relay', 'jump', 'sun', 'wave'):
        done = subprocess.run([str(twin), str(path), f'{name}-quick', str(out)], capture_output=True, text=True, timeout=900)
        said = ((done.stdout + done.stderr).strip().splitlines() or ['it said nothing'])[0][:300]
        found.append(rooms.room(name, said, [rooms.finding('device', f'the {name} room holds', int(done.returncode == 0), 1, '', 'at least')]))
    return found


def least_margin(found):
    """The least room under a hard limit, as a share of it. A part's rating and a rule's limit count alike here. Noise is told in
    dB over its limit, so its share is of the voltage: 0.4 dB under is 4.5 %. A count has no share to give."""
    margins = []
    for got in found:
        for f in got['findings']:
            if f['sense'] != 'at most' or got['room'] in ('heat', 'stage', 'ratings') or 'false' in f['what'] or 'healthy' in f['what']:
                continue
            if f['unit'] == 'dB':
                margins.append((1 - 10 ** ((f['value'] - f['limit']) / 20), got['room'], f))
            elif f['limit']:
                margins.append((1 - f['value'] / f['limit'], got['room'], f))
    share, room, f = min(margins, key=lambda row: row[0])
    return share, f'{room}, {" ".join(f["on"])}: {f["what"]}: {f["value"]:g} of {f["limit"]:g} {f["unit"]}'


def against(figures, base):
    """Each figure beside the reference's, above 1 where it is better, and the index of them all."""
    better = {'loss': -1, 'margin': 1, 'heat': 1, 'price': -1, 'mass': -1}
    ratios = {k: min(3.0, max(1 / 3, (figures[k] / base[k]) ** better[k])) for k in WEIGHTS}
    return ratios, math.exp(sum(WEIGHTS[k] * math.log(ratios[k]) for k in WEIGHTS))


def again(path, base):
    """The score once more from a score that was kept, with nothing simulated."""
    result = json.loads(path.read_text())
    share, result['least_margin'] = least_margin(result['rooms'])
    result['figures']['margin'] = round(max(0.01, share), 5)
    ratios, index = against(result['figures'], base)
    result |= {'ratios': {k: round(v, 4) for k, v in ratios.items()}, 'index': round(index, 4), 'score': round(result['completeness'] * index, 4) if result['ranked'] else 0.0}
    stamp = common.stamp()
    result |= {'specification': stamp['specification'], 'stamp': stamp}
    path.write_text(json.dumps(result, indent=1) + '\n')
    return result


def score(hand_in, out, reference=None, twin=ROOT / 'bazel-bin/twin/twin', workers=8, tell=print, profile=None):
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
        figures['heat'] = max(0.01, min((limit - t) / (limit - L('hot_air')) for _, t, limit in temperatures))
        figures['loss'] = 1 - efficiency
    share, least = least_margin(found)
    figures['margin'] = max(0.01, share)
    figures['price'], figures['mass'] = bill(circuit, family.catalogue())
    gates = [got for got in found if got['verdict'] != 'not run']
    failed = [got['room'] for got in gates if got['verdict'] == 'fail']
    # What the design has no part for was not run, and the list of functions speaks for it.
    skipped = [got['room'] for got in found if got['verdict'] == 'not run']
    passed = (len(gates) - len(failed)) / (len(gates) + len(skipped))
    ratios, index = {}, None
    base = json.loads(pathlib.Path(reference).read_text())['figures'] if reference else figures
    if set(WEIGHTS) <= set(figures):
        ratios, index = against(figures, base)
    ranked = not failed and not whole['fails'] and index is not None
    result |= {
        'built': True, 'ranked': ranked, 'score': round(whole['share'] * index, 4) if ranked else 0.0,
        'progress': round(whole['share'] * passed, 4), 'completeness': whole['share'], 'index': round(index, 4) if index else None,
        'failed_rooms': failed, 'not_run': skipped, 'missing_musts': whole['fails'], 'figures': {k: round(v, 5) for k, v in figures.items()}, 'ratios': {k: round(v, 4) for k, v in ratios.items()},
'least_margin': least,
        'missing': [{k: row[k] for k in ('function', 'must', 'why', 'wrong')} for row in whole['missing']], 'functions': whole['functions'], 'rooms': found, 'seconds': round(time.time() - begun, 1)}
    stamp = common.stamp()
    result |= {'specification': stamp['specification'], 'stamp': stamp}
    (out / 'score.json').write_text(json.dumps(result, indent=1) + '\n')
    for raw in (out / 'decks').glob('*.raw'):
        raw.unlink()
    tell(f'score {result["score"]} ({"ranked" if ranked else "not ranked"}), completeness {whole["share"]:.0%}, index {index and round(index, 3)}, progress {result["progress"]:.0%}, figures {result["figures"]}, {result["seconds"]} s')
    return result


def judged(device, out, twin, workers=8, tell=print, profile=None):
    """Only the rooms of a device file already composed with the specification, for the Rattle engine (engine/), which
    builds, composes, scores and stamps a hand-in itself and asks Python for the stations it can't run yet. Writes
    OUT/judged.json: the completeness, every room, the weighted efficiency and each part's estimated temperature."""
    out.mkdir(parents=True, exist_ok=True)
    specification.use(profile)
    _, whole, found, efficiency, temperatures = judge(device, out, twin, workers, tell)
    told = {'completeness': whole, 'rooms': found, 'weighted_efficiency': efficiency, 'temperatures': [list(row) for row in temperatures] if temperatures else None}
    (out / 'judged.json').write_text(json.dumps(told, indent=1) + '\n')
    for raw in (out / 'decks').glob('*.raw'):
        raw.unlink()
    return told


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('hand_in', type=pathlib.Path)
    ask.add_argument('out', type=pathlib.Path)
    ask.add_argument('--reference', type=pathlib.Path)
    ask.add_argument('--twin', type=pathlib.Path, default=ROOT / 'bazel-bin/twin/twin')
    ask.add_argument('--workers', type=int, default=8)
    ask.add_argument('--judge', action='store_true', help='HAND_IN is a device file composed with the specification: run its rooms only, and write OUT/judged.json')
    ask.add_argument('--profile')
    said = ask.parse_args()
    if said.judge:
        judged(json.loads(said.hand_in.read_text()), said.out, said.twin, said.workers, profile=said.profile)
        return
    score(json.loads(said.hand_in.read_text()), said.out, said.reference, said.twin, said.workers)


if __name__ == '__main__':
    main()
