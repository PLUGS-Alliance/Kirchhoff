#!/usr/bin/env python3
"""The class specification's scoring for a kept design: the Specification as a gate, then each of the class's figures of
merit, beside PLUGS's reference and beside the best design so far.

    python3 bench/classspec.py [results/bench]          adds `class_spec` and a stamp to each kept score, and prints a table

It simulates nothing. It reads what `keep.py` kept, so a design isn't run through ngspice again. The index against the
reference is the Bench's own score, unchanged. The index against the best so far is new: each figure beside the best that any
ranked design has reached on it, held between 1/3 and 1. A design that is best on every figure has 1, and the bar rises as
better designs come in (design bench v2, 19 December 2026). It is a diagnostic: no grade here is a target, a reward or a
ranking (meta specification, 20 December 2026).

The class's twelve figures of merit come from PLUGS's class specification (draft rev 0, `requirements/specification.json`).
A hand-in to the Bench is the power circuit alone, so some of them can't differ between hand-ins: the control board, the
program, the box and the tracker are given. Those are listed, with the reason, and count for nothing.

M8, builds that pass, is worked out here: each design's hand-formula checks are run again on 500 draws of its uncertain
figures (the transformer's magnetising inductance, the panel's voltage, the clock, the mains). The ngspice stations are not
drawn again, for that would be 500 runs of each. So M8 says how far the stage and the steady ratings hold, and no more.
"""
import json, math, pathlib, random, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / 'stages'))
import common, complete, family, score  # noqa: E402
from deck import Circuit, si  # noqa: E402

ROOT = HERE.parent
BETTER = {'loss': -1, 'margin': 1, 'heat': 1, 'price': -1, 'mass': -1}

# The class's figures of merit (PLUGS class specification, micro-inverter, draft rev 0), and how a hand-in meets each.
MERITS = [
    ('M1', 'Weighted efficiency', 'loss', 'graded: 1 less the energy lost on the weighted mean of the loads'),
    ('M2', 'Night draw', None, 'not graded: the control board, the relays and the supply that run at night are given, the same for every hand-in'),
    ('M3', 'Energy from a standard year', None, 'not graded apart from M1: the tracker and the program are given, so a year\'s energy follows the weighted efficiency'),
    ('M4', 'Hot-day output', 'heat', 'graded: the least room under a part\'s greatest temperature at 50 degC and full load, estimated'),
    ('M5', 'Energy kept in part shade', None, 'not graded: the tracker is given'),
    ('M6', 'Nuisance trips', None, 'not graded: the program is given. The trip station counts them for the whole device'),
    ('M7', 'Margin on the hard limits', 'margin', 'graded: the least room under any hard limit, as a share of it'),
    ('M8', 'Builds that pass', 'builds', 'shown, weight 0 until PLUGS sets one: the share of 500 draws of the uncertain figures in which the hand-formula checks hold'),
    ('M9', 'Price for each watt', 'price', 'graded: the parts at 1,000 pieces, mostly estimated'),
    ('M10', 'Mass and volume', 'mass', 'graded: the mass of the parts, mostly estimated. No volume, for a hand-in has no board'),
    ('M11', 'Warranty', None, 'not graded: a maker declares it'),
    ('M12', 'Swap and recover', None, 'not graded per hand-in: the box is given. Stage 5 of the Bench scores it for the whole device'),
]
SHARED = ('the shared core of design bench v2: margins, losses, cost and size, and how robust a design is')

# How far each uncertain figure can sit from what the design says, as one standard deviation. E: typical makers' spreads.
SPREAD = {'magnetising': (0.05, 'E: a gapped ferrite core is usually held to +-10 % of its inductance'),
          'panel': (0.04, 'E: the panel\'s best voltage moves about 0.35 % for each degree, and a day spans some 25 degrees'),
          'clock': (0.01, 'E: an oscillator inside a chip is held to about +-1 %'),
          'mains': ((0.90, 1.058), 'K: CSA C235 and ANSI C84.1 range A runs from 0.95 to 1.05 of 120 V at the service, and B from 0.917 to 1.058; 0.90 is the twin\'s own low line')}


def scale(where, key, times, unit):
    """A figure of a device file times a number, in the form the file has it: an amount, or [amount, mark, source]."""
    said = where[key]
    amount = f'{si(said[0] if isinstance(said, list) else said) * times:.6g} {unit}'
    where[key] = [amount, *said[1:]] if isinstance(said, list) else amount


