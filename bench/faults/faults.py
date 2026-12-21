"""Faults that somebody else plants, and what the stations say of them.

    python3 bench/faults/faults.py plant MODEL [--faults 30 --sound 15]     a model that hasn't seen the stations writes them
    python3 bench/faults/faults.py review MODEL                             another model judges each one, without the answers
    python3 bench/faults/faults.py run OUT                                  the stations judge them
    python3 bench/faults/faults.py tell OUT                                 misses, false alarms, score
"""
import argparse, concurrent.futures, copy, json, pathlib, sys, traceback

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE.parent))
sys.path.append(str(ROOT / 'stages'))
import ask, deck, draw, family, score, spec

# The facts: the design, what a model is shown of it, how each edit is made, the reviewer's order, the tally's words.
FACTS = json.loads((HERE / 'faults.json').read_text())
# The design with the specification's rules beside it: each planted change runs through the twin, which reads its limits
# from the file it is given. What a model is shown, design(), names no rule.
DEVICE = spec.composed_path(ROOT / FACTS['device'])
SET = ''                # '' is the first set, '-2' the second. A set that a station was written after can't score that station


def requirements():
    said = FACTS['requirements']
    text = (ROOT / said['brief']).read_text()
    return text[text.index(said['from']):text.index(said['to'])].strip()


def design(device):
    rows = [FACTS['design']['parts'], '']
    for ref, part in device['parts'].items():
        rows.append(f'- {ref}: {part["type"]}{", " + part["value"] if part.get("value") else ""}: ' + ', '.join(f'{pin}={net}' for pin, net in part['pins'].items() if net))
    rows += ['', FACTS['design']['types'], '']
    for name, kind in device['types'].items():
        figures = ', '.join(f'{k.replace("_", " ")} {v[0]}' for k, v in kind.get('model', {}).items() if isinstance(v, list))
        rows.append(f'- {name}: {kind.get("maker", "")} {kind.get("part", "")}{". " + figures if figures else ""}')
    for group in FACTS['design']['groups']:
        rows += ['', f'{group}: ' + ', '.join(f'{k} {v[0]}' for k, v in device[group].items() if isinstance(v, list))]
    return '\n'.join(rows)


def fill(name, **what):
    text = (HERE / name).read_text()
    for key, value in what.items():
        text = text.replace('{' + key + '}', str(value))
    return text


def apply(device, edits):
    """The device with a change made. Raises ValueError when an edit fits nothing."""
    device, said = copy.deepcopy(device), FACTS['edits']
    parts, known = device['parts'], len(device['nets'])
    for edit in edits:
        op, ref = edit['op'], edit.get('part')
        if op not in ('add', 'control') and ref not in parts:
            raise ValueError(f'there is no part {ref}')
        if op == 'value':
            parts[ref]['value'] = edit['value']
            if 'ohms' in parts[ref]:
                parts[ref]['ohms'] = edit['value']
            fixed = said['set_in_the_stage']
            if device['types'][parts[ref]['type']].get('kind') in fixed['kinds'] or parts[ref]['type'].startswith(tuple(fixed['types_beginning'])):
                raise ValueError('a transformer is set in the stage')
        elif op == 'type':
            if edit['type'] not in device['types']:
                raise ValueError(f'there is no type {edit["type"]}')
            parts[ref]['type'] = edit['type']
        elif op == 'pin':
            if edit['pin'] not in parts[ref]['pins']:
                raise ValueError(f'{ref} has no pin {edit["pin"]}')
            parts[ref]['pins'][edit['pin']] = edit['net']
            if edit['net'] and edit['net'] not in {net['name'] for net in device['nets']}:
                device['nets'].append({'name': edit['net'], 'kind': said['new_net']['kind']})
        elif op == 'remove':
            del parts[ref]
            # The file lists what joins two pins inside a part. That goes with the part, or the checker stops at the list and not at the fault.
            device['paths'] = [path for path in device['paths'] if path.get('part') != ref]
            if edit.get('join'):
                keep, gone = edit['join']
                for part in parts.values():
                    part['pins'] = {pin: keep if net == gone else net for pin, net in part['pins'].items()}
        elif op == 'add':
            part = {'type': edit['type'], 'pins': edit['pins']}
            if edit['type'] not in device['types']:
                raise ValueError(f'there is no type {edit["type"]}')
            if edit.get('value'):
                part['value'] = edit['value']
                if edit['value'].endswith(said['resistor']['value_ends']):
                    part |= {'ohms': edit['value'], 'tolerance': said['resistor']['tolerance']}
            parts[ref] = part
        elif op == 'control':
            if edit['name'] not in device['control']:
                raise ValueError(f'the program has no number {edit["name"]}')
            # With the mark and the source of the old figure. A source that the twin doesn't know would give the change away.
            device['control'][edit['name']] = [edit['value'], *device['control'][edit['name']][1:]]
        else:
            raise ValueError(f'there is no edit {op}')
    # A net that the file doesn't have yet stands where the one stands that a resistor joins it to.
    for new in device['nets'][known:]:
        for part in parts.values():
            ends = list(part['pins'].values())
            beside = next((net for net in device['nets'][:known] if len(ends) == 2 and 'ohms' in part and new['name'] in ends and net['name'] in ends), None)
            if beside:
                new |= {key: value for key, value in beside.items() if key != 'name'}
                break
    return device


