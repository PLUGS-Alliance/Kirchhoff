"""Reads figures out of what ngspice answered: power, losses, distortion, what each part has to stand, and radio noise."""
import math
import numpy as np
from deck import RIG, ROLES, amount, fact, si, low


def losses(deck, answer, start=0.0):
    """Watts that each part turns into heat, on average from `start` on."""
    total = {}
    for part, what, a, b, value, *more in deck.elements:
        if part in RIG:
            continue
        if what == 'R':
            drop = answer.v(a, b)
            watts = drop * drop / value
        elif what == 'D':
            watts = answer.v(more[0], b) * answer.v(a, more[0]) / value
        elif what == 'S':
            watts = answer.v(more[0], b) * answer.v(a, more[0]) / value
        elif what == 'V':
            knee, over, ohms = value, more[0], more[1]
            watts = answer.v(a, b) * answer.v(over, a) / max(ohms, amount('defaults', 'clamp', 'least_series'))
        else:
            continue
        total[part] = total.get(part, 0.0) + answer.mean(watts, start)
    return total


def unmodelled(circuit, answer, start=0.0):
    """What the deck's parts don't show: the core's loss, by Steinmetz, and the switch's while its current falls."""
    device, stage, total = circuit.device, circuit.device['stage'], {}
    period = 1 / si(stage['switching'])
    t = answer.time
    for ref in circuit.of('transformer'):
        coil = f'i(l{low(ref)}m)'
        if coil not in answer.names:
            continue
        lm, turns, area = si(stage['magnetising']), si(stage['primary']), circuit.figure(ref, 'area')
        # The switch on the primary's switched end: the drain of a fet-low, as bench/kinds.json names its ends.
        switched = circuit.joins(ref)[0][1]
        fet = next((f for f in circuit.of('fet-low') if circuit.ends(f)[0] == switched), None)
        edges = np.arange(max(start, t[0]), t[-1] - period, period)
        cut = np.searchsorted(t, edges)
        peak = np.maximum.reduceat(answer.i(f'l{low(ref)}m'), cut)
        ground = low(ROLES['panel_return'])
        source = '0' if f'v({ground})' not in answer.names else ground
        high = np.maximum.reduceat(answer.v(low(switched), source), cut)
        # The flux swings from 0 to its peak, so its amplitude is half of that.
        flux = lm * np.maximum(peak, 0) / (turns * area) / 2
        steep = circuit.figure(ref, 'steep', amount('defaults', 'transformer', 'steep'))
        total[ref] = float(np.mean(circuit.figure(ref, 'core_loss') * (flux / amount('defaults', 'transformer', 'reference_flux')) ** steep))
        if fet:
            total[fet] = float(np.mean(0.5 * high * np.maximum(peak, 0) * circuit.figure(fet, 'fall', amount('defaults', 'fet-low', 'fall')))) / period
    return total


def through(deck, answer, part):
    """The current through a part that has a resistance in its way."""
    for name, what, a, b, value, *more in deck.elements:
        if name == part and what == 'R':
            return answer.v(a, b) / value
    raise KeyError(part)


def fourier(answer, values, hertz, orders, half=True):
    """The size of each harmonic of the mains in a curve of half a cycle, whose other half is its mirror."""
    t = np.linspace(answer.time[0], answer.time[-1], fact('judge', 'points'))[:-1]
    y = np.interp(t, answer.time, values)
    if half:
        y = np.concatenate([y, -y])
    spectrum = np.fft.rfft(y) / len(y) * 2
    return [abs(spectrum[k]) for k in orders], math.sqrt(np.mean(y * y))


def steady(circuit, deck, answer, run, start=0.0):
    """Power in and out, distortion, and losses over half a cycle of the mains."""
    current = answer.i('lplug_l') if run.net == 'lisn' else answer.i('lmains')
    live, neutral = circuit.blades()
    out = -answer.v(low(live), low(neutral)) * current
    sent = answer.mean(out, start)
    found = losses(deck, answer, start)
    for ref, watts in unmodelled(circuit, answer, start).items():
        found[ref] = found.get(ref, 0.0) + watts
    rated = si(circuit.device['rating']['power']) / si(circuit.device['rating']['voltage'])
    (first, *more), rms = fourier(answer, -current, run.hertz, fact('judge', 'orders'))
    rest = math.sqrt(max(0.0, rms * rms - first * first / 2))
    return {'sent': sent, 'losses': found, 'lost': sum(found.values()), 'distortion': rest / rated, 'rms': rms,
            'harmonics': math.sqrt(sum(x * x / 2 for x in more)) / rated}


