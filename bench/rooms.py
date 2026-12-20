"""The circuit's rooms for any design of the family: what each part added to the paper inverter does, in ngspice.

    python3 bench/rooms.py DEVICE.json OUT [--only loads,surge,...] [--workers 8]

It writes OUT/rooms.json (every figure) and OUT/findings.json (each verdict, on the part or net that it is about).
"""
import argparse, json, math, pathlib, time
import numpy as np
from deck import Circuit, Run, low, si, write
from judge import class_b, noise, stands, steady
from solve import solve

ROOMS = ('loads', 'surge', 'closing', 'weld', 'sensing', 'unplugged', 'noise')
SAFE_VOLTS = 34.0           # on the blades, and the time to get there
SAFE_TIME = 0.1
DISTORTION = 0.05
SHARES = [0.25, 0.5, 0.75, 1.0]
SURGES = (1, 2, 6)          # kV. 6 kV behind 2 ohm is category B's combination wave


def finding(on, what, value, limit, unit, sense='at most', holds=None):
    if holds is None:
        holds = value <= limit if sense == 'at most' else value >= limit
    return {'on': on if isinstance(on, list) else [on], 'what': what, 'value': round(float(value), 4), 'limit': limit, 'unit': unit, 'sense': sense, 'holds': bool(holds)}


def room(name, says, findings, figures=None):
    return {'room': name, 'verdict': 'pass' if all(f['holds'] for f in findings) else 'fail', 'says': says, 'findings': findings, 'figures': figures or {}}


def stresses(circuit, deck, answer, start=0.0):
    return [finding(f'part:{ref}', f'{what}', value, round(limit, 1), unit) for ref, what, value, limit, unit in stands(circuit, deck, answer, start)]


class Bad(Exception):
    """A run that ngspice couldn't finish. It counts as a fail, with what it said."""


def need(answers, name):
    if isinstance(answers[name], str):
        raise Bad(f'{name}: {answers[name]}')
    return answers[name]


def loads(circuit, out, workers):
    """Power, losses, distortion and stress at four loads, with the order trimmed so that full load is full load."""
    first = Run()
    deck = write(circuit, first, 'full load, before the trim')
    answer = need(solve({'loads-trim': deck.text(5e-8, first.stop)}, out, 1), 'loads-trim')
    rated = si(circuit.device['rating']['power'])
    trim = rated / steady(circuit, deck, answer, first)['sent']
    runs, decks = {}, {}
    for share in SHARES:
        run = Run(share=share, trim=trim)
        runs[share] = (run, write(circuit, run, f'{share:.0%} of full load'))
        decks[f'loads-{share:.2f}'] = runs[share][1].text(5e-8, run.stop)
    answers = solve(decks, out, workers)
    figures, findings = {'trim': round(trim, 4), 'loads': {}}, []
    for share, (run, deck) in runs.items():
        answer = need(answers, f'loads-{share:.2f}')
        got = steady(circuit, deck, answer, run)
        figures['loads'][f'{share:.2f}'] = {
            'sent': round(got['sent'], 2), 'lost': round(got['lost'], 2), 'efficiency': round(got['sent'] / (got['sent'] + got['lost']), 4),
            'distortion': round(got['distortion'], 4), 'losses': {k: round(v, 3) for k, v in sorted(got['losses'].items(), key=lambda x: -x[1]) if v >= 0.005}}
        findings.append(finding('device', f'distortion of the current at {share:.0%} load, as a share of the rated current', got['distortion'] * 100, DISTORTION * 100, '%'))
        if share == 1.0:
            findings += stresses(circuit, deck, answer)
    at = figures['loads']
    # California's weights over the loads that we have: 10 and 20 % count as 25 %, and 30 % as half of each.
    weights = {'0.25': 0.09 + 0.06, '0.50': 0.06 + 0.21, '0.75': 0.53, '1.00': 0.05}
    figures['weighted_efficiency'] = round(sum(weights[k] * at[k]['efficiency'] for k in at) / sum(weights[k] for k in at), 4)
    return room('loads', f'{at["1.00"]["sent"]} W sent and {at["1.00"]["lost"]} W lost at full load; {figures["weighted_efficiency"]:.2%} on the weighted mean', findings, figures)