def builds(design, draws=500, seed=7):
    """The share of draws in which the stage still empties in each period and every steady rating holds."""
    try:
        device = family.build(design)
    except family.Wrong:
        return None
    dice, held = random.Random(seed), 0
    for _ in range(draws):
        trial = json.loads(json.dumps(device))
        stage, panel = trial['stage'], trial['panel']
        scale(stage, 'magnetising', dice.gauss(1, SPREAD['magnetising'][0]), 'H')
        scale(panel, 'best_voltage', dice.gauss(1, SPREAD['panel'][0]), 'V')
        scale(stage, 'switching', dice.gauss(1, SPREAD['clock'][0]), 'Hz')
        # The hand formulas take 90 % of the rated voltage as the low line, so the draw is written so that 90 % of it is the line.
        scale(trial['rating'], 'voltage', dice.uniform(*SPREAD['mains'][0]) / 0.9, 'V')
        circuit = Circuit(trial)
        on, off = score.drained(circuit)
        ok = (on + off) <= 0.98 and on <= 0.60
        ok = ok and all(value <= limit for _, _, value, limit, _ in complete.ratings(circuit))
        held += ok
    return held / draws


def best_so_far(kept):
    """For each figure, the best value that any ranked design has reached, and which design."""
    best = {}
    for name, result in kept.items():
        if not result.get('ranked'):
            continue
        for key, sense in BETTER.items():
            value = result['figures'].get(key)
            if value is None:
                continue
            if key not in best or (value - best[key][0]) * sense > 0:
                best[key] = (value, name)
    return best


def against_best(figures, best, weights):
    ratios = {k: min(1.0, max(1 / 3, (figures[k] / best[k][0]) ** BETTER[k])) for k in weights if k in figures and k in best}
    if set(weights) - set(ratios):
        return ratios, None
    return ratios, math.exp(sum(weights[k] * math.log(ratios[k]) for k in weights))


def judge(folder=ROOT / 'results' / 'bench'):
    weights = json.loads((ROOT / 'bench' / 'weights.json').read_text())['index']
    stamp = common.stamp()
    paths = sorted(folder.glob('*.json'))
    kept = {p.stem: json.loads(p.read_text()) for p in paths}
    best = best_so_far(kept)
    base = kept.get('reference', {}).get('figures', {})
    rows = []
    for path in paths:
        result = kept[path.stem]
        share = builds(result['design']) if result.get('built') and result.get('design') else None
        ratios, index_best = against_best(result.get('figures', {}), best, weights) if result.get('ranked') else ({}, None)
        merits = []
        for code, name, key, how in MERITS:
            row = {'id': code, 'name': name, 'how': how}
            if key == 'builds':
                row |= {'value': None if share is None else round(share * 100, 1), 'unit': '%', 'weight': 0, 'graded': False}
            elif key:
                value = result.get('figures', {}).get(key)
                row |= {'key': key, 'value': value, 'weight': weights[key], 'graded': True,
                        'vs_reference': result.get('ratios', {}).get(key), 'vs_best': None if key not in ratios else round(ratios[key], 4),
                        'best': None if key not in best else {'value': best[key][0], 'design': best[key][1]}}
            else:
                row |= {'graded': False, 'weight': 0}
            merits.append(row)
        failed = [got['room'] for got in result.get('rooms', []) if got.get('verdict') == 'fail']
        result['class_spec'] = {
            'specification': stamp['specification'],
            'gate': {'passed': bool(result.get('ranked')), 'failed': failed, 'missing_musts': result.get('missing_musts', [m['function'] for m in result.get('missing', []) if m.get('must')]),
                     'rule': 'any hard limit broken, or a part missing that the device cannot be safe without, gives 0 and no rank'},
            'merits': merits, 'shared_core': SHARED,
            'core': {'parts': len((result.get('design') or {}).get('parts', {})), 'price_usd': result.get('figures', {}).get('price'), 'mass_g': result.get('figures', {}).get('mass'),
                     'least_margin': result.get('least_margin'), 'builds_that_pass': None if share is None else round(share, 4)},
            'index_reference': result.get('index'), 'index_best': None if index_best is None else round(index_best, 4),
            'spreads': {k: v[1] for k, v in SPREAD.items()},
            'note': 'A diagnostic. No grade here is a target, a reward or a ranking for the first three passes of the loop.',
        }
        result['specification'], result['stamp'] = stamp['specification'], stamp
        path.write_text(json.dumps(result, indent=1) + '\n')
        rows.append((path.stem, result.get('score'), result.get('index'), index_best, share))
    return rows, stamp


def main():
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'results' / 'bench'
    rows, stamp = judge(folder)
    print(f"graded against: {stamp['specification']}\nstamp {stamp['id']}: tests {stamp['tests']}, bench {stamp['bench']}, pool {stamp['pool']}, weights {stamp['weights']}\n")
    print(f"{'design':22} {'score':>6} {'vs ref':>7} {'vs best':>8} {'M8 builds':>10}")
    for name, sc, ref, best, share in rows:
        f = lambda x, n=3: '' if x is None else f'{x:.{n}f}'
        print(f"{name:22} {f(sc):>6} {f(ref):>7} {f(best):>8} {'' if share is None else f'{share:.1%}':>10}")


if __name__ == '__main__':
    main()
