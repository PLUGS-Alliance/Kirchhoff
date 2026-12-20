#!/usr/bin/env python3
"""An append-only log of a long run: one line when a part starts, and one when it ends.

    python3 runs/log.py LOG start PART [--note TEXT]
    python3 runs/log.py LOG finish PART --verdict TEXT [--note TEXT] [--agents ID ...] [--outside FILE.json ...]
    python3 runs/log.py LOG check
    python3 runs/log.py LOG table

Each line has the clock, the part, the commit, and the tokens that the run had used by then. The tokens come from the
transcripts that Claude Code keeps of its own session and of each agent, so nobody types them in. `RUN_TRANSCRIPT` names
that file. Dollars are the tokens at the list price, which is not what a subscription pays.

A line is never changed. Each one carries the hash of the line before it, so `check` finds an edit, and it also compares
the log with the one in the last commit. A mistake is mended with a new line. A start can be given late with `--at`, and
the line then says so.
"""
import argparse, datetime, glob, hashlib, json, os, pathlib, subprocess, sys

# USD for a million tokens: input, 5-minute cache write, 1-hour cache write, cache read, output.
# https://platform.claude.com/docs/en/about-claude/pricing, read 2026-12-20
PRICES = {
    'claude-opus-5-5': (4, 5, 8, 0.20, 20),
    'claude-fable-5-2': (8, 10, 16, 0.20, 40),
    'claude-sonnet-5-5': (2, 2.5, 4, 0.10, 10),
    'claude-haiku-5-5': (0.10, 0.125, 0.20, 0.01, 0.50),
}


def transcripts():
    """The session's own transcript under the name `session`, and one for each agent that it started."""
    path = os.environ.get('RUN_TRANSCRIPT')
    if not path or not os.path.exists(path):
        return {}
    agents = glob.glob(path[:-len('.jsonl')] + '/**/*.jsonl', recursive=True)
    return {'session': path} | {pathlib.Path(a).stem.removeprefix('agent-'): a for a in sorted(agents)}


def used(files):
    """Tokens by model, up to now. One message can have several lines in the transcript, and the last one counts."""
    seen = {}
    for file in files:
        for line in open(file, errors='replace'):
            try:
                said = json.loads(line).get('message')
            except ValueError:
                continue
            if isinstance(said, dict) and said.get('usage') and said.get('id'):
                seen[said['id']] = (said.get('model', '?'), said['usage'])
    sums = {}
    for model, usage in seen.values():
        if model.startswith('<'):
            continue
        sum_ = sums.setdefault(model, {'input': 0, 'write_5m': 0, 'write_1h': 0, 'read': 0, 'output': 0})
        writes = usage.get('cache_creation') or {}
        hour = writes.get('ephemeral_1h_input_tokens', 0) or 0
        sum_['input'] += usage.get('input_tokens', 0) or 0
        sum_['write_1h'] += hour
        sum_['write_5m'] += (usage.get('cache_creation_input_tokens', 0) or 0) - hour
        sum_['read'] += usage.get('cache_read_input_tokens', 0) or 0
        sum_['output'] += usage.get('output_tokens', 0) or 0
    return sums


def dollars(sums):
    total = 0
    for model, s in sums.items():
        price = next((p for name, p in PRICES.items() if model.startswith(name)), None)
        if price is None:
            return None
        total += sum(s[k] * p for k, p in zip(('input', 'write_5m', 'write_1h', 'read', 'output'), price)) / 1e6
    return round(total, 2)


