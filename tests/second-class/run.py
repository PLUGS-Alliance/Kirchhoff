"""Loads a class that is not the micro-inverter, step by step, and says what stops it.

    bazel build //spec:spec //twin:twin //engine:grade //viewer_build:viewer_build_cli \
        //papers_build:papers_build_cli //product:product
    python3 tests/second-class/run.py [--show]

The class is PLUGS's smart-plug draft (pin.json), with three stand-in limits (limits.json), no test rows (rows.json) and a
six-part test device (device.json). They are laid over a folder of links to this repository, so nothing here is changed and the class never
looks like one that this repository supports. steps.json holds the steps and what each one does today. The run fails
when a step does something else: when one that loaded stops loading, and also when one that stopped goes further,
because then steps.json has to say so. --show prints each step's own words.
"""
import json, os, pathlib, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent


def overlay(root):
    """A folder of links to the repository, with the test class's files in it."""
    held = {'requirements': ('specifications', 'limits')}
    for one in ROOT.iterdir():
        if one.name in ('.git', 'requirements', 'bench') or one.name.startswith('bazel-'):
            continue
        (root / one.name).symlink_to(one)
    for name in held:
        (root / name).mkdir()
        for one in (ROOT / name).iterdir():
            if one.name not in held[name]:
                (root / name / one.name).symlink_to(one)
        for inner in held[name]:
            (root / name / inner).mkdir()
            if (ROOT / name / inner).exists():
                for one in (ROOT / name / inner).iterdir():
                    (root / name / inner / one.name).symlink_to(one)
    # bench/spec.py finds the repository from its own place, so it has to stand here and not be a link.
    (root / 'bench').mkdir()
    for one in (ROOT / 'bench').iterdir():
        if one.name != 'spec.py':
            (root / 'bench' / one.name).symlink_to(one)
    shutil.copy(ROOT / 'bench' / 'spec.py', root / 'bench' / 'spec.py')
    for source, target in (('pin.json', 'requirements/specifications/smart-plug.json'), ('limits.json', 'requirements/limits/smart-plug.json'), ('rows.json', 'requirements/smart-plug.json')):
        place = root / target
        if place.is_symlink():
            place.unlink()
        shutil.copy(HERE / source, place)


def main():
    show = '--show' in sys.argv
    plan = json.loads((HERE / 'steps.json').read_text())
    with tempfile.TemporaryDirectory() as folder:
        root, out = pathlib.Path(folder) / 'root', pathlib.Path(folder) / 'out'
        root.mkdir()
        out.mkdir()
        overlay(root)
        design = root / 'smart-plug-test.json'
        shutil.copy(HERE / 'device.json', design)
        words = {'{root}': str(root), '{design}': str(design), '{composed}': str(out / 'device.json'), '{out}': str(out), '{bin}': str(ROOT / 'bazel-bin')}
        around = dict(os.environ, KIRCHHOFF_ROOT=str(root))
        around.setdefault('PLUGS_REPOSITORY', str(ROOT.parent / 'plugs'))

        def chain(steps):
            found = []
            for step in steps:
                line = []
                for word in step['run']:
                    for key, value in words.items():
                        word = word.replace(key, value)
                    line.append(word)
                ran = subprocess.run(line, cwd=root, env=around, capture_output=True, text=True)
                said = ran.stdout + ran.stderr
                right = (ran.returncode == 0) == step['loads'] and step['says'] in said
                found.append((step, ran.returncode, said, right))
            return found

        with ThreadPoolExecutor(4) as pool:
            chains = list(pool.map(chain, plan['chains']))
    changed = 0
    for step, code, said, right in (one for found in chains for one in found):
        lines = [line for line in said.strip().splitlines() if line.strip()]
        print(f"{'as before' if right else 'CHANGED':10} {'loads' if code == 0 else 'stops':6} {step['step']:30} {lines[-1][:150] if lines else ''}")
        if show:
            print('\n'.join('    ' + line for line in lines[:20]))
        changed += not right
    print(f"{changed} steps differ from tests/second-class/steps.json" if changed else 'each step did what tests/second-class/steps.json says')
    return 1 if changed else 0


if __name__ == '__main__':
    sys.exit(main())