def surge(circuit, out, workers):
    """The combination wave on the plug, at both peaks of the mains, up to category B's 6 kV and 3 kA."""
    at, decks, runs = 1e-4, {}, {}
    for kv in SURGES:
        for side, angle in (('with', 0.25), ('against', 0.75)):
            for gives in (False, True):
                name = f'surge-{kv}kV-{side}{"-saturated" if gives else ""}'
                run = Run(surge=(kv * 1000, at), angle=angle - at * 60, stop=6e-4, stage='mean', saturated=gives)
                runs[name] = (kv, write(circuit, run, name))
                decks[name] = runs[name][1].text(5e-8, run.stop)
    answers = solve(decks, out, workers)
    worst, figures = {}, {}
    for name, (kv, deck) in runs.items():
        answer = need(answers, name)
        keep = answer.time >= at
        for ref, what, value, limit, unit in stands(circuit, deck, answer, at, surge=True):
            key = (kv, ref, what)
            if key not in worst or value > worst[key][0]:
                worst[key] = (value, limit, unit)
        taken = {}
        for part, what, a, b, value, *more in deck.elements:
            if what == 'R' and circuit.kind(part) in ('varistor', 'tvs') if part in circuit.parts else False:
                amps = answer.v(a, b) / value
                taken[part] = {'amps': round(float(np.max(np.abs(amps[keep])))), 'volts': round(float(np.max(np.abs((answer.v(a, low(circuit.ends(part)[1]).replace('pgnd', '0')))[keep]))))}
        link = float(np.max(answer.v('link', 'hret')[keep]))
        figures[name] = {'link': round(link), 'plug': round(float(np.max(np.abs(answer.v('l', 'n')[keep])))), 'taken': taken}
    findings = [finding(f'part:{ref}', f'{what} in a surge of {kv} kV', value, round(limit, 1), unit)
                for (kv, ref, what), (value, limit, unit) in worst.items() if what == 'voltage' and value > 0.4 * limit]
    top = max((f for f in findings), key=lambda f: f['value'] / f['limit'], default=None)
    return room('surge', f'the hardest hit is {top["on"][0][5:]}, {top["what"]}: {top["value"]:.0f} of {top["limit"]:.0f} V' if top else 'nothing is hit', findings, figures)


def closing(circuit, out, workers):
    """The rush through the contacts when they close, from the mains' zero crossing to its peak."""
    relays = circuit.of('relay')
    if not relays:
        return None
    shut, decks, runs = 1e-3, {}, {}
    for late in (0.0, 0.5, 1.0, 2.0, 3.0, 4.17):
        run = Run(stage='mean', converts=False, start=0.0, angle=(late * 1e-3 - shut) * 60 % 1, stop=12e-3, relays={ref: [(shut, True)] for ref in relays})
        name = f'closing-{late:g}ms'
        runs[name] = (late, write(circuit, run, name))
        decks[name] = runs[name][1].text(1e-7, run.stop)
    answers, figures, findings = solve(decks, out, workers), {}, []
    for name, (late, deck) in runs.items():
        answer = need(answers, name)
        keep = answer.time > shut
        amps = 0.0
        for part, what, a, b, value, *more in deck.elements:
            if part == relays[0] and what == 'R':
                amps = float(np.max(np.abs((answer.v(a, b) / value)[keep])))
        figures[f'{late:g} ms after zero'] = {'amps': round(amps, 1), 'link': round(float(np.max(answer.v('link', 'hret'))), 1)}
    peak = max(f['amps'] for f in figures.values())
    for ref in relays:
        findings.append(finding(f'part:{ref}', 'rush when its contact closes at the mains\' peak', peak, round(circuit.figure(ref, 'inrush', 16 * math.sqrt(2)), 1), 'A'))
    return room('closing', f'{peak:.1f} A when the contacts close at the peak, {figures["0 ms after zero"]["amps"]:.1f} A at the zero crossing', findings, figures)


