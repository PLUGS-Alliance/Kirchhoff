#!/usr/bin/env python3
"""The loop review's two gates, and its measures.

    python3 review/check.py            prints the measures; the exit code is 1 if a gate fails

Gate 1, the stamp: every score that the Bench keeps names the Specification revision that it was graded against, and the
four other things that it rests on (the test list, the Bench, the pool and the weights). The gate is 100 %.

Gate 2, a fate for each finding: every finding in `review/findings.json` has a fate within one pass of the loop. It is
changed, with the version that it lands in; parked, with a reason and a date to look again; or dropped, with a reason. A
session proposes a fate, and David decides. Before the first review, a finding with a well-formed proposal and no decision
is waiting, and that is not a failure. After a review date has passed, a finding found before it with no decision is.

The measures are diagnostics: how many findings wait, how old they are, how many were closed against how many were opened,
and how many verdicts turned from right to wrong. None of them is a target (meta specification, 20 December 2026).
"""
import datetime, json, pathlib, statistics, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'stages'))
import common  # noqa: E402

FATES = ('changed', 'parked', 'dropped')


def well_formed(fate):
    if not fate or fate.get('fate') not in FATES:
        return 'no fate'
    if not fate.get('reason'):
        return 'no reason'
    if fate['fate'] == 'changed' and not fate.get('version'):
        return 'changed, with no version'
    if fate['fate'] == 'parked':
        try:
            datetime.date.fromisoformat(fate.get('look_again', ''))
        except ValueError:
            return 'parked, with no date to look again'
    return ''


def scores():
    """Every file in which the Bench keeps a score, and the score rows in the stages' logs."""
    found = []
    for path in sorted((ROOT / 'results' / 'bench').glob('*.json')):
        found.append((str(path.relative_to(ROOT)), json.loads(path.read_text())))
    for name in ('results/micro-inverter/scorecard.json', 'results/stages/stages.json'):
        path = ROOT / name
        if path.exists():
            found.append((name, json.loads(path.read_text())))
    for path in sorted((ROOT / 'results' / 'stages').glob('*/summary.json')):
        found.append((str(path.relative_to(ROOT)), json.loads(path.read_text())))
    for path in sorted((ROOT / 'results' / 'stages').glob('*/*.jsonl')):
        for number, line in enumerate(path.read_text().splitlines(), 1):
            row = json.loads(line)
            if row.get('kind') == 'score':
                found.append((f'{path.relative_to(ROOT)}:{number}', row))
    return found


def main():
    faults, today = [], datetime.date.today()
    kept = scores()
    bare = [name for name, row in kept if not common.stamped(row)]
    print(f'Gate 1, the stamp: {len(kept) - len(bare)} of {len(kept)} scores name the Specification revision and the rest')
    for name in bare[:10]:
        print(f'    no full stamp: {name}')
    if bare:
        faults.append(f'{len(bare)} scores without a full stamp')
    revisions = sorted({row.get('specification') or (row.get('stamp') or {}).get('specification') for _, row in kept} - {None})
    for line in revisions:
        print(f'    graded against: {line}')

    record = json.loads((ROOT / 'review' / 'findings.json').read_text())
    findings, reviews = record['findings'], record.get('reviews', [])
    held = [r for r in reviews if datetime.date.fromisoformat(r['date']) <= today]
    last = max((datetime.date.fromisoformat(r['date']) for r in held), default=None)
    decided = [f for f in findings if f.get('fate')]
    waiting = [f for f in findings if not f.get('fate')]
    bad = [(f['id'], well_formed(f.get('fate') or f.get('proposed'))) for f in findings]
    bad = [(i, why) for i, why in bad if why]
    late = [f['id'] for f in waiting if last and datetime.date.fromisoformat(f['found']) < last]
    print(f"\nGate 2, a fate for each finding: {len(decided)} decided, {len(waiting)} waiting for a review, {len(findings)} in all")
    for i, why in bad:
        print(f'    {i}: {why}')
    if bad:
        faults.append(f'{len(bad)} findings without a well-formed fate or proposal')
    if late:
        faults.append(f'{len(late)} findings older than the last review with no fate: {", ".join(late[:8])}')
    nxt = min((r['date'] for r in reviews if datetime.date.fromisoformat(r['date']) > today), default=None)
    print(f"    reviews held: {len(held)}; next: {nxt or 'none set'}")

    ages = [(today - datetime.date.fromisoformat(f['found'])).days for f in waiting]
    proposed = {k: sum(1 for f in waiting if (f.get('proposed') or {}).get('fate') == k) for k in FATES}
    print('\nMeasures, diagnostics only')
    print(f"    median age of the findings that wait: {statistics.median(ages) if ages else 0} days")
    print(f"    proposed fates of the waiting: {proposed['changed']} changed, {proposed['parked']} parked, {proposed['dropped']} dropped")
    print(f"    closed in this pass against opened: {sum(1 for f in decided if f['fate'].get('on', '') >= (str(last) if last else ''))} against {sum(1 for f in findings if f['found'] >= (str(last) if last else ''))}")
    print(f"    regressions, a right verdict turned wrong: {sum(1 for f in findings if f.get('regression'))}")
    if faults:
        print('\nFAIL: ' + '; '.join(faults))
        return 1
    print('\nBoth gates hold.')
    return 0


if __name__ == '__main__':
    sys.exit(main())
