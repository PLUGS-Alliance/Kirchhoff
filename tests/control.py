#!/usr/bin/env python3
"""Plants faults in the control code, one at a time, and looks whether a proof or a station refuses them.

    python3 tests/control.py OUT [PART OF A NAME ...]

Each one is a change to a file of control/src, in a copy of this repository in the folder OUT. The copy's twin is built without
proofs, so that the stations get to see code that a proof would have stopped, and the control crate's proofs are tried by
themselves. Then the quick stations run with the compiled control code, and no chip. A fault counts as found if a proof or a station
refuses it, and the stations after the first one that does aren't asked. The sound changes have to pass them all. The exit code is 0 only if nothing was missed and nothing sound refused.
"""
import json, pathlib, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# The stations, the planted changes, what the copy leaves out and how a finding is read: tests/control-faults.json.
PLAN = json.loads((ROOT / 'tests' / 'control-faults.json').read_text())
STATIONS = PLAN['stations']
FAULTS = [(one['name'], [tuple(edit) for edit in one['edits']]) for one in PLAN['cases'] if one['faulty']]
SOUND = [(one['name'], [tuple(edit) for edit in one['edits']]) for one in PLAN['cases'] if not one['faulty']]
FINDING = PLAN['finding']
FIGURE = re.compile(re.escape(FINDING['figure']['before']) + r'([0-9.]+) \S+' + re.escape(FINDING['figure']['after']))


# What the code refuses as it is, with its figure. Only another finding counts against a change, or the same one if it's worse by
# more than a quarter.
KNOWN = {}


def figure(line):
    """The figure that a finding ends with, or 0."""
    found = FIGURE.search(line)
    return float(found.group(1)) if found else 0.0


def bazel(repository, *words):
    return subprocess.run(['bazel', *words], cwd=repository, capture_output=True, text=True)


def trial(repository, out, name, edits, faulty=False):
    """What refuses this change: the proofs, or the first station that does."""
    shutil.rmtree(repository / 'control' / 'src')
    shutil.copytree(out / 'as-it-is', repository / 'control' / 'src')
    for file, old, new in edits:
        path = repository / 'control' / 'src' / file
        text = path.read_text()
        if text.count(old) != 1:
            raise SystemExit(f'{name}: the text to change stands there {text.count(old)} times: {old[:60]}')
        path.write_text(text.replace(old, new))
    refused = []
    if not edits:
        KNOWN.clear()
    proof = bazel(repository, 'run', '//control:control.dev')
    said = [line for line in (proof.stdout + proof.stderr).splitlines() if line.startswith(PLAN['proof_error'])]
    if said:
        refused.append('proof: ' + said[0][:110])
    made = bazel(repository, 'build', '//twin')
    if made.returncode:
        raise SystemExit(f'{name}: the changed program does not compile, which shows nothing\n{made.stderr[-2000:]}')
    for station in STATIONS:
        done = subprocess.run([str(repository / 'bazel-bin' / 'twin' / 'twin'), str(out / 'device.json'), station, str(out / 'stations')], capture_output=True, text=True)
        if done.returncode:
            lines = [line.strip() for line in (done.stdout + done.stderr).splitlines()]
            why = [line for line in lines if line.startswith(tuple(FINDING['starts']))] or lines or ['it stopped']
            # What the station says of a finding, without its figures.
            kinds = [re.sub(r'[0-9.]+', '', line.split(':')[0]) for line in why]
            if not edits:
                KNOWN.update(((station, kind), figure(line)) for line, kind in zip(why, kinds))
            new = [line for line, kind in zip(why, kinds) if (station, kind) not in KNOWN or figure(line) > FINDING['worse'] * KNOWN[station, kind] > 0]
            if new or not edits:
                refused.append(f"{station}: {(new or why)[0][:170]}")
                if faulty:
                    break
    return refused


def main():
    out = pathlib.Path(sys.argv[1]).resolve()
    only = sys.argv[2:] or ['']
    repository = out / 'repository'
    out.mkdir(parents=True, exist_ok=True)
    (out / 'stations').mkdir(exist_ok=True)
    shutil.rmtree(repository, ignore_errors=True)
    shutil.copytree(ROOT, repository, ignore=shutil.ignore_patterns(*PLAN['leave_out']))
    # What each change starts from, whatever happens to this repository meanwhile.
    shutil.rmtree(out / 'as-it-is', ignore_errors=True)
    shutil.copytree(repository / 'control' / 'src', out / 'as-it-is')
    sys.path.insert(0, str(ROOT / 'bench'))
    import spec
    (out / 'device.json').write_text(json.dumps(spec.composed_data(json.loads((ROOT / 'devices' / 'micro-inverter.json').read_text())), indent=2, ensure_ascii=False) + '\n')
    # The copy finds Rattle where this repository does.
    if not (out / 'rattle').exists():
        (out / 'rattle').symlink_to((ROOT.parent / 'rattle').resolve())
    edit = PLAN['build_edit']
    rules = repository / edit['file']
    rules.write_text(rules.read_text().replace(edit['old'], edit['new']))
    cases, missed, alarms = [], 0, 0
    known = trial(repository, out, 'the code as it is', [])
    print(f"known          the code as it is: {'; '.join(known) or 'passed'}", flush=True)
    for faulty, group in ((True, FAULTS), (False, SOUND)):
        for name, edits in group:
            if not any(part in name for part in only):
                continue
            refused = trial(repository, out, name, edits, faulty)
            wrong = bool(refused) != faulty
            missed += wrong and faulty
            alarms += wrong and not faulty
            cases.append({'name': name, 'faulty': faulty, 'refused_by': refused})
            print(f"{'WRONG' if wrong else 'right'}  {'fault' if faulty else 'sound'}  {name}: {'; '.join(refused) or 'passed'}", flush=True)
    faults = sum(one['faulty'] for one in cases)
    (out / 'control-planted.json').write_text(json.dumps(
        {'known': known, 'faulty': faults, 'missed': missed, 'sound': len(cases) - faults, 'false_alarms': alarms, 'cases': cases}, indent=1) + '\n')
    print(f'missed {missed} of {faults} planted faults, refused {alarms} of {len(cases) - faults} sound changes')
    return 1 if missed or alarms else 0


if __name__ == '__main__':
    sys.exit(main())
