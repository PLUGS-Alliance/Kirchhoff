#!/usr/bin/env python3
"""Plants faults in the firmware, one at a time, and looks whether the stations refuse them.

    python3 tests/firmware.py TWIN OUT

Each one is a change to the program's source, to how it's built, or to what stands on the board around the chip. The
changed program is built for the chip and runs on the chip's model: first the firmware station, then, if that one finds
nothing, the quick search of the trip station. A fault counts as found if a station fails, or if the build stops. The sound
changes have to pass both stations. The score is 1, less the share of faults missed, less the share of sound ones refused.
"""
import json, pathlib, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / 'bench'))
import spec

# The planted changes and what they run on are data: tests/firmware-faults.json.
PLANTED = json.loads((HERE / 'firmware-faults.json').read_text())
# The design with the specification's rules beside it: the twin reads its limits from the file it is given.
DEVICE = spec.composed_path(ROOT / PLANTED['design'], ROOT / PLANTED['composed'])


def planted(case):
    more = {key: tuple(case[key]) if isinstance(case[key], list) else case[key] for key in ('level', 'device', 'board') if key in case}
    return case['name'], [tuple(edit) for edit in case['edits']], more


FAULTS = [planted(case) for case in PLANTED['cases'] if case['faulty']]
SOUND = [planted(case) for case in PLANTED['cases'] if not case['faulty']]
FIRST, THEN = PLANTED['stations']


def change(text, old, new, name):
    if text.count(old) != 1:
        raise SystemExit(f'{name}: the text to change stands there {text.count(old)} times: {old[:60]}')
    return text.replace(old, new)


def trial(twin, out, name, edits, more):
    """Whether the change is refused, and by what."""
    shutil.rmtree(out, ignore_errors=True)
    source, device, board = out / 'changed', out / 'device.json', out / 'board.json'
    shutil.copytree(ROOT / PLANTED['source'], source)
    text = DEVICE.read_text()
    if 'device' in more:
        text = change(text, *more['device'], name)
    device.write_text(text)
    # What is there in truth can differ from what the program was made for.
    board.write_text(change(text, *more['board'], name) if 'board' in more else text)
    command = [sys.executable, str(ROOT / 'firmware' / 'build.py'), twin, str(out), '--source', str(source), '--device', str(device),
               '--level', more.get('level', PLANTED['level'])]
    for file, old, new in edits:
        if file == PLANTED['settings']:
            command += ['--setting', old, new]
        else:
            path = source / file
            path.write_text(change(path.read_text(), old, new, name))
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode:
        if 'error' in done.stderr and 'ASSERT' not in done.stderr:
            raise SystemExit(f'{name}: the changed program does not compile, which shows nothing\n{done.stderr[-2000:]}')
        return 'the build: ' + done.stderr.strip().splitlines()[-1][:120]
    return look(twin, out, FIRST)


def look(twin, out, station):
    """Whether a station refuses the program in this folder, and why."""
    done = subprocess.run([twin, str(out / 'board.json'), station, str(out / station), str(out)], capture_output=True, text=True)
    if not done.returncode:
        return None
    said = [line.strip() for line in (done.stdout + done.stderr).splitlines() if 'fault:' in line or line.startswith('twin:')]
    return f"{station}: {said[0].replace('fault: ', '') if said else 'it stopped'}"


def main():
    twin, out = str(pathlib.Path(sys.argv[1]).resolve()), pathlib.Path(sys.argv[2]).resolve()
    only = sys.argv[3] if len(sys.argv) > 3 else ''
    cases, missed, alarms = [], 0, 0
    all = [(faulty, *one) for faulty, group in ((True, FAULTS), (False, SOUND)) for one in group if only in one[0]]
    # The firmware station takes one core, and the trip station takes twelve.
    with ThreadPoolExecutor(PLANTED['workers'][FIRST]) as several, ThreadPoolExecutor(PLANTED['workers'][THEN]) as few:
        first = [several.submit(trial, twin, out / f'trial-{k}', name, edits, more) for k, (_, name, edits, more) in enumerate(all)]
        second = [few.submit(lambda k=k, one=one: one.result() or look(twin, out / f'trial-{k}', THEN)) for k, one in enumerate(first)]
        for (faulty, name, _, _), one in zip(all, second):
            why = one.result()
            wrong = (why is None) == faulty
            missed += wrong and faulty
            alarms += wrong and not faulty
            cases.append({'name': name, 'faulty': faulty, 'refused': why is not None, 'why': why or ''})
            print(f"{'WRONG' if wrong else 'right'}  {'fault' if faulty else 'sound'}  {name}: {why or 'passed'}", flush=True)
    faults, sound = sum(c['faulty'] for c in cases), sum(not c['faulty'] for c in cases)
    score = max(0, 1 - missed / max(faults, 1) - alarms / max(sound, 1))
    (out / 'firmware-planted.json').write_text(json.dumps(
        {'faulty': faults, 'missed': missed, 'sound': sound, 'false_alarms': alarms, 'score': round(score, 3), 'cases': cases}, indent=1, ensure_ascii=False) + '\n')
    print(f'missed {missed} of {faults} planted faults, refused {alarms} of {sound} sound changes, score {score:.3f}')
    return 1 if missed or alarms else 0


if __name__ == '__main__':
    sys.exit(main())
