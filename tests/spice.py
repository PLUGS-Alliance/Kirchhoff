"""Has ngspice solve every deck in a folder. ngspice is not a part of the twin: it runs in a container with no network,
from KiCad's own image, and the twin judges what it answers.

usage: python3 tests/spice.py FOLDER
"""
import concurrent.futures, json, os, pathlib, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
# KiCad's image, and how many decks are solved at once: engine/engine.json's solver, and tests/run.json's spice.
SPICE = json.loads((HERE / 'run.json').read_text())['spice']
IMAGE = json.loads((HERE.parent / SPICE['solver']).read_text())['adapters']['solver']['image']


def solve(deck):
    began = time.time()
    folder = deck.parent.resolve()
    done = subprocess.run(
        ['docker', 'run', '--rm', '--network', 'none', '--user', f'{os.getuid()}:{os.getgid()}', '-e', 'HOME=/tmp',
         '-v', f'{HERE}:/code:ro', '-v', f'{folder}:/work', '-w', '/work', IMAGE,
         'python3', '/code/spice_inside.py', deck.name, deck.stem + '.raw'],
        capture_output=True, text=True)
    raw = deck.with_suffix('.raw')
    size = raw.stat().st_size if raw.exists() else 0
    return deck, time.time() - began, size, (done.stdout + done.stderr).strip()


def main():
    folder = pathlib.Path(sys.argv[1])
    decks = sorted(folder.glob('**/*.cir'))
    bad = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=SPICE['workers']) as pool:
        for deck, took, size, said in pool.map(solve, decks):
            print(f'{deck.relative_to(folder)}: {took:.0f} s, {size / 1e6:.1f} MB' + (f'\n{said[:2000]}' if said else ''))
            bad += size == 0
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
