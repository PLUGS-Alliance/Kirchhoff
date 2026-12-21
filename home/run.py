"""Runs each case of the home station through GridLAB-D and judges the home crate against it.

The station's file, stations/home-gridlabd.json, names the cases. For each, `homecheck deck` writes GridLAB-D's model,
GridLAB-D solves it in its container, and `homecheck judge` runs the same case in Rattle and judges the difference.
This script only moves files and starts programs: Rattle can't start a process. It judges nothing, and it holds no
figure of a house or a test. First, `homecheck literals` refuses a run if a figure of the data files is written into
the code of the home crate or of homecheck.

    docker build -t kirchhoff/gridlabd:5.3.0 home/gridlabd      # once
    bazel build //homecheck
    python3 home/run.py [--planted] [CASE ...]

HOMECHECK names another build of homecheck, such as an unproved one made while editing.

Results go to results/home/<case>/: house.glm and outdoor.csv (the deck), gridlabd.csv and modes.csv (GridLAB-D's
answer), verdict.json (the judge's), and stamp.json, the sha256 of each file the case rests on. A file that names
another with its sha256, as a weather file names its EPW, is refused if the hash differs. The exit code is 0 when every case passes. With --planted, each case's planted
faults are judged too, and a fault the judge misses is a fail.
"""
import hashlib
import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CHECK = pathlib.Path(os.environ.get('HOMECHECK', ROOT / 'bazel-bin' / 'homecheck' / 'homecheck'))
IMAGE = 'kirchhoff/gridlabd:5.3.0'
STATION = ROOT / 'stations' / 'home-gridlabd.json'


def main(args):
    planted = '--planted' in args
    names = [a for a in args if a != '--planted']
    listed = subprocess.run([str(CHECK), 'cases', str(STATION)], capture_output=True, text=True)
    if listed.returncode != 0:
        print(listed.stdout + listed.stderr)
        return 2
    cases = listed.stdout.split()
    sources = sorted(str(f) for d in ('home/src', 'homecheck/src') for f in (ROOT / d).glob('*.rs'))
    if subprocess.run([str(CHECK), 'literals', str(STATION), str(ROOT / 'homecheck' / 'literals.json')] + sources).returncode != 0:
        print('a figure of the data files is written into the code')
        return 1
    if names:
        cases = [c for c in cases if c in names]
    failed = 0
    for case in cases:
        out = ROOT / 'results' / 'home' / case
        out.mkdir(parents=True, exist_ok=True)
        for stale in ('gridlabd.csv', 'modes.csv', 'verdict.json'):
            (out / stale).unlink(missing_ok=True)
        if not _stamp(case, out):
            failed += 1
            continue
        if subprocess.run([str(CHECK), 'deck', str(STATION), case, str(out)]).returncode != 0:
            failed += 1
            continue
        solved = subprocess.run(['docker', 'run', '--rm', '-u', f'{_uid()}', '-v', f'{out}:/model', IMAGE,
                                 'gridlabd', 'house.glm'], capture_output=True, text=True)
        (out / 'gridlabd.log').write_text(solved.stdout + solved.stderr)
        if solved.returncode != 0:
            print(f'{case}: GridLAB-D failed, see {out / "gridlabd.log"}')
            failed += 1
            continue
        if subprocess.run([str(CHECK), 'judge', str(STATION), case, str(out)]).returncode != 0:
            failed += 1
        elif planted and subprocess.run([str(CHECK), 'planted', str(STATION), case, str(out)]).returncode != 0:
            failed += 1
    print(f'{len(cases) - failed} of {len(cases)} cases pass')
    return 1 if failed else 0


def _stamp(case, out):
    listed = subprocess.run([str(CHECK), 'files', str(STATION), case], capture_output=True, text=True)
    if listed.returncode != 0:
        print(listed.stdout + listed.stderr)
        return False
    stamp = {}
    for name in listed.stdout.split('\n'):
        if not name:
            continue
        path = pathlib.Path(name) if pathlib.Path(name).is_absolute() else ROOT / name
        stamp[str(path.relative_to(ROOT))] = hashlib.sha256(path.read_bytes()).hexdigest()
    for name in list(stamp):
        if name.endswith('.json'):
            data = json.loads((ROOT / name).read_text())
            named, want = data.get('file'), data.get('sha256')
            if named and want and stamp.get(named) != want:
                print(f'{case}: {named} does not have the sha256 that {name} gives')
                return False
    (out / 'stamp.json').write_text(json.dumps({'case': case, 'sha256': stamp}, indent=2) + '\n')
    return True


def _uid():
    return f'{os.getuid()}:{os.getgid()}'


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
