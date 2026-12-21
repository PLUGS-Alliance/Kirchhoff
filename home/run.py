"""Runs each house case through GridLAB-D and judges the home crate against it.

For each case in home/cases, `homecheck deck` writes GridLAB-D's model, GridLAB-D solves it in its container, and
`homecheck judge` runs the same case in Rattle and judges the difference. This script only moves files and starts
programs: Rattle can't start a process. It judges nothing.

    docker build -t kirchhoff/gridlabd:5.3.0 home/gridlabd      # once
    bazel build //homecheck
    python3 home/run.py [CASE ...]

HOMECHECK names another build of homecheck, such as an unproved one made while editing.

Results go to results/home/<case>/: house.glm and outdoor.csv (the deck), gridlabd.csv and modes.csv (GridLAB-D's
answer), verdict.json (the judge's). The exit code is 0 when every case passes.
"""
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CHECK = pathlib.Path(os.environ.get('HOMECHECK', ROOT / 'bazel-bin' / 'homecheck' / 'homecheck'))
IMAGE = 'kirchhoff/gridlabd:5.3.0'


def main(names):
    cases = sorted((ROOT / 'home' / 'cases').glob('*.json'))
    if names:
        cases = [c for c in cases if c.stem in names]
    failed = 0
    for case in cases:
        out = ROOT / 'results' / 'home' / case.stem
        out.mkdir(parents=True, exist_ok=True)
        for stale in ('gridlabd.csv', 'modes.csv', 'verdict.json'):
            (out / stale).unlink(missing_ok=True)
        if subprocess.run([str(CHECK), 'deck', str(case), str(out)]).returncode != 0:
            failed += 1
            continue
        solved = subprocess.run(['docker', 'run', '--rm', '-u', f'{_uid()}', '-v', f'{out}:/model', IMAGE,
                                 'gridlabd', 'house.glm'], capture_output=True, text=True)
        (out / 'gridlabd.log').write_text(solved.stdout + solved.stderr)
        if solved.returncode != 0:
            print(f'{case.stem}: GridLAB-D failed, see {out / "gridlabd.log"}')
            failed += 1
            continue
        if subprocess.run([str(CHECK), 'judge', str(case), str(out)]).returncode != 0:
            failed += 1
    print(f'{len(cases) - failed} of {len(cases)} cases pass')
    return 1 if failed else 0


def _uid():
    return f'{os.getuid()}:{os.getgid()}'


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