def weld(circuit, out, workers):
    """With one relay closed and the other open, the link stays empty. If the other has welded, the link fills through the bridge's own diodes."""
    relays = circuit.of('relay')
    if len(relays) < 2:
        return None
    decks, runs = {}, {}
    for name, how in (('sound', None), *((ref, 'welded') for ref in relays)):
        for closes in relays:
            if closes == name:
                continue
            run = Run(stage='mean', converts=False, start=0.0, stop=0.1, relays={ref: ('welded' if ref == name else [(0.001, True)] if ref == closes else [(0, False)]) for ref in relays})
            key = f'weld-{name}-{closes}-closes'
            runs[key] = (name, closes, write(circuit, run, key))
            decks[key] = runs[key][2].text(2e-6, run.stop)
    answers, figures, findings = solve(decks, out, workers), {}, []
    sound, welded = [], []
    for key, (name, closes, deck) in runs.items():
        answer = need(answers, key)
        volts = float(answer.v('link', 'hret')[-1])
        figures[key] = round(volts, 1)
        (sound if name == 'sound' else welded).append(volts)
        if name != 'sound':
            findings.append(finding(f'part:{name}', f'link voltage that tells that it has welded, 0.1 s after {closes} closes', volts, 80.0, 'V', 'at least'))
    findings.append(finding('net:LINK', 'link voltage with one sound contact closed, so that a sound relay isn\'t called welded', max(sound), 40.0, 'V'))
    return room('weld', f'the link stays at {max(sound):.0f} V with sound contacts and reaches {min(welded):.0f} V or more with a welded one', findings, figures)


def sensing(circuit, out, workers):
    """What the chip's pins read of the mains while the relays are open, and it has to decide whether to close them."""
    relays = circuit.of('relay')
    chip = next((ref for ref in circuit.parts if circuit.kind(ref) == 'controller'), None)
    if not relays or not chip:
        return None
    runs = {'open': Run(stage='mean', converts=False, start=0.0, stop=0.05, relays={ref: [(0, False)] for ref in relays}),
            'closed': Run(stage='mean', converts=False, stop=0.05)}
    decks = {name: write(circuit, run, name) for name, run in runs.items()}
    answers = solve({f'sensing-{name}': deck.text(2e-6, 0.05) for name, deck in decks.items()}, out, workers)
    line, neutral = low(circuit.pins(chip)['PA0']), low(circuit.pins(chip)['PA4'])
    figures, reads = {}, {}
    for name in runs:
        answer = need(answers, f'sensing-{name}')
        keep = answer.time > answer.time[-1] - 1 / 60
        a, b = answer.v(line, 'gndm')[keep], answer.v(neutral, 'gndm')[keep]
        # The converter reads nothing below its ground or above its supply.
        reads[name] = float(np.max(np.clip(a, 0, 3.3) - np.clip(b, 0, 3.3)))
        figures[name] = {'line': [round(float(a.min()), 3), round(float(a.max()), 3)], 'neutral': [round(float(b.min()), 3), round(float(b.max()), 3)], 'difference': round(reads[name], 4)}
    share = reads['open'] / reads['closed']
    findings = [finding([f'net:{circuit.pins(chip)["PA0"]}', f'net:{circuit.pins(chip)["PA4"]}'], 'what the chip reads of the mains with the relays open, as a share of what there is', share * 100, 98.0, '%', 'at least')]
    return room('sensing', f'with the relays open the chip reads {share:.0%} of the mains', findings, figures)


def unplugged(circuit, out, workers, seen=0.017):
    """The plug is pulled at full power. The program takes `seen` to notice, then the stage stops and the relays let go."""
    relays, pulled, stop = circuit.of('relay'), 0.0125, 0.16
    release = max([circuit.figure(ref, 'release', 0.006) for ref in relays] or [0.0])
    cases = {'sound': None, **{f'{ref}-welded': ref for ref in relays}}
    decks, runs = {}, {}
    for name, stuck in cases.items():
        for angle in (0.0, 0.5) if relays else (0.0, 0.25, 0.5):
            let = [(0.0, True), (pulled + seen + release, False)]
            run = Run(stage='mean', pulled=pulled, off=pulled + seen, stop=stop, angle=angle, relays={ref: 'welded' if ref == stuck else let for ref in relays})
            key = f'unplugged-{name}-{angle:g}'
            runs[key] = (name, stuck, write(circuit, run, key))
            decks[key] = runs[key][2].text(2e-6, stop)
    answers, figures, worst = solve(decks, out, workers), {}, {}
    for key, (name, stuck, deck) in runs.items():
        answer = need(answers, key)
        volts, after = np.abs(answer.v('l', 'n')), answer.time - pulled
        over = after[(volts > SAFE_VOLTS) & (after > 0)]
        late = float(over.max()) if len(over) else 0.0
        left = float(np.max(volts[after > SAFE_TIME])) if (after > SAFE_TIME).any() else 0.0
        figures[key] = {'peak': round(float(volts[after > 0].max())), 'last_over_34V_ms': round(late * 1e3, 1), 'most_after_100ms': round(left, 1), 'link_peak': round(float(answer.v('link', 'hret')[after > 0].max()))}
        worst[name] = max(worst.get(name, 0.0), left)
    findings = []
    for name, stuck in cases.items():
        on = ['net:L', 'net:N'] + ([f'part:{stuck}'] if stuck else [])
        findings.append(finding(on, f'voltage on the blades 0.1 s after unplugging, {"with " + stuck + " welded" if stuck else "as built"}', worst[name], SAFE_VOLTS, 'V'))
    return room('unplugged', f'the blades have {max(worst.values()):.0f} V or less from 0.1 s on', findings, figures)