def git(*words):
    here = pathlib.Path(__file__).resolve().parent
    done = subprocess.run(['git', '-C', str(here), *words], capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else None


def lines(log):
    return log.read_text().splitlines() if log.exists() else []


def check(log):
    before, faults = '', []
    for number, line in enumerate(lines(log), 1):
        row = json.loads(line)
        if row['after'] != hashlib.sha256(before.encode()).hexdigest()[:16]:
            faults.append(f'line {number} does not follow the line before it')
        before = line
    root = git('rev-parse', '--show-toplevel')
    kept = git('show', f'HEAD:{log.resolve().relative_to(root)}') if root else None
    if kept and lines(log)[:len(kept.splitlines())] != kept.splitlines():
        faults.append('a line that was committed has changed')
    return faults


def table(log):
    """Minutes and tokens for each part. A part that an agent did has that agent's tokens. The session's own tokens
    between two lines are split evenly over the parts that were open then, so the rows add up. What the session used while
    no part was open has a row of its own."""
    rows = [json.loads(line) for line in lines(log)]
    every, doers = ('input', 'write_5m', 'write_1h', 'read', 'output'), {}
    for row in rows:
        if row['event'] == 'finish':
            doers.setdefault(row['part'], set()).update(row.get('agents') or [])

    def add(to, sums, share=1.0):
        to['output'] += share * sum(s['output'] for s in sums.values())
        to['all'] += share * sum(s[k] for s in sums.values() for k in every)
        to['usd'] += share * (dollars(sums) or 0)

    def less(now, then):
        return {m: {k: s[k] - then.get(m, {}).get(k, 0) for k in every} for m, s in now.items()}

    parts, open_, last, loose = {}, {}, None, {'output': 0, 'all': 0, 'usd': 0}
    for row in rows:
        mine = (row.get('who') or {}).get('session')
        if mine is not None:
            if last is not None:
                busy = [name for name in open_ if not doers.get(name)]
                for name in busy:
                    add(parts[name], less(mine, last), 1 / len(busy))
                if not busy:
                    add(loose, less(mine, last))
            last = mine
        name, when = row['part'], datetime.datetime.fromisoformat(row['at'])
        if row['event'] == 'start':
            parts.setdefault(name, {'output': 0, 'all': 0, 'usd': 0, 'minutes': 0, 'verdict': 'open'})
            open_[name] = (when, row.get('who') or {})
        elif row['event'] == 'finish' and name in open_:
            began, then = open_.pop(name)
            part = parts[name]
            part['minutes'] += (when - began).total_seconds() / 60
            part['verdict'] = row.get('verdict', '')
            for agent in row.get('agents') or []:
                add(part, less((row.get('who') or {}).get(agent, {}), then.get(agent, {})))
            part['usd'] += sum(o.get('usd') or 0 for o in row.get('outside', []))
            part['output'] += sum(o.get('output') or 0 for o in row.get('outside', []))
    print('| Part | Minutes | Output tokens | All tokens | USD at list price | Verdict |\n|---|---|---|---|---|---|')
    for name, part in [*parts.items(), ('between the parts', loose | {'minutes': 0, 'verdict': ''})]:
        print(f"| {name} | {part['minutes']:.0f} | {part['output']:,.0f} | {part['all']:,.0f} | {part['usd']:.2f} | {part['verdict']} |")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('log', type=pathlib.Path)
    ask.add_argument('event', choices=['start', 'finish', 'note', 'check', 'table'])
    ask.add_argument('part', nargs='?')
    ask.add_argument('--verdict')
    ask.add_argument('--note')
    ask.add_argument('--at', help='the clock time, if the line comes late')
    ask.add_argument('--agents', nargs='*', default=[], help='the agents that did the part, by the names of their transcripts')
    ask.add_argument('--outside', nargs='*', default=[], help='what `claude -p --output-format json` printed')
    given = ask.parse_args()
    if given.event == 'check':
        faults = check(given.log)
        print('\n'.join(faults) or f'{len(lines(given.log))} lines, none changed')
        return 1 if faults else 0
    if given.event == 'table':
        return table(given.log)
    if not given.part or (given.event == 'finish' and not given.verdict):
        ask.error('a start needs a part, and a finish needs a part and a verdict')
    now = datetime.datetime.now().astimezone().replace(microsecond=0)
    files = transcripts()
    sums = used(files.values()) if files else None
    row = {'at': given.at or now.isoformat(), 'event': given.event, 'part': given.part, 'commit': git('rev-parse', '--short', 'HEAD'),
           'branch': git('branch', '--show-current')}
    if given.at:
        row['written'] = now.isoformat()
    if sums is not None and not given.at:
        row |= {'tokens': sums, 'usd': dollars(sums), 'who': {name: used([file]) for name, file in files.items()}}
    if given.agents:
        row['agents'] = given.agents
    for key in ('verdict', 'note'):
        if getattr(given, key):
            row[key] = getattr(given, key)
    for file in given.outside:
        said = json.loads(pathlib.Path(file).read_text())
        row.setdefault('outside', []).append({
            'file': pathlib.Path(file).name, 'model': ', '.join(said.get('modelUsage', {})), 'usd': round(said.get('total_cost_usd', 0), 2),
            'output': (said.get('usage') or {}).get('output_tokens'), 'minutes': round(said.get('duration_ms', 0) / 60000, 1)})
    before = (lines(given.log) or [''])[-1]
    row['after'] = hashlib.sha256(before.encode()).hexdigest()[:16]
    given.log.parent.mkdir(parents=True, exist_ok=True)
    with open(given.log, 'a') as out:
        out.write(json.dumps(row) + '\n')
    print(json.dumps({k: row.get(k) for k in ('at', 'event', 'part', 'usd', 'verdict')}))


if __name__ == '__main__':
    sys.exit(main())
