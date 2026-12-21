"""Asks a model for a design, in a fresh conversation with no tools, and scores what comes back.

    python3 bench/ask.py MODEL OUT --reference REFERENCE/score.json [--rounds 1] [--effort LEVEL]

Round 1 is the Bench's own rule: one answer, no tools, nothing told. With more rounds, the model gets its verdicts back and
may hand in again. Those rounds are a separate figure: they say what the twin's answers are worth to a designer.
"""
import argparse, hashlib, json, os, pathlib, re, subprocess, sys, tempfile
import family, score

HERE = pathlib.Path(__file__).resolve().parent
HIDDEN = ('source', 'note', 'kind', 'part', 'maker', 'price', 'mass', 'size', 'land', 'life', 'gap')


def table():
    """The catalogue as the designer sees it. The collector's remarks on good choices and traps stay here."""
    offer, rows = family.catalogue(), []
    for kind in family.OFFERED:
        rows.append(f'\n### {kind}\n')
        for key, entry in offer.items():
            if entry['kind'] != kind:
                continue
            figures = []
            for name, value in entry.items():
                if name in HIDDEN or kind == 'core' and name in ('ceiling', 'resistance'):
                    continue
                if isinstance(value, dict):
                    figures += [f'{name} {which} {v[0]}' for which, v in value.items()]
                else:
                    figures.append(f'{name.replace("_", " ")} {value[0]}')
            size = ' x '.join(v[0].replace(' mm', '') for v in entry['size'])
            rows.append(f'- `{key}`: {entry["maker"]} {entry["part"]}. {", ".join(figures)}. {size} mm, {entry["mass"][0]}, US${entry["price"][0].split()[0]}')
    return '\n'.join(rows)


def brief():
    return (HERE / 'brief.md').read_text().replace('{CATALOGUE}', table())


def ask(model, prompt, session=None, effort=None):
    """One turn with a model through the command line, with no tools, no memory and no project."""
    command = ['claude', '-p', '--model', model, '--output-format', 'json', '--tools', '', '--setting-sources', '', '--strict-mcp-config',
               '--system-prompt', 'You design power electronics. Answer with one JSON object and nothing else.']
    if effort:
        command += ['--effort', effort]
    if session:
        command += ['--resume', session]
    with tempfile.TemporaryDirectory() as empty:
        place = os.environ.get('BENCH_DESK') or empty
        done = subprocess.run(command, input=prompt, capture_output=True, text=True, cwd=place, timeout=3600)
    try:
        return json.loads(done.stdout)
    except json.JSONDecodeError:
        raise SystemExit(f'{model} gave no answer: {(done.stderr or done.stdout)[:500]}')


def object_in(text):
    """The JSON object of an answer, with or without a fence around it."""
    start, end = text.find('{'), text.rfind('}')
    try:
        return json.loads(text[start:end + 1])
    except json.JSONDecodeError as fault:
        return {'name': 'no JSON', 'parts': None, 'fault': str(fault)}


def told_back(result):
    """What a round's verdicts say, for the next round."""
    if not result['built']:
        return 'Your design could not be built:\n' + '\n'.join(f'- {fault}' for fault in result['faults'])
    rows = [f'Score {result["score"]}, completeness {result["completeness"]:.0%}, index {result["index"]}.']
    rows += [f'- Missing ({"it fails the design" if row["must"] else "it lowers the score"}): {row["function"]}. {row["wrong"]}. {row["why"]}' for row in result['missing']]
    for station in result['stations']:
        rows.append(f'- {station["station"]}: {station["verdict"]}. {station["says"]}')
        bad = [f for f in station['findings'] if not f['holds']]
        rows += [f'  - {" ".join(f["on"])}: {f["what"]}: {f["value"]:g} {f["unit"]}, {f["sense"]} {f["limit"]:g}' for f in bad[:12]]
    if result['figures']:
        rows.append(f'- Figures: {json.dumps(result["figures"])}. Their ratios to the reference, where more is better: {json.dumps(result["ratios"])}. The least margin: {result["least_margin"]}.')
    return '\n'.join(rows)


def again(result):
    return 'The judge has simulated your design. This is what it found.\n\n' + told_back(result) + '\n\nHand in the whole design again, improved. Answer with one JSON object and nothing else.'


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument('model')
    parse.add_argument('out', type=pathlib.Path)
    parse.add_argument('--reference', type=pathlib.Path, required=True)
    parse.add_argument('--rounds', type=int, default=1)
    parse.add_argument('--effort')
    parse.add_argument('--begin', type=pathlib.Path, nargs=2, metavar=('HAND_IN', 'SCORE'), help='a first answer of this model and its score, so that round 2 begins from there in a fresh conversation')
    parse.add_argument('--workers', type=int, default=5)
    parse.add_argument('--twin', default=str(HERE.parent / 'bazel-bin/twin/twin'))
    said = parse.parse_args()
    said.out.mkdir(parents=True, exist_ok=True)
    desk = said.out / 'desk'
    desk.mkdir(exist_ok=True)
    os.environ['BENCH_DESK'] = str(desk.resolve())
    prompt, session, rounds = brief(), None, []
    (said.out / 'prompt.md').write_text(prompt)
    first = 1
    if said.begin:
        hand_in, result = (json.loads(path.read_text()) for path in said.begin)
        prompt += '\n\n# Your first design\n\nYou handed this in:\n\n' + json.dumps(hand_in) + '\n\n' + again(result)
        first = 2
    for k in range(first, said.rounds + 1):
        place = said.out / f'round-{k}'
        place.mkdir(exist_ok=True)
        answer = ask(said.model, prompt, session, said.effort)
        (place / 'answer.json').write_text(json.dumps(answer, indent=1))
        session = answer.get('session_id')
        hand_in = object_in(answer.get('result', ''))
        (place / 'hand-in.json').write_text(json.dumps(hand_in, indent=1))
        print(f'== {said.model}, round {k}: {len(hand_in.get("parts") or {})} parts, US${answer.get("total_cost_usd", 0):.3f}', flush=True)
        result = score.score(hand_in, place, said.reference, pathlib.Path(said.twin), said.workers)
        rounds.append({'round': k, 'model': said.model, 'models_used': list((answer.get('modelUsage') or {}).keys()), 'prompt_sha256': hashlib.sha256(prompt.encode()).hexdigest(),
                       'usd': answer.get('total_cost_usd'), 'output_tokens': (answer.get('usage') or {}).get('output_tokens'), 'seconds': round(answer.get('duration_ms', 0) / 1000), 'parts': len(hand_in.get('parts') or {}),
                       **{name: result.get(name) for name in ('built', 'score', 'ranked', 'completeness', 'index', 'progress', 'failed_stations', 'not_run', 'missing_musts', 'figures')}})
        (said.out / 'rounds.json').write_text(json.dumps(rounds, indent=1) + '\n')
        prompt = again(result)


if __name__ == '__main__':
    main()
