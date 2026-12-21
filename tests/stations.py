#!/usr/bin/env python3
"""Spoils the micro-inverter one thing at a time, and looks whether the stations notice.

    python3 tests/stations.py TWIN schematic|board|circuit|devices [OUT]

TWIN is the built program, and OUT the folder that its stations wrote to (default: out). Each case is faulty or sound. A
faulty one that passes is a miss, and a sound one that is refused is a false alarm. The score is 1, less the share of
misses, less the share of false alarms. Nothing here is a part of the twin: it only changes its inputs.

  schematic   changes the device file, and runs the schematic check
  board       changes the released board's edits, and has the proved crate judge them again
  circuit     tampers with what ngspice answered, and runs the circuit check on it
  devices     changes the device file, has ngspice solve the new circuit round the peak, and runs the circuit check on it

The cases are data, in tests/spoiled.json; the Rattle port, spoil/, reads the same file.
"""
import copy, json, pathlib, shutil, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'bench'))
import spec

SPOILED = json.loads((HERE / 'spoiled.json').read_text())

# The design with the specification's rules beside it: the twin reads its limits from the file it is given.
DEVICE = spec.composed_path(HERE.parent / SPOILED['design'])


def twin(device, station, out):
    # The same firmware as in the run that is spoiled here, if there was one.
    done = subprocess.run([TWIN, str(device), station, str(out), *FIRMWARE], capture_output=True, text=True)
    said = (done.stdout + done.stderr).strip().splitlines()
    # A panic or a signal is no verdict.
    assert done.returncode in (0, 1, 2), said[-3:]
    fails = [line.strip() for line in said if 'FAIL' in line]
    return done.returncode != 0, (fails or said or [''])[0][:150]


def tally(name, results):
    missed = alarms = faulty = sound = 0
    for title, bad, refused, why in results:
        print(f"  {'right' if refused == bad else 'WRONG'} {title}: {why if refused else 'passed'}")
        faulty += bad
        sound += not bad
        missed += bad and not refused
        alarms += refused and not bad
    score = max(0, 1 - missed / faulty - alarms / sound)
    print(f'{name}: missed {missed} of {faulty}, refused {alarms} of {sound} sound ones, score {score:.3f}')
    return missed


def inside(d, path):
    for key in path:
        d = d[key]
    return d


def edit_device(d, how):
    """One edit of the device file: fields set as dict.update sets them, fields set in the items of a list whose field
    matches, or an object's fields turned round."""
    if 'set' in how:
        inside(d, how['set']).update(copy.deepcopy(how['to']))
    elif 'set_where' in how:
        for item in inside(d, how['set_where']):
            if item[how['field']] == how['is']:
                item.update(copy.deepcopy(how['to']))
    elif 'reverse' in how:
        place = inside(d, how['reverse'][:-1])
        place[how['reverse'][-1]] = dict(reversed(list(place[how['reverse'][-1]].items())))
    else:
        raise SystemExit(f'tests/spoiled.json: an edit of the device that this script does not know: {how}')


def spoiled_device(case):
    d = json.loads(DEVICE.read_text())
    for how in case['edits']:
        edit_device(d, how)
    return d


def schematic(out):
    group = SPOILED['schematic']
    results = []
    for case in group['cases']:
        d = spoiled_device(case)
        folder = out / SPOILED['spoiled']
        folder.mkdir(exist_ok=True)
        (folder / 'device.json').write_text(json.dumps(d))
        results.append((case['title'], bool(case['faulty']), *twin(folder / 'device.json', group['station'], folder)))
    shutil.rmtree(out / SPOILED['spoiled'])
    return tally('schematic', results)


