#!/usr/bin/env python3
"""Carries the micro-inverter through every station, in order, and ends in the verdict on the trip.

    python3 tests/carry.py TWIN OUT [--quick]

TWIN is the built program, and OUT an empty folder. Two steps are not a part of the twin. Rust's compiler makes the
firmware for the chip, and ngspice solves the circuit: `spice.py` runs it in a container between the stations. In the trip
station and the circuit check, the firmware on the chip's model gives every order. The exit code is 0 only if every station
passes. With --quick the trip station runs a tenth of its islands.
"""
import concurrent.futures, json, pathlib, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'bench'))
import spec

# The design with the specification's rules beside it: the twin reads its limits from the file it is given.
DESIGN = HERE.parent / 'devices' / 'micro-inverter.json'
# The run's last word: tests/run.json's `carry.verdict`. Its headline names a limit, which the limits file gives.
VERDICT = json.loads((HERE / 'run.json').read_text())['carry']['verdict']


def main():
    twin, out = str(pathlib.Path(sys.argv[1]).resolve()), pathlib.Path(sys.argv[2]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    DEVICE = spec.composed_path(DESIGN, out)
    quick = '--quick' in sys.argv
    circuit, firmware = out / 'circuit', out / 'firmware'
    results = []

    def visit(name, folder=out, title=None, chip=True, profile=None):
        began = time.time()
        device = f'{DEVICE}:{profile}' if profile else str(DEVICE)
        done = subprocess.run([twin, device, name, str(folder), *([str(firmware)] if chip else [])], capture_output=True, text=True)
        said = (done.stdout + done.stderr).strip()
        (folder if profile else out).joinpath(f'{name}.txt').write_text(said + '\n')
        if title:
            results.append((title, done.returncode, time.time() - began))
            print(f"{'PASS' if done.returncode == 0 else 'FAIL'}  {title:22} {time.time() - began:6.0f} s", flush=True)
        elif done.returncode:
            results.append((name, done.returncode, time.time() - began))
            print(f'FAIL  {name}: {said[-300:]}', flush=True)

    def spice(folder):
        began = time.time()
        subprocess.run([sys.executable, str(HERE / 'spice.py'), str(folder)], check=True, capture_output=True)
        print(f'      (ngspice, outside    {time.time() - began:6.0f} s)', flush=True)

    visit('schematic', title='schematic')
    made = subprocess.run([sys.executable, str(HERE.parent / 'firmware' / 'build.py'), twin, str(firmware)], capture_output=True, text=True)
    if made.returncode:
        raise SystemExit(f'the firmware does not build: {made.stderr[-2000:]}')
    print(f'      (firmware, outside   {made.stdout.strip()})', flush=True)

    def on_the_chip():
        visit('firmware', title='firmware')
        visit('trip-quick' if quick else 'trip', title='trip, in the rig')
        circuit.mkdir(exist_ok=True)
        (circuit / 'worst-island.json').write_text((out / 'worst-island.json').read_text())
        visit('circuit-decks', circuit)
        spice(circuit)
        visit('circuit', circuit, 'circuit, by ngspice')
        for name in ('losses.json', 'losses-clamp.json'):
            (out / name).write_text((circuit / name).read_text())

    def as_compiled():
        # These run the control code as it is compiled for this computer. On the chip's model, the ramp alone would take hours.
        for name, title in (('relay', 'relays'), ('jump', 'voltage jumps'), ('sun', 'sun and ramp'), ('house', 'harder houses'), ('wave', 'shape of the current')):
            visit(name + '-quick' if quick else name, title=title, chip=False)

    def on_the_board():
        visit('board', title='board')
        visit('factory', title='factory files')

    def by_profile(name):
        # Each settings profile the program carries, judged by its own utility's rules. Findings carry the profile's name,
        # such as trip-hydro-quebec. The trip here is a tenth of the full one, which the first profile gets above.
        folder = out / 'profiles' / name
        folder.mkdir(parents=True, exist_ok=True)
        visit('firmware', folder, f'firmware, {name}', profile=name)
        visit('trip-quick', folder, f'trip, {name}', profile=name)
        for station in ('relay', 'jump', 'house'):
            visit(station + '-quick' if quick else station, folder, f'{station}, {name}', chip=False, profile=name)
        for station in ('trip-deep-short', 'trip-deep-motor-short'):
            visit(station, folder, f'{station}, {name}', chip=False, profile=name)

    profiles = spec.default(False).order

    # None of the three needs anything of the others, so they run beside each other.
    with concurrent.futures.ThreadPoolExecutor() as side:
        for done in [side.submit(one) for one in (on_the_chip, as_compiled, on_the_board)] + [side.submit(by_profile, name) for name in profiles]:
            done.result()
    visit('heat', title='heat')
    visit('heat-deck')
    spice(out / 'heat')
    visit('heat-answer', title='heat, by ngspice')
    failed = [title for title, code, _ in results if code]
    asked = lambda step: step.get('quick', step['twin']) if quick else step['twin']
    trip = (out / f"{asked(VERDICT['first_line_of'])}.txt").read_text().splitlines()[0]
    isle = next((line.strip() for line in (out / f"{asked(VERDICT['line_of'])}.txt").read_text().splitlines() if VERDICT['line_with'] in line), '')
    headline = VERDICT['headline'].replace('{limit}', format(spec.default(False).limit(VERDICT['limit']), 'g'))
    print(f"\n{headline}: {'FAIL in ' + ', '.join(failed) if failed else 'PASS'}\n  {trip}\n  {isle}")
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
