"""Kept only because stages/s04_test.py imports it, for bench/stations_table.py: `device()` and `number()` as it
loads. It goes with the grading group (BENCH-IN-RATTLE.md). Stages 2 to 5 run in Rattle since 21 December 2026, with
what they share in lifecycle/src/device.rs, and a model is asked a stage's task with
`bazel run //place:stages -- --root "$PWD" --only N --ask MODEL`.

What stages 2 to 5 shared: they follow one device from its parts to its teardown.

Stage 2 buys the parts, stage 3 puts them together, stage 4 tests the units and stage 5 takes them apart. Each reads the
same device file, the same catalogue and the same materials, through this module, so that a figure has one source.

Every figure here is three things: an amount, a mark and a source. K is read in a maker's document, E is worked out from
one, and ? is a guess. A spread for a prediction follows the mark: K 3 %, E 10 % and ? 25 % for one standard deviation of
a log-normal draw, so that two of them come near the errors that the materials file adds (3, 20 and 50 %).
"""
import json, math, os, pathlib, re, subprocess, sys, tempfile, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
SPREAD = {'K': 0.03, 'E': 0.10, '?': 0.25}


def load(path):
    return json.loads((ROOT / path).read_text())


def device():
    return load('devices/micro-inverter.json')


def catalogue():
    return load('bench/catalogue/parts.json')['parts']


def materials(name='materials'):
    return load(f'results/micro-inverter/{name}.json')


def findings():
    """The twin's findings, by station (the key 'station' in findings.json) and by the start of what each says."""
    return {station['station']: station for station in load('results/micro-inverter/findings.json')['stations']}


def finding(stations, station, what):
    hits = [f for f in stations[station]['findings'] if f['what'].startswith(what)]
    if not hits:
        raise SystemExit(f'the twin has no figure in {station} that starts with: {what}')
    return hits[0]


def heat_rows():
    """Each part's temperature from the heat station, and its ceiling, read from the verdicts of the full run."""
    rows, inside = {}, False
    for line in (ROOT / 'results/micro-inverter/verdicts.txt').read_text().splitlines():
        if line.startswith('== '):
            inside = line.strip() == '== heat'
            continue
        m = inside and re.match(r'\s+(\w+)\s+[\d.]+ W\s+([\d.]+) degC inside, and ([\d.]+) at most', line)
        if m:
            rows[m.group(1)] = (float(m.group(2)), float(m.group(3)))
    if not rows:
        raise SystemExit('the heat station left no temperatures in results/micro-inverter/verdicts.txt')
    return rows


UNITS = {'': 1.0, 'mm': 1e-3, 'um': 1e-6, 'm': 1.0, 'g': 1e-3, 'mg': 1e-6, 'kg': 1.0, 'A': 1.0, 'mA': 1e-3, 'V': 1.0, 'kV': 1e3,
         'ohm': 1.0, 'mohm': 1e-3, 'kohm': 1e3, 'uF': 1e-6, 'nF': 1e-9, 'pF': 1e-12, 'mF': 1e-3, 'uH': 1e-6, 'mH': 1e-3, 'W': 1.0,
         'mW': 1e-3, 'ms': 1e-3, 's': 1.0, 'h': 3600.0, 'degC': 1.0, 'A2s': 1.0, 'operations': 1.0, 'pieces': 1.0, '%': 0.01,
         'USD': 1.0, 'V AC': 1.0, 'A peak': 1.0, 'K/W': 1.0, 'mK/W': 1e-3}


def si(text):
    """An amount out of a figure, in base units: '4.7 nF' is 4.7e-9. A figure that is no number gives None."""
    if isinstance(text, list):
        text = text[0]
    m = re.match(r'\s*(-?[\d.]+)\s*([A-Za-z%/2 ]*)', str(text))
    if not m:
        return None
    unit = m.group(2).strip()
    unit = unit if unit in UNITS else unit.split(' ')[0]
    return float(m.group(1)) * UNITS.get(unit, 1.0)