def radio(circuit, out, workers, trim=1.0):
    """Noise on both lines as a test house reads it, from 150 kHz to 5 MHz. Above that, the layout decides, and no deck knows it."""
    run = Run(net='lisn', earth=True, stop=1 / 120, trim=trim)
    deck = write(circuit, run, 'radio noise')
    answer = need(solve({'noise': deck.text(4e-8, run.stop)}, out, 1), 'noise')
    figures, findings = {}, []
    for side, net in (('plug_l', 'L'), ('plug_n', 'N')):
        hertz, level = noise(answer, side)
        keep = (hertz >= 150e3) & (hertz <= 5e6)
        over = (level - class_b(hertz))[keep]
        k = int(np.argmax(over))
        figures[net] = {'worst': round(float(over[k]), 1), 'at_kHz': round(float(hertz[keep][k]) / 1e3), 'level': round(float(level[keep][k]), 1),
                        'bands': {f'{int(f / 1e3)} kHz': round(float((level - class_b(hertz))[np.abs(hertz - f) < 15e3].max()), 1) for f in (2e5, 3e5, 4e5, 6e5, 1e6, 1.4e6, 2e6, 3e6, 4e6)}}
        findings.append(finding(f'net:{net}', f'noise over the limit for homes, at {figures[net]["at_kHz"]} kHz', figures[net]['worst'], 0.0, 'dB'))
    worst = max(f['worst'] for f in figures.values())
    return room('noise', f'{abs(worst):.0f} dB {"over" if worst > 0 else "under"} the limit for homes at its worst', findings, figures)


def judge(device, out, only=ROOMS, workers=8, tell=print):
    """Runs the rooms. A room that the design has no part for is said to be not run, with the reason."""
    circuit, rooms, trim = Circuit(device), [], 1.0
    for name, how in (('loads', loads), ('surge', surge), ('closing', closing), ('weld', weld), ('sensing', sensing), ('unplugged', unplugged), ('noise', radio)):
        if name not in only:
            continue
        begun = time.time()
        try:
            got = how(circuit, out, workers, trim) if name == 'noise' else how(circuit, out, workers)
            if got is None:
                got = {'room': name, 'verdict': 'not run', 'says': 'the design has no relay in both lines, so there is nothing to run', 'findings': [], 'figures': {}}
        except Bad as fault:
            got = {'room': name, 'verdict': 'fail', 'says': f'no answer: {fault}', 'findings': [finding('device', 'runs that ended', 0, 1, 'run', 'at least')], 'figures': {}}
        if name == 'loads' and 'trim' in got['figures']:
            trim = got['figures']['trim']
        got['seconds'] = round(time.time() - begun, 1)
        rooms.append(got)
        tell(f'{name:10} {got["verdict"]:8} {got["says"]}  ({got["seconds"]} s)')
        for f in got['findings']:
            if not f['holds']:
                tell(f'    {" ".join(f["on"])}: {f["what"]}: {f["value"]:g} {f["unit"]}, {f["sense"]} {f["limit"]:g}')
    return {'device': device.get('name', ''), 'rooms': rooms}


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('device', type=pathlib.Path)
    ask.add_argument('out', type=pathlib.Path)
    ask.add_argument('--only', default=','.join(ROOMS))
    ask.add_argument('--workers', type=int, default=8)
    said = ask.parse_args()
    found = judge(json.loads(said.device.read_text()), said.out, said.only.split(','), said.workers)
    said.out.mkdir(parents=True, exist_ok=True)
    (said.out / 'rooms.json').write_text(json.dumps(found, indent=1) + '\n')
    for raw in said.out.glob('*.raw'):
        raw.unlink()


if __name__ == '__main__':
    main()
