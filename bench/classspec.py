#!/usr/bin/env python3
"""The class specification's scoring for a kept design: the Specification as a gate, then each of the class's figures of
merit, beside PLUGS's reference and beside the best design so far.

    python3 bench/classspec.py [results/bench]          adds `class_spec` and a stamp to each kept score, and prints a table

It simulates nothing. It reads what `keep.py` kept, so a design isn't run through ngspice again. The index against the
reference is the Bench's own score, unchanged. The index against the best so far is new: each figure beside the best that any
ranked design has reached on it, held between 1/3 and 1. A design that is best on every figure has 1, and the bar rises as
better designs come in (design bench v2, 19 December 2026). It is a diagnostic: no grade here is a target, a reward or a
ranking (meta specification, 20 December 2026).

The class's twelve figures of merit come from PLUGS's class specification (draft rev 0, read at the pinned commit through
`bench/spec.py`). A hand-in to the Bench is the power circuit alone, so some of them can't differ between hand-ins: the
control board, the program, the box and the tracker are given. Those are listed, with the reason, and count for nothing.
How a hand-in meets each merit and the draws below are facts in `bench/classspec.json`, which the Rattle port (classspec/)
reads too. Which way each figure is better is a fact of the score, in `engine/engine.json`.

M8, builds that pass, is worked out here: each design's hand-formula checks are run again on draws of its uncertain
figures (the transformer's magnetising inductance, the panel's voltage, the clock, the mains), from the Draw port
(`stages/draw.py`), so the Rattle port draws the same numbers. The ngspice stations are not drawn again, for that would
be hundreds of runs of each. So M8 says how far the stage and the steady ratings hold, and no more.
"""
import json, math, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / 'stages'))
import common, complete, draw, family, score, spec  # noqa: E402
from deck import Circuit, fact, si  # noqa: E402

ROOT = HERE.parent
FACTS = json.loads((HERE / 'classspec.json').read_text())
BETTER = score.BETTER       # which way each figure is better: engine/engine.json's score.better
LOW_LINE = fact('stations', 'stage', 'low_mains')       # the hand formulas' low line: bench/circuit.json


def merit_rows():
    """The class's figures of merit, from PLUGS's class file at the pinned commit, each with how a hand-in meets it:
    (id, name, the figure that grades it or None, how)."""
    out = []
    for row in spec.default().class_document()['merit']:
        mine = FACTS['merits'].get(row['id'])
        if mine is None:
            raise SystemExit(f"the class has a merit {row['id']}, and bench/classspec.json does not say how a hand-in meets it")
        out.append((row['id'], row['name'], mine['figure'], mine['how'].replace('{draws}', str(FACTS['builds']['draws']))))
    return out


SHARED = FACTS['shared_core']

# How far each uncertain figure can sit from what the design says, as one standard deviation, or the range of a uniform draw.
SPREAD = {k: (v['sigma'] if 'sigma' in v else tuple(v['range']), v['why']) for k, v in FACTS['spreads'].items()}


def scale(where, key, times, unit):
    """A figure of a device file times a number, in the form the file has it: an amount, or [amount, mark, source]."""
    said = where[key]
    amount = f'{si(said[0] if isinstance(said, list) else said) * times:.6g} {unit}'
    where[key] = [amount, *said[1:]] if isinstance(said, list) else amount


def builds(design):
    """The share of draws in which the stage still empties in each period and every steady rating holds."""
    try:
        device = family.build(design)
    except family.Wrong:
        return None
    plan = FACTS['builds']
    dice, held = draw.Draw(plan['seed'], plan['salt']), 0
    fill_and_empty, on_most = spec.L(plan['limits']['fill_and_empty']), spec.L(plan['limits']['on'])
    for _ in range(plan['draws']):
        trial = json.loads(json.dumps(device))
        for figure in plan['figures']:
            spread = SPREAD[figure['spread']][0]
            times = dice.uniform(*spread) if isinstance(spread, tuple) else dice.gauss(1, spread)
            # The hand formulas take the low line as the line, so the mains' draw is written so that the low line of it is the line.
            if figure.get('over_low_line'):
                times = times / LOW_LINE
            where = trial
            for step in figure['at'][:-1]:
                where = where[step]
            scale(where, figure['at'][-1], times, figure['unit'])
        circuit = Circuit(trial)
        on, off = score.drained(circuit)
        ok = (on + off) <= fill_and_empty and on <= on_most
        ok = ok and all(value <= limit for _, _, value, limit, _ in complete.ratings(circuit))
        held += ok
    return held / plan['draws']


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
    least, most = FACTS['against_best']['least'], FACTS['against_best']['most']
    ratios = {k: min(most, max(least, (figures[k] / best[k][0]) ** BETTER[k])) for k in weights if k in figures and k in best}
    if set(weights) - set(ratios):
        return ratios, None
    return ratios, math.exp(sum(weights[k] * math.log(ratios[k]) for k in weights))


def judge(folder=ROOT / 'results' / 'bench'):
    # The score's weights, by the file and key that engine/engine.json's score names.
    told = json.loads((ROOT / score.SCORE['weights']).read_text())
    weights, builds_weight = told[score.SCORE['weights_key']], told
    for step in FACTS['builds_weight']:
        builds_weight = builds_weight[step]
    stamp, digits, plan = common.stamp(), FACTS['against_best']['digits'], FACTS['builds']['digits']
    paths = sorted(folder.glob('*.json'))
    kept = {p.stem: json.loads(p.read_text()) for p in paths}
    best = best_so_far(kept)
    class_merits = merit_rows()
    rows = []
    for path in paths:
        result = kept[path.stem]
        share = builds(result['design']) if result.get('built') and result.get('design') else None
        ratios, index_best = against_best(result.get('figures', {}), best, weights) if result.get('ranked') else ({}, None)
        merits = []
        for code, name, key, how in class_merits:
            row = {'id': code, 'name': name, 'how': how}
            if key == FACTS['builds_figure']:
                row |= {'value': None if share is None else round(share * 100, plan['percent']), 'unit': '%', 'weight': builds_weight, 'graded': False}
            elif key:
                value = result.get('figures', {}).get(key)
                row |= {'key': key, 'value': value, 'weight': weights[key], 'graded': True,
                        'vs_reference': result.get('ratios', {}).get(key), 'vs_best': None if key not in ratios else round(ratios[key], digits),
                        'best': None if key not in best else {'value': best[key][0], 'design': best[key][1]}}
            else:
                row |= {'graded': False, 'weight': 0}
            merits.append(row)
        failed = [got['station'] for got in result.get('stations', []) if got.get('verdict') == 'fail']
        result['class_spec'] = {
            'specification': stamp['specification'],
            'gate': {'passed': bool(result.get('ranked')), 'failed': failed, 'missing_musts': result.get('missing_musts', [m['function'] for m in result.get('missing', []) if m.get('must')]),
                     'rule': FACTS['gate_rule']},
            'merits': merits, 'shared_core': SHARED,
            'core': {'parts': len((result.get('design') or {}).get('parts', {})), 'price_usd': result.get('figures', {}).get('price'), 'mass_g': result.get('figures', {}).get('mass'),
                     'least_margin': result.get('least_margin'), 'builds_that_pass': None if share is None else round(share, plan['share'])},
            'index_reference': result.get('index'), 'index_best': None if index_best is None else round(index_best, digits),
            'spreads': {k: v[1] for k, v in SPREAD.items()},
            'note': FACTS['note'],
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