def board(out):
    group = SPOILED['board']
    edits = [json.loads(line) for line in (out / group['file']).read_text().splitlines()]
    copper = [k for k, e in enumerate(edits) if e['tool'] in group['copper']]
    tracks = [k for k in copper if edits[k]['tool'] == group['track']]
    long = lambda k: abs(edits[k]['args']['x1'] - edits[k]['args']['x0']) + abs(edits[k]['args']['y1'] - edits[k]['args']['y0'])
    rule = group['straight']
    straight = [k for k in tracks if edits[k]['args']['width'] == rule['width'] and long(k) > rule['longer_than']
                and (edits[k]['args']['x0'] == edits[k]['args']['x1'] or edits[k]['args']['y0'] == edits[k]['args']['y1'])]

    def pick(which):
        """The place in the edits of the one that a case names."""
        if 'part' in which:
            return next(k for k, e in enumerate(edits) if e['tool'] == group['place'] and e['args']['part'] == which['part'])
        if 'straight' in which:
            return straight[0] if which['straight'] == 'first' else max(straight, key=long)
        found = [k for k in copper if edits[k]['tool'] == which['tool'] and edits[k]['args']['net'] == which['net']]
        return found[0] if which['which'] == 'first' else max(found, key=long)

    def figure(value):
        """A figure as it is, or one taken from another edit, with something added."""
        if not isinstance(value, dict):
            return value
        got = edits[pick(value['of'])]['args'][value['take']]
        return got + value['plus'] if 'plus' in value else got

    def change(e, how):
        if 'drop' in how:
            e.pop(pick(how['drop']))
        elif 'shorten' in how:
            a = e[pick(how['shorten'])]['args']
            key, more = (('x1', how['by'] if a['x1'] < a['x0'] else -how['by']) if a['y0'] == a['y1'] else
                         ('y1', how['by'] if a['y1'] < a['y0'] else -how['by']))
            a[key] = round(a[key] + more, 6)
        elif 'move' in how:
            a = e[pick(how['move'])]['args']
            for key, more in how['by'].items():
                a[key] = round(a[key] + more, 6)
        elif 'move_to' in how:
            there = edits[pick(how['at'])]['args']
            e[pick(how['move_to'])]['args'].update({key: there[key] for key in how['fields']})
        elif 'halve' in how:
            a = e[pick(how['halve'])]['args']
            low, high = min(('x0', 'x1'), ('y0', 'y1'), key=lambda pair: a[pair[1]] - a[pair[0]])
            a[high] = round((a[low] + a[high]) / 2, 6)
        elif 'split' in how:
            k = pick(how['split'])
            a = e[k]['args']
            mx, my = round((a['x0'] + a['x1']) / 2, 1), round((a['y0'] + a['y1']) / 2, 1)
            one, two = dict(a, x1=mx, y1=my), dict(a, x0=mx, y0=my)
            e[k]['args'] = one
            e.append(dict(tool=group['track'], args=two))
            # A square where they meet, as the router puts one at each end.
            w = a['width'] / 2
            e.append(dict(tool=group['plate'], args=dict(net=a['net'], side=a['side'], x0=round(mx - w, 6), x1=round(mx + w, 6),
                                                         y0=round(my - w, 6), y1=round(my + w, 6))))
        elif 'add' in how:
            e.append(dict(tool=how['add'], args={key: figure(value) for key, value in how['args'].items()}))
        elif 'copy' in how:
            e.append(copy.deepcopy(e[pick(how['copy'])]))
        elif 'reverse_copper' in how:
            e[copper[0]:copper[-1] + 1] = list(reversed(e[copper[0]:copper[-1] + 1]))
        elif 'drop_last' in how:
            e.pop()
        else:
            raise SystemExit(f'tests/spoiled.json: an edit of the board that this script does not know: {how}')

    results = []
    for case in group['cases']:
        e = copy.deepcopy(edits)
        change(e, case['edit'])
        folder = out / SPOILED['spoiled']
        folder.mkdir(exist_ok=True)
        (folder / group['file']).write_text(''.join(json.dumps(x) + '\n' for x in e))
        results.append((case['title'], bool(case['faulty']), *twin(DEVICE, group['station'], folder)))
    shutil.rmtree(out / SPOILED['spoiled'])
    return tally('board', results)