# What a safety capacitor is tested with for an impulse, by its class (IEC 60384-14), and what a capacitor stands by its
# type where its sheet says nothing: bench/circuit.json.
IMPULSE = fact('defaults', 'ratings', 'impulse')
VOLTS = fact('defaults', 'ratings', 'volts')


def stands(circuit, deck, answer, start=0.0, surge=False):
    """What each part has to stand, beside what it may: (part, what, seen, most, unit). In a surge a safety capacitor has its impulse rating."""
    rows, keep = [], answer.time >= start
    most = lambda values: float(np.max(np.abs(values[keep])))
    ground = low(ROLES['panel_return'])
    node = {ROLES['panel_return']: '0' if f'v({ground})' not in answer.names else ground}
    at = lambda net: node.get(net, low(net))
    have = lambda net: at(net) == '0' or f'v({at(net)})' in answer.names
    for ref in circuit.parts:
        kind = circuit.kind(ref)
        if kind in ('fet-low', 'fet-high', 'diode', 'cap', 'tvs'):
            a, b = circuit.ends(ref)
            if a not in circuit.power or b not in circuit.power or not have(a) or not have(b):
                continue
            limit = circuit.figure(ref, 'most_dc', 0) or circuit.figure(ref, 'most_volts', 0)
            if circuit.parts[ref].get('plain') in fact('defaults', 'ratings', 'own_volts'):
                limit = circuit.figure(ref, 'volts')
            if kind == 'cap' and not limit:
                limit = VOLTS.get(circuit.parts[ref]['type'], 0)
            if surge and kind == 'cap':
                own = circuit.types[circuit.parts[ref]['type']].get('kind')
                limit = IMPULSE.get(circuit.parts[ref]['type'], IMPULSE.get(own, limit))
            if limit and kind != 'tvs':
                rows.append((ref, 'voltage', most(answer.v(at(a), at(b))), limit, 'V'))
        if kind == 'transformer' and f'i(l{low(ref)}m)' in answer.names:
            lm = si(circuit.device['stage']['magnetising'])
            turns = si(circuit.device['stage']['primary'])
            flux = most(answer.i(f'l{low(ref)}m')) * lm / turns / circuit.figure(ref, 'area')
            rows.append((ref, 'flux', flux * 1000, circuit.figure(ref, 'most_flux') * 1000, 'mT'))
        if kind == 'coil' and f'i(l{low(ref)})' in answer.names:
            rows.append((ref, 'peak current', most(answer.i(f'l{low(ref)}')), circuit.figure(ref, 'most_peak'), 'A'))
    return rows


def noise(answer, side):
    """What a radio-noise test reads on one line: microvolts in dB over frequency, with a window of 9 kHz, at its worst moment.

    A peak reading is never under the quasi-peak reading that the rule means, so a pass here is a pass there.
    """
    t = answer.time
    receiver = fact('judge', 'noise')
    step = receiver['step']
    grid = np.arange(t[0], t[-1], step)
    volts = np.interp(grid, t, answer.v(f'{side}_50', 'earth'))
    size = int(round(1.0 / receiver['bandwidth'] * 2 / step))
    window = np.exp(-0.5 * ((np.arange(size) - size / 2) / (size / receiver['spread'])) ** 2)
    gain = window.sum()
    worst = None
    for start in range(0, len(volts) - size, size // 2):
        piece = np.abs(np.fft.rfft(volts[start:start + size] * window)) * 2 / gain / math.sqrt(2)
        worst = piece if worst is None else np.maximum(worst, piece)
    hertz = np.fft.rfftfreq(size, step)
    return hertz, 20 * np.log10(np.maximum(worst, receiver['floor']) / 1e-6)


def class_b(hertz):
    """The quasi-peak limit at the mains for homes, in dB over a microvolt, from the specification's table `noise_line`:
    each pair of points a straight line over the log of the frequency, a repeated frequency a step. Below the first
    segment its line goes on."""
    from spec import T
    points = T('noise_line')
    hertz = np.asarray(hertz, float)
    out = np.full(hertz.shape, float(points[-1][1]))
    segments = [(a, b) for a, b in zip(points, points[1:]) if b[0] > a[0]]
    for n, ((f0, v0), (f1, v1)) in enumerate(segments):
        inside = (hertz < f1) if n == 0 else (hertz >= f0) & (hertz < f1)
        slope = (v1 - v0) / math.log10(f1 / f0)
        out = np.where(inside, v0 + slope * np.log10(np.maximum(hertz, 1) / f0), out)
    return out