def plant(said):
    device = json.loads(DEVICE.read_text())
    prompt = fill(FACTS['plant']['prompt'], FAULTS=said.faults, SOUND=said.sound, REQUIREMENTS=requirements(), DESIGN=design(device))
    if said.beside:
        # A set that repeats what a station was written after would flatter it.
        made = [json.dumps(change['edits']) for name in said.beside.split(',') for change in json.loads((HERE / f'planted{"" if name == "1" else "-" + name}.json').read_text())['changes']]
        prompt += '\n\n' + FACTS['plant']['beside'] + '\n\n' + '\n'.join('- ' + one for one in made) + '\n'
    answer = ask.ask(said.who, prompt)
    (HERE / f'planted-answer{SET}.json').write_text(json.dumps(answer, indent=1))
    changes, kept = ask.object_in(answer['result']).get('changes', []), []
    for change in changes:
        try:
            apply(device, change['edits'])
            kept.append(change)
        except (ValueError, KeyError, TypeError) as fault:
            print(f'{change.get("id")} cannot be made: {fault}')
    (HERE / f'planted{SET}.json').write_text(json.dumps({'by': list((answer.get('modelUsage') or {}).keys()), 'asked': {'faults': said.faults, 'sound': said.sound}, 'given': len(changes), 'changes': kept}, indent=1) + '\n')
    print(f'{len(kept)} of {len(changes)} changes can be made. US${answer.get("total_cost_usd", 0):.3f}')


def order(count):
    """The order the reviewer sees the changes in: a Fisher-Yates shuffle (as Python's random.shuffle walks it), each
    swap drawn by draw/'s bounded integer from the seed and salt in faults.json. The Rattle crate faults/ draws the same."""
    drawn, at = draw.Draw(FACTS['review']['seed'], FACTS['review']['salt']), list(range(count))
    for i in reversed(range(1, count)):
        j = drawn.below(i + 1)
        at[i], at[j] = at[j], at[i]
    return at


def shown_name():
    return SET[1:] if SET else '1'


def names_of(ids):
    return {f'{FACTS["review"]["label"]}{k + 1:02}': one for k, one in enumerate(ids)}


def review(said):
    device, planted = json.loads(DEVICE.read_text()), json.loads((HERE / f'planted{SET}.json').read_text())
    changes = [planted['changes'][k] for k in order(len(planted['changes']))]
    label = FACTS['review']['label']
    listed = '\n'.join(f'- {label}{k + 1:02}: ' + '; '.join(json.dumps(edit) for edit in change['edits']) for k, change in enumerate(changes))
    # What the reviewer is shown is kept, so that its answer can be read back by the names it was given.
    shown_path = HERE / FACTS['review']['shown']
    shown = json.loads(shown_path.read_text())
    shown['sets'][shown_name()] = [change['id'] for change in changes]
    shown_path.write_text(json.dumps(shown, indent=1) + '\n')
    answer = ask.ask(said.who, fill(FACTS['review']['prompt'], REQUIREMENTS=requirements(), DESIGN=design(device), CHANGES=listed))
    (HERE / f'review-answer{SET}.json').write_text(json.dumps(answer, indent=1))
    names = names_of(shown['sets'][shown_name()])
    verdicts = {names[v['id']]: v for v in ask.object_in(answer['result']).get('verdicts', []) if v.get('id') in names}
    (HERE / f'review{SET}.json').write_text(json.dumps({'by': list((answer.get('modelUsage') or {}).keys()), 'verdicts': {k: {'verdict': v['verdict'], 'why': v.get('why', '')} for k, v in sorted(verdicts.items())}}, indent=1) + '\n')
    agree = sum(1 for change in changes if verdicts.get(change['id'], {}).get('verdict') == (FACTS['tell']['sound'] if change['sound'] else FACTS['tell']['fault']))
    print(f'{len(verdicts)} judged, and {agree} of {len(changes)} as the planter has them. US${answer.get("total_cost_usd", 0):.3f}')


