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
"""
import copy, json, pathlib, shutil, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'bench'))
import spec

# The design with the specification's rules beside it: the twin reads its limits from the file it is given.
DEVICE = spec.composed_path(HERE.parent / 'devices' / 'micro-inverter.json')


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


def part(name, **pins):
    def change(d):
        d['parts'][name]['pins'].update(pins)
    return change


def value(name, ohms):
    def change(d):
        d['parts'][name].update(ohms=ohms, value=ohms)
    return change


def extra(name, type_, pins, **more):
    def change(d):
        d['parts'][name] = dict(type=type_, pins=pins, **more)
    return change


def kind(name, type_):
    def change(d):
        d['parts'][name]['type'] = type_
    return change


def pin_limit(type_, number, low, high):
    def change(d):
        for pin in d['types'][type_]['pins']:
            if pin['pin'] == number:
                pin.update({key: limit for key, limit in (('min', low), ('max', high)) if limit})
    return change


def schematic(out):
    cases = [
        ('a divider ten times too high for the controller', 1, value('R29', '80.6 kohm')),
        ('a driver with no supply on one side', 1, part('U1', VDDA=None)),
        ('a driver that stands on the wrong half of the bridge', 1, part('U4', VSSA='KB')),
        ('a resistor across the insulation', 1, extra('R99', 'chip-1206', {'1': 'GNDP', '2': 'GNDM'}, value='1 Mohm', ohms='1 Mohm', tolerance='1 %')),
        ('two outputs of the controller on one net', 1, part('U6', PA9='IN1')),
        ('an input that nothing sets', 1, part('U6', PA11=None)),
        ('a 50 V capacitor across the mains', 1, kind('C24', 'mlcc-50V')),
        ('a gate on the panel side driven from the mains side', 1, part('R3', **{'1': 'OAL'})),
        ('the 100 V regulator fed from the mains side', 1, part('U2', IN='LINK', EN='LINK')),
        ('a 100 V switch where 180 V comes', 1, pin_limit('fet-200', '2', None, '100 V')),
        ('the regulator set to 1.3 V more than its feedback takes', 1, value('R7', '10 kohm')),
        ('an output diode of 600 V', 1, pin_limit('diode-sic', '2', '-600 V', None)),
        ('the output diode the wrong way round', 1, part('D3', K='SA1', A='LINK')),
        ('the controller on the 12 V supply', 1, part('U6', VDD='M12', VDDA='M12')),
        ('a brighter or dimmer light', 0, value('R40', '2.2 kohm')),
        ('a weaker pull at a gate', 0, value('R5', '22 kohm')),
        ('one more capacitor on the supply', 0, extra('C99', 'mlcc-50V', {'1': 'M33', '2': 'GNDM'}, value='100 nF')),
        ('a divider that is true to 0.1 %', 0, lambda d: d['parts']['R29'].update(tolerance='0.1 %')),
        ('a diode of 900 V', 0, pin_limit('diode-sic', '2', '-900 V', None)),
        ('the parts in another order', 0, lambda d: d.update(parts=dict(reversed(list(d['parts'].items()))))),
    ]
    results = []
    for title, bad, change in cases:
        d = json.loads(DEVICE.read_text())
        change(d)
        folder = out / 'spoiled'
        folder.mkdir(exist_ok=True)
        (folder / 'device.json').write_text(json.dumps(d))
        results.append((title, bool(bad), *twin(folder / 'device.json', 'schematic', folder)))
    shutil.rmtree(out / 'spoiled')
    return tally('schematic', results)


def board(out):
    edits = [json.loads(line) for line in (out / 'board.jsonl').read_text().splitlines()]
    copper = [k for k, e in enumerate(edits) if e['tool'] in ('add_plate', 'add_track', 'add_via')]
    tracks = [k for k in copper if edits[k]['tool'] == 'add_track']
    of = lambda net, tool='add_track': [k for k in copper if edits[k]['tool'] == tool and edits[k]['args']['net'] == net]
    place = lambda name: next(k for k, e in enumerate(edits) if e['tool'] == 'place_part' and e['args']['part'] == name)
    long = lambda k: abs(edits[k]['args']['x1'] - edits[k]['args']['x0']) + abs(edits[k]['args']['y1'] - edits[k]['args']['y0'])
    add = lambda tool, **args: lambda e: e.append(dict(tool=tool, args=args))

    def drop(k):
        return lambda e: e.pop(k)

    def alter(k, **by):
        def change(e):
            for key, more in by.items():
                e[k]['args'][key] = round(e[k]['args'][key] + more, 6)
        return change

    def halve(k):
        def change(e):
            a = e[k]['args']
            low, high = min(('x0', 'x1'), ('y0', 'y1'), key=lambda pair: a[pair[1]] - a[pair[0]])
            a[high] = round((a[low] + a[high]) / 2, 6)
        return change

    def split(k):
        def change(e):
            a = e[k]['args']
            mx, my = round((a['x0'] + a['x1']) / 2, 1), round((a['y0'] + a['y1']) / 2, 1)
            one, two = dict(a, x1=mx, y1=my), dict(a, x0=mx, y0=my)
            e[k]['args'] = one
            e.append(dict(tool='add_track', args=two))
            # A square where they meet, as the router puts one at each end.
            w = a['width'] / 2
            e.append(dict(tool='add_plate', args=dict(net=a['net'], side=a['side'], x0=round(mx - w, 6), x1=round(mx + w, 6), y0=round(my - w, 6), y1=round(my + w, 6))))
        return change

    straight = [k for k in tracks if edits[k]['args']['width'] == 0.25 and long(k) > 8
                and (edits[k]['args']['x0'] == edits[k]['args']['x1'] or edits[k]['args']['y0'] == edits[k]['args']['y1'])]
    vl = of('VL')[0]
    at = edits[place('D3')]['args']
    low = edits[max(of('GNDP'), key=long)]['args']
    cases = [
        ('a track left out', 1, drop(max(straight, key=long))),
        ('a short track of a divider left out', 1, drop(vl)),
        ('a track that stops 2 mm early', 1, alter(straight[0], **({'x1': 2 if edits[straight[0]]['args']['x1'] < edits[straight[0]]['args']['x0'] else -2} if edits[straight[0]]['args']['y0'] == edits[straight[0]]['args']['y1'] else {'y1': 2 if edits[straight[0]]['args']['y1'] < edits[straight[0]]['args']['y0'] else -2}))),
        ('a part moved by 1 mm', 1, alter(place('R29'), x=1)),
        ('a part not placed', 1, drop(place('C38'))),
        ('the mains on half the copper', 1, halve(max(of('LF', 'add_plate'), key=long))),
        ('a via in the copper that carries the link', 1, add('add_via', net='LINK', x=at['x'], y=at['y'] + 1, size=0.6, drill=0.3)),
        ('the panel side 4 mm from the mains, on the back', 1, add('add_track', net='GNDP', side='back', width=0.25, x0=low['x0'], y0=low['y0'], x1=at['x'], y1=low['y0'])),
        ('a short between two nets', 1, add('add_plate', net='M33', side='front', x0=at['x'] - 1, x1=at['x'] + 1, y0=at['y'] - 1, y1=at['y'] + 1)),
        ('copper at the very edge', 1, add('add_plate', net='PGND', side='back', x0=0.3, x1=2, y0=50, y1=52)),
        ('a loose piece of copper', 1, add('add_plate', net='PGND', side='back', x0=3, x1=4, y0=105, y1=106)),
        ('two parts in one place', 1, lambda e: e[place('R40')]['args'].update(x=edits[place('R41')]['args']['x'], y=edits[place('R41')]['args']['y'])),
        ('the same track twice', 0, lambda e: e.append(copy.deepcopy(e[straight[0]]))),
        ('a track in two halves', 0, split(max(straight, key=long))),
        ('a plate inside another', 0, lambda e: e.append(dict(tool='add_plate', args=dict(net='LINK', side='front', x0=at['x'] - 2, x1=at['x'] + 2, y0=at['y'] + 0.5, y1=at['y'] + 4.5)))),
        ('the copper in another order', 0, lambda e: e.__setitem__(slice(copper[0], copper[-1] + 1), list(reversed(e[copper[0]:copper[-1] + 1])))),
        ('the last copper for the heat left out', 0, lambda e: e.pop()),
        ('one part turned into itself, with the same place', 0, lambda e: e.append(copy.deepcopy(e[place('R29')]))),
    ]
    results = []
    for title, bad, change in cases:
        e = copy.deepcopy(edits)
        change(e)
        folder = out / 'spoiled'
        folder.mkdir(exist_ok=True)
        (folder / 'board.jsonl').write_text(''.join(json.dumps(x) + '\n' for x in e))
        results.append((title, bool(bad), *twin(DEVICE, 'board-judge', folder)))
    shutil.rmtree(out / 'spoiled')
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
    folder = out / 'circuit'
    hard, h = raw(folder / 'hard.raw')
    isle, i = raw(folder / 'island.raw')
    rng = numpy.random.default_rng(7)
    opened = float(next(line.split()[5] for line in (folder / 'island.cir').read_text().splitlines() if line.startswith('Vopen')))

    def scaled(by):
        return lambda t, k, time: t[:, k] * by

    def shifted(rows):
        return lambda t, k, time: numpy.roll(t[:, k], rows)

    amps = [n for n in h if n.startswith('i(') or '#branch' in n]
    volts = [n for n in h if n.startswith('v(')]
    big = max(amps, key=lambda n: float(numpy.abs(hard[::97, h[n]]).max()))
    cases = [
        (f'{big} 3 % too large', 1, hard, h, big, scaled(1.03)),
        (f'{big} the other way round', 1, hard, h, big, scaled(-1)),
        ('the link 20 V too high', 1, hard, h, 'v(link)', lambda t, k, time: t[:, k] + 20),
        ('the voltage of a switch 200 rows late', 1, hard, h, 'v(sw1)', shifted(200)),
        ('one current zero for a hundredth of the run', 1, hard, h, big, lambda t, k, time: numpy.where(numpy.arange(len(t)) % 100 < 1, 0, t[:, k])),
        ('not a number in one place', 1, hard, h, 'v(link)', lambda t, k, time: numpy.where(numpy.arange(len(t)) == len(t) // 2, numpy.nan, t[:, k])),
        ('the fuse carries nothing from 50 ms after the switch opened', 1, isle, i, 'i(@rf1[i])', lambda t, k, time: numpy.where(time > opened + 0.05, 0, t[:, k])),
        ('the line voltage 8 % too high', 1, isle, i, 'v(l)', scaled(1.08)),
        ('nothing changed', 0, hard, h, big, scaled(1)),
        ('a current with noise of a millionth', 0, hard, h, big, lambda t, k, time: t[:, k] * (1 + 1e-6 * rng.standard_normal(len(t)))),
        ('the link with noise of a microvolt', 0, hard, h, 'v(link)', lambda t, k, time: t[:, k] + 1e-6 * rng.standard_normal(len(t))),
        ('the fuse current with noise of a millionth', 0, isle, i, 'i(@rf1[i])', lambda t, k, time: t[:, k] * (1 + 1e-6 * rng.standard_normal(len(t)))),
    ]
    results = []
    for title, bad, table, names, name, change in cases:
        k = names[name]
        kept = numpy.array(table[:, k])
        table[:, k] = change(table, k, numpy.array(table[:, names['time']]))
        table.flush()
        try:
            results.append((title, bool(bad), *twin(DEVICE, 'circuit-short', folder)))
        finally:
            table[:, k] = kept
            table.flush()
    return tally('circuit', results)


def devices(out):
    cases = [
        # The station passed this one until it also ran diodes that give nothing back: a slow diode empties the clamp.
        ('a clamp resistor ten times too large', 1, lambda d: [value(r, '39 kohm')(d) for r in ('R1', 'R2')]),
        ('a transformer wound so that three times as much leaks', 1, lambda d: d['stage'].update(leak=['5 %', '?', 'design'])),
        ('a shunt of ten times the resistance', 1, value('R22', '200 mohm')),
        ('an output diode of 400 V', 1, lambda d: d['types']['diode-sic']['model'].update(most_volts=['400 V', 'K', 'design'])),
        ('the output diode the wrong way round, which the schematic check misses', 1, part('D3', K='SA1', A='LINK')),
        ('a core of half the section', 1, lambda d: [d['types'][t]['model'].update(area=['63.7 mm2', 'K', 'design']) for t in ('flyback', 'flyback-sense')]),
        ('a clamp resistor a tenth smaller', 0, lambda d: [value(r, '3.6 kohm')(d) for r in ('R1', 'R2')]),
        # We first took this for a fault. For the same power, less inductance means less flux, and no limit is broken.
        ('a transformer of a fifth less inductance', 0, lambda d: d['stage'].update(magnetising=['4.3 uH', 'E', 'design'])),
        ('a transformer that leaks a little less', 0, lambda d: d['stage'].update(leak=['1.3 %', '?', 'design'])),
        ('an output diode of 900 V', 0, lambda d: d['types']['diode-sic']['model'].update(most_volts=['900 V', 'K', 'design'])),
    ]
    results = []
    for k, (title, bad, change) in enumerate(cases):
        d = json.loads(DEVICE.read_text())
        change(d)
        folder = out / 'spoiled'
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir()
        (folder / 'device.json').write_text(json.dumps(d))
        shutil.copy(out / 'worst-island.json', folder)
        refused, why = twin(folder / 'device.json', 'circuit-decks-short', folder)
        if not refused:
            subprocess.run([sys.executable, str(HERE / 'spice.py'), str(folder)], check=True, capture_output=True)
            refused, why = twin(folder / 'device.json', 'circuit-short', folder)
        results.append((title, bool(bad), refused, why))
    shutil.rmtree(out / 'spoiled')
    return tally('devices', results)


if __name__ == '__main__':
    TWIN = str(pathlib.Path(sys.argv[1]).resolve())
    made = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else 'out').resolve() / 'firmware'
    FIRMWARE = [str(made)] if made.is_dir() else []
    OUT = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else 'out').resolve()
    sys.exit(1 if dict(schematic=schematic, board=board, circuit=circuit, devices=devices)[sys.argv[2]](OUT) else 0)