def raw(path):
    """The names in a binary file of ngspice, and its numbers as they lie in the file."""
    import numpy
    with open(path, 'rb') as file:
        names, rows, listing, at = [], 0, False, 0
        for line in file:
            at += len(line)
            text = line.decode(errors='replace')
            if text.startswith('Binary:'):
                break
            if text.startswith('No. Points:'):
                rows = int(text[11:])
            elif text.startswith('Variables:'):
                listing = True
            elif listing and text.split():
                names.append(text.split()[1])
    table = numpy.memmap(path, dtype='<f8', mode='r+', offset=at, shape=(rows, len(names)))
    return table, {name: k for k, name in enumerate(names)}


def circuit(out):
    import numpy
    group = SPOILED['circuit']
    folder = out / group['folder']
    tables = {}
    for case in group['cases']:
        if case['file'] not in tables:
            tables[case['file']] = raw(folder / case['file'])
    rng = numpy.random.default_rng(group['seed'])
    where = group['opened']
    opened = float(next(line.split()[where['word']] for line in (folder / where['deck']).read_text().splitlines() if line.startswith(where['line'])))
    currents, largest = group['currents'], {}

    def column(which):
        """A column by its name, or the current with the largest swing in every so many rows of a file."""
        if isinstance(which, str):
            return which
        file = which['largest_current']
        if file not in largest:
            table, names = tables[file]
            amps = [n for n in names if n.startswith(currents['starts']) or currents['holds'] in n]
            largest[file] = max(amps, key=lambda n: float(numpy.abs(table[::currents['every'], names[n]]).max()))
        return largest[file]

    def changed(t, k, time, how):
        if 'scale' in how:
            return t[:, k] * how['scale']
        if 'add' in how:
            return t[:, k] + how['add']
        if 'roll' in how:
            return numpy.roll(t[:, k], how['roll'])
        if 'zero_every' in how:
            return numpy.where(numpy.arange(len(t)) % how['zero_every'] < 1, 0, t[:, k])
        if 'nan_at_middle' in how:
            return numpy.where(numpy.arange(len(t)) == len(t) // 2, numpy.nan, t[:, k])
        if 'zero_after_open' in how:
            return numpy.where(time > opened + how['zero_after_open'], 0, t[:, k])
        if 'noise_times' in how:
            return t[:, k] * (1 + how['noise_times'] * rng.standard_normal(len(t)))
        if 'noise_plus' in how:
            return t[:, k] + how['noise_plus'] * rng.standard_normal(len(t))
        raise SystemExit(f'tests/spoiled.json: a change of the circuit that this script does not know: {how}')

    for case in group['cases']:
        column(case['column'])
    results = []
    for case in group['cases']:
        table, names = tables[case['file']]
        name = column(case['column'])
        k = names[name]
        kept = numpy.array(table[:, k])
        table[:, k] = changed(table, k, numpy.array(table[:, names[group['time']]]), case['change'])
        table.flush()
        try:
            results.append((case['title'].replace('{column}', name), bool(case['faulty']), *twin(DEVICE, group['station'], folder)))
        finally:
            table[:, k] = kept
            table.flush()
    return tally('circuit', results)


def devices(out):
    group = SPOILED['devices']
    results = []
    for case in group['cases']:
        d = spoiled_device(case)
        folder = out / SPOILED['spoiled']
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir()
        (folder / 'device.json').write_text(json.dumps(d))
        shutil.copy(out / group['island'], folder)
        refused, why = twin(folder / 'device.json', group['decks'], folder)
        if not refused:
            subprocess.run([sys.executable, str(HERE / 'spice.py'), str(folder)], check=True, capture_output=True)
            refused, why = twin(folder / 'device.json', group['station'], folder)
        results.append((case['title'], bool(case['faulty']), refused, why))
    shutil.rmtree(out / SPOILED['spoiled'])
    return tally('devices', results)


if __name__ == '__main__':
    TWIN = str(pathlib.Path(sys.argv[1]).resolve())
    made = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else 'out').resolve() / SPOILED['firmware']
    FIRMWARE = [str(made)] if made.is_dir() else []
    OUT = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else 'out').resolve()
    sys.exit(1 if dict(schematic=schematic, board=board, circuit=circuit, devices=devices)[sys.argv[2]](OUT) else 0)
