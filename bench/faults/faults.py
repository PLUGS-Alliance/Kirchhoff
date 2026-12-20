"""Faults that somebody else plants, and what the rooms say of them.

    python3 bench/faults/faults.py plant MODEL [--faults 30 --sound 15]     a model that hasn't seen the rooms writes them
    python3 bench/faults/faults.py review MODEL                             another model judges each one, without the answers
    python3 bench/faults/faults.py run OUT                                  the rooms judge them
    python3 bench/faults/faults.py tell OUT                                 misses, false alarms, score
"""
import argparse, copy, json, pathlib, random, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import ask, deck

DEVICE = HERE.parent.parent / 'devices' / 'micro-inverter.json'


def requirements():
    text = (HERE.parent / 'brief.md').read_text()
    return text[text.index('Hard limits.'):text.index('## How it is scored')].strip()


def design(device):
    rows = ['Parts: name, type, value, pins.', '']
    for ref, part in device['parts'].items():
        rows.append(f'- {ref}: {part["type"]}{", " + part["value"] if part.get("value") else ""}: ' + ', '.join(f'{pin}={net}' for pin, net in part['pins'].items() if net))
    rows += ['', 'Types: name, part, figures.', '']
    for name, kind in device['types'].items():
        figures = ', '.join(f'{k.replace("_", " ")} {v[0]}' for k, v in kind.get('model', {}).items() if isinstance(v, list))
        rows.append(f'- {name}: {kind.get("maker", "")} {kind.get("part", "")}{". " + figures if figures else ""}')
    for group in ('rating', 'stage', 'panel', 'control', 'sense'):
        rows += ['', f'{group}: ' + ', '.join(f'{k} {v[0]}' for k, v in device[group].items() if isinstance(v, list))]
    return '\n'.join(rows)


def fill(name, **what):
    text = (HERE / name).read_text()
    for key, value in what.items():
        text = text.replace('{' + key + '}', str(value))
    return text


def apply(device, edits):
    """The device with a change made. Raises ValueError when an edit fits nothing."""
    device = copy.deepcopy(device)
    parts = device['parts']
    for edit in edits:
        op, ref = edit['op'], edit.get('part')
        if op not in ('add', 'control') and ref not in parts:
            raise ValueError(f'there is no part {ref}')
        if op == 'value':
            parts[ref]['value'] = edit['value']
            if 'ohms' in parts[ref]:
                parts[ref]['ohms'] = edit['value']
            if device['types'][parts[ref]['type']].get('kind') == 'transformer' or parts[ref]['type'].startswith('flyback'):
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
                device['nets'].append({'name': edit['net'], 'kind': 'signal'})
        elif op == 'remove':
            del parts[ref]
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
                if edit['value'].endswith('ohm'):
                    part |= {'ohms': edit['value'], 'tolerance': '1 %'}
            parts[ref] = part
        elif op == 'control':
            if edit['name'] not in device['control']:
                raise ValueError(f'the program has no number {edit["name"]}')
            device['control'][edit['name']] = [edit['value'], 'K', 'planted']
        else:
            raise ValueError(f'there is no edit {op}')
    return device


def plant(said):
    device = json.loads(DEVICE.read_text())
    prompt = fill('plant.md', FAULTS=said.faults, SOUND=said.sound, REQUIREMENTS=requirements(), DESIGN=design(device))
    answer = ask.ask(said.who, prompt)
    (HERE / 'planted-answer.json').write_text(json.dumps(answer, indent=1))
    changes, kept = ask.object_in(answer['result']).get('changes', []), []
    for change in changes:
        try:
            apply(device, change['edits'])
            kept.append(change)
        except (ValueError, KeyError, TypeError) as fault:
            print(f'{change.get("id")} cannot be made: {fault}')
    (HERE / 'planted.json').write_text(json.dumps({'by': list((answer.get('modelUsage') or {}).keys()), 'asked': {'faults': said.faults, 'sound': said.sound}, 'given': len(changes), 'changes': kept}, indent=1) + '\n')
    print(f'{len(kept)} of {len(changes)} changes can be made. US${answer.get("total_cost_usd", 0):.3f}')


def review(said):
    device, planted = json.loads(DEVICE.read_text()), json.loads((HERE / 'planted.json').read_text())
    changes = list(planted['changes'])
    random.Random(20261220).shuffle(changes)
    names = {f'X{k + 1:02}': change['id'] for k, change in enumerate(changes)}
    listed = '\n'.join(f'- X{k + 1:02}: ' + '; '.join(json.dumps(edit) for edit in change['edits']) for k, change in enumerate(changes))
    answer = ask.ask(said.who, fill('judge.md', REQUIREMENTS=requirements(), DESIGN=design(device), CHANGES=listed))
    (HERE / 'review-answer.json').write_text(json.dumps(answer, indent=1))
    verdicts = {names[v['id']]: v for v in ask.object_in(answer['result']).get('verdicts', []) if v.get('id') in names}
    (HERE / 'review.json').write_text(json.dumps({'by': list((answer.get('modelUsage') or {}).keys()), 'verdicts': {k: {'verdict': v['verdict'], 'why': v.get('why', '')} for k, v in sorted(verdicts.items())}}, indent=1) + '\n')
    agree = sum(1 for change in changes if verdicts.get(change['id'], {}).get('verdict') == ('sound' if change['sound'] else 'breaks'))
    print(f'{len(verdicts)} judged, and {agree} of {len(changes)} as the planter has them. US${answer.get("total_cost_usd", 0):.3f}')


if __name__ == '__main__':
    parse = argparse.ArgumentParser()
    parse.add_argument('what', choices=('plant', 'review', 'run', 'tell'))
    parse.add_argument('who')
    parse.add_argument('--faults', type=int, default=30)
    parse.add_argument('--sound', type=int, default=15)
    parse.add_argument('--workers', type=int, default=5)
    given = parse.parse_args()
    {'plant': plant, 'review': review}.get(given.what, lambda _: sys.exit('not yet'))(given)