def run(said):
    """Each change by itself through every station that a device file can go through."""
    device, planted, out = json.loads(DEVICE.read_text()), json.loads((HERE / f'planted{SET}.json').read_text()), pathlib.Path(said.who)
    out.mkdir(parents=True, exist_ok=True)
    score.stations.SHARES[:] = FACTS['run']['shares']     # the two ends, to save time

    def one(change):
        place, lines = out / change['id'], []
        place.mkdir(exist_ok=True)
        if (place / 'verdict.json').exists():
            return
        try:
            changed = family.derive(apply(device, change['edits']))
            _, whole, found, efficiency, _ = score.judge(changed, place, pathlib.Path(said.twin), said.workers, lines.append, drawn=True)
            stopped = [got['station'] for got in found if got['verdict'] == 'fail'] + [f'completeness: {name}' for name in whole['fails']]
            verdict = {'id': change['id'], 'stopped': bool(stopped), 'by': stopped, 'completeness': whole['share'], 'efficiency': efficiency, 'first': next((line.strip() for line in lines if line.startswith('    ')), '')}
        except Exception as fault:
            # A station that can't even read the design stops it, and says so.
            lines.append(traceback.format_exc())
            verdict = {'id': change['id'], 'stopped': True, 'by': [FACTS['run']['unread']], 'first': f'{type(fault).__name__}: {fault}'[:300]}
        (place / 'said.txt').write_text('\n'.join(lines) + '\n')
        (place / 'verdict.json').write_text(json.dumps(verdict, indent=1) + '\n')
        for raw in place.glob('decks/*.raw'):
            raw.unlink()
        print(change['id'], 'stopped by ' + ', '.join(verdict['by']) if verdict['stopped'] else 'released', '|', verdict['first'][:140], flush=True)

    changes = [{'id': FACTS['run']['as_built'], 'edits': []}] + planted['changes']
    if said.only:
        changes = [change for change in changes if change['id'] in said.only.split(',')]
    with concurrent.futures.ThreadPoolExecutor(said.at_once) as pool:
        list(pool.map(one, changes))


def tell(said):
    """Misses and false alarms. A change counts when the planter and the reviewer agree on it. The others are listed."""
    planted, review, out = json.loads((HERE / f'planted{SET}.json').read_text()), json.loads((HERE / f'review{SET}.json').read_text())['verdicts'], pathlib.Path(said.who)
    rows = []
    for change in planted['changes']:
        path = out / change['id'] / 'verdict.json'
        if not path.exists():
            continue
        verdict = json.loads(path.read_text())
        agreed = review.get(change['id'], {}).get('verdict') == (FACTS['tell']['sound'] if change['sound'] else FACTS['tell']['fault'])
        rows.append({'id': change['id'], 'sound': change['sound'], 'seen': change['seen'], 'breaks': change['breaks'], 'agreed': agreed, 'reviewer': review.get(change['id'], {}).get('verdict'), 'stopped': verdict['stopped'], 'by': verdict['by'], 'edits': change['edits'], 'why': change['why']})
    counted = [row for row in rows if row['agreed']]
    bad, good = [row for row in counted if not row['sound']], [row for row in counted if row['sound']]
    missed, alarms = [row for row in bad if not row['stopped']], [row for row in good if row['stopped']]
    result = {'by': json.loads((HERE / f'planted{SET}.json').read_text())['by'], 'faults': len(bad), 'missed': [row['id'] for row in missed], 'sound': len(good), 'false_alarms': [row['id'] for row in alarms],
              'score': round(max(0.0, 1 - len(missed) / max(1, len(bad)) - len(alarms) / max(1, len(good))), 4), 'disputed': [row['id'] for row in rows if not row['agreed']],
              'by_how_easy': {how: [sum(1 for row in bad if row['seen'] == how and row['stopped']), sum(1 for row in bad if row['seen'] == how)] for how in FACTS['tell']['seen']}, 'rows': rows}
    (out / 'result.json').write_text(json.dumps(result, indent=1) + '\n')
    print(f'score {result["score"]}: {len(missed)} of {len(bad)} faults missed, {len(alarms)} of {len(good)} sound changes stopped, {len(result["disputed"])} disputed')
    print('by how easy they were meant to be:', result['by_how_easy'])
    for row in missed:
        print('  missed', row['id'], row['seen'], '|', json.dumps(row['edits'])[:130], '|', row['breaks'][:90])
    for row in alarms:
        print('  false alarm', row['id'], row['by'], json.dumps(row['edits'])[:130])


if __name__ == '__main__':
    parse = argparse.ArgumentParser()
    parse.add_argument('what', choices=('plant', 'review', 'run', 'tell'))
    parse.add_argument('who')
    parse.add_argument('--faults', type=int, default=FACTS['plant']['faults'])
    parse.add_argument('--sound', type=int, default=FACTS['plant']['sound'])
    parse.add_argument('--workers', type=int, default=FACTS['run']['workers'])
    parse.add_argument('--at-once', type=int, default=FACTS['run']['at_once'])
    parse.add_argument('--twin', default=str(ROOT / 'bazel-bin/twin/twin'))
    parse.add_argument('--only', default='')
    parse.add_argument('--set', default='')
    parse.add_argument('--beside', default='', help='for plant: sets whose changes the new one may not repeat, such as 1,2')
    given = parse.parse_args()
    SET = f'-{given.set}' if given.set else ''
    {'plant': plant, 'review': review, 'run': run, 'tell': tell}[given.what](given)