def number(text):
    """The leading number of a figure, in its own unit."""
    m = re.match(r'\s*(-?[\d.]+)', str(text[0] if isinstance(text, list) else text))
    return float(m.group(1)) if m else None


def draw(rng, value, mark):
    """One draw of a figure that carries a mark."""
    return value * math.exp(rng.gauss(0.0, SPREAD[mark]))


def worst(*marks):
    order = {'K': 0, 'E': 1, '?': 2}
    return max(marks, key=lambda m: order[m])


# Asking a model. The same way as bench/ask.py: one turn, no tools, no memory and no project.

def ask(model, system, prompt, timeout=1800):
    command = ['claude', '-p', '--model', model, '--output-format', 'json', '--tools', '', '--setting-sources', '', '--strict-mcp-config',
               '--system-prompt', system]
    began = time.time()
    with tempfile.TemporaryDirectory() as empty:
        done = subprocess.run(command, input=prompt, capture_output=True, text=True, cwd=os.environ.get('BENCH_DESK') or empty, timeout=timeout)
    try:
        said = json.loads(done.stdout)
    except json.JSONDecodeError:
        raise SystemExit(f'{model} gave no answer: {(done.stderr or done.stdout)[:500]}')
    text = said.get('result') or ''
    start, end = text.find('{'), text.rfind('}')
    try:
        answer = json.loads(text[start:end + 1])
    except json.JSONDecodeError as fault:
        answer = {'no JSON': str(fault), 'text': text[:2000]}
    return {'model': model, 'answer': answer, 'usd': said.get('total_cost_usd'), 'seconds': round(time.time() - began, 1),
            'output_tokens': (said.get('usage') or {}).get('output_tokens'), 'asked': time.strftime('%Y-%m-%d %H:%M')}


def answers_folder(stage):
    return ROOT / 'results' / 'stages' / f"{stage['n']:02d}-{stage['name']}" / 'answers'


def keep(stage, kept):
    folder = answers_folder(stage)
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / f"{kept['model']}.json"
    path.write_text(json.dumps(kept, indent=1))
    return path


def prompt_sha(prompt):
    import hashlib
    return hashlib.sha256(prompt.rstrip('\n').encode()).hexdigest()


def asked_before(kept, prompt):
    """Whether a kept answer was asked with another prompt than the stage's prompt now. The grade still stands; it says so."""
    return kept.get('prompt_sha256') not in (None, prompt_sha(prompt))


def kept_answers(stage):
    folder = answers_folder(stage)
    return [json.loads(p.read_text()) for p in sorted(folder.glob('*.json'))] if folder.exists() else []


def main(stage, prompt_of, system):
    """`python3 stages/sNN_name.py --ask MODEL` asks a model once and keeps its answer. `stages/run.py` grades it after."""
    import argparse
    sys.path.insert(0, str(ROOT / 'stages'))
    import common
    said = argparse.ArgumentParser()
    said.add_argument('--ask', metavar='MODEL')
    said.add_argument('--prompt', action='store_true', help='print the prompt and stop')
    args = said.parse_args()
    ctx = common.Context()
    prompt = prompt_of(ctx)
    if args.prompt or not args.ask:
        print(prompt)
        return
    kept = ask(args.ask, system, prompt)
    kept['prompt_sha256'] = prompt_sha(prompt)
    path = keep(stage, kept)
    print(f"{args.ask}: US${kept['usd'] or 0:.3f}, {kept['seconds']} s, kept in {path.relative_to(ROOT)}")


def figure_row(what, value, limit, unit, sense, mark='E', source='', **more):
    """A figure in the shape of the twin's findings, so that bench/scorecard.py can find it in a stage's summary."""
    holds = value <= limit if sense == 'at most' else value >= limit
    return {'what': what, 'value': round(value, 4), 'limit': limit, 'unit': unit, 'sense': sense, 'holds': bool(holds), 'mark': mark,
            'source': source, **more}
