#!/usr/bin/env python3
"""Plants faults in the control code, one at a time, and looks whether a proof or a station refuses them.

    python3 tests/control.py OUT [PART OF A NAME ...]

Each one is a change to a file of control/src, in a copy of this repository in the folder OUT. A file named with its folder,
such as `specs/Lib.antt`, is one of control/ instead: a fault that changes the specification and the code alike, so that the
code still keeps its contract, and only the promises that the specification makes can refuse it. The copy's twin is built
without proofs, so that the stations get to see code that a proof would have stopped, and the control crate's proofs are tried by
themselves. Then the quick stations run with the compiled control code, and no chip. A fault counts as found if a proof or a station
refuses it, and the stations after the first one that does aren't asked. The sound changes have to pass them all. The exit code is 0 only if nothing was missed and nothing sound refused.

BAZEL names the program to run for Bazel, and BAZEL_FLAGS adds options to each of its builds, such as a disk cache.
"""
import json, os, pathlib, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
STATIONS = ['relay-quick', 'jump-quick', 'sun-quick', 'wave-quick', 'house-quick', 'trip-quick']

FAULTS = [
    ('the contacts stay closed after a trip', [
        ('wave.rt', 'run: false, duty: 0, bridge: false, positive, first: false, second: false', 'run: false, duty: 0, bridge: false, positive, first: true, second: true')]),
    ('the check for a welded line contact always says good', [
        ('relay.rt', 'if filled {\n                    self.stick(Flaw::LineWelded);', 'if false {\n                    self.stick(Flaw::LineWelded);')]),
    ('the check for a welded neutral contact always says good', [
        ('relay.rt', 'if filled {\n                    self.stick(Flaw::NeutralWelded);', 'if false {\n                    self.stick(Flaw::NeutralWelded);')]),
    ('a contact that never closes not noticed', [
        ('relay.rt', 'if filled {\n                        self.step = Step::Feed;', 'if true {\n                        self.step = Step::Feed;')]),
    ('the contacts ordered at the crossing, and not before it', [
        ('relay.rt', 'half - takes\n', 'half\n'), ('relay.rt', '.saturating_sub(takes)', '.saturating_sub(half)')]),
    ('a ramp that jumps to full after five seconds', [('wave.rt', 'if set.ramp <= self.risen { 65536 }', 'if 600 <= self.risen { 65536 }')]),
    ('no new ramp after a trip', [
        ('wave.rt', 'self.steady_down = 0;\n            self.risen = 0;\n            self.share = 0;\n            self.track', 'self.steady_down = 0;\n            self.share = 0;\n            self.track'),
        ('wave.rt', 'self.steady_down = 0;\n            self.risen = 0;\n            self.share = 0;\n            return', 'self.steady_down = 0;\n            self.share = 0;\n            return')]),
    ('the jump check with the wrong sign', [('wave.rt', 'set.bounds.mains <= size ||', 'size <= set.bounds.mains ||')]),
    ('the jump check looks at one half of the cycle only', [('wave.rt', 'set.bounds.mains <= size ||', 'volts > 0 && set.bounds.mains <= size ||')]),
    ('the jump check never looks at the link', [('wave.rt', ' || self.risen > 0 && !self.guard.paused && set.bounds.link <= link;', ';')]),
    ('the jump check adds up ticks that are not in a row', [('jump.rt', '            self.run = 0;\n', '')]),
    ('no pause when the voltage stands over the second bound', [('jump.rt', 'if held { 0 } else { duty }', 'duty')]),
    ('power comes back before a half-cycle was good', [('wave.rt', 'if let Class::Good = class {\n            self.held = false;\n        }', 'self.held = false;')]),
    ('power goes on after a half-cycle with no crossing', [('wave.rt', '        if !crossed {\n            self.held = true;\n        }\n', '')]),
    ('a second time over the second bound does not stop it', [('wave.rt', ' || again {', ' {')]),
    ('a tracker that runs away from the best point', [('track.rt', 'if grew < self.drift {', 'if self.drift < grew {')]),
    ('a tracker that does not fold back when the sun goes', [('track.rt', 'if set.gain == 0 || low <= volts {', 'if set.gain == 0 || low <= volts || true {')]),
    ('a tracker that goes over its ceiling', [('track.rt', 'self.forget(set);\n            return ceiling;', 'self.forget(set);\n            return share;')]),
    ('the two sides of the current driven apart', [
        ('wave.rt', 'let next = if down < up { now.saturating_add(step) } else { now.saturating_sub(step) };', 'let next = if down < up { now.saturating_sub(step) } else { now.saturating_add(step) };')]),
    ('the current does not fall with the voltage', [('wave.rt', 'if cut > 0 && most < self.peak {', 'if cut > 0 && most < self.peak && false {')]),
    ('no try after the voltage rises', [('wave.rt', '&& set.try_free < away {', '&& set.try_free < away && false {')]),
    ('a try that never ends', [('wave.rt', 'self.tries -= 1;', '')]),
    ('no question when the frequency drifts', [('wave.rt', 'set.drift < self.lag.unsigned_abs() {', 'set.drift < self.lag.unsigned_abs() && false {')]),
    ('a drift of the frequency alone stops it', [('wave.rt', 'if 3 <= self.grown || 4 <= self.stayed {', 'if true {')]),
    ('a question that never ends', [('wave.rt', 'self.asking -= 1;', '')]),
    ('the answer to a question never counts', [('wave.rt', 'if 3 <= self.grown || 4 <= self.stayed {', 'if false {')]),
    ('cycles that stay longer during a question never count', [('wave.rt', 'if 3 <= self.grown || 4 <= self.stayed {', 'if 3 <= self.grown {')]),
    ('cycles that stay longer are held against the last cycle alone', [('wave.rt', 'self.first_cycle = if high < low { low } else { high };', 'self.first_cycle = cycle;')]),
    ('the finer time of a crossing with the wrong sign', [('wave.rt', 'middle.saturating_sub(past)', 'middle.saturating_add(past)')]),
    ('each side held against the other one', [('wave.rt', 'let steady = if self.positive { self.steady_up }', 'let steady = if !self.positive { self.steady_up }')]),
    ('the resting points of the two pins taken as equal', [('wave.rt', 'apart.saturating_sub(self.apart / 256)', 'apart')]),
    # The specification changed with the code, so that `take` still keeps its contract. Only the guard's promises can refuse
    # these. Neither profile that the stations run here pauses, so no station sees them.
    ('a pause starts a tripped guard again, in the specification too', [
        ('guard.rt', '        } else {\n            self.near += 1;\n        }\n    }\n}', '        } else {\n            self.near += 1;\n            if pause {\n                self.tripped = false;\n            }\n        }\n    }\n}'),
        ('specs/Lib.antt', '  tripped = cond (leb most g.near) true g.tripped;', '  tripped = cond (leb most g.near) true (cond pause false g.tripped);')]),
    ('a pause begins the count of readings anew, in the specification too', [
        ('guard.rt', '        self.paused = pause;\n        self.far = 0;\n        self.good = 0;\n        if most <= self.near {\n            self.tripped = true;\n        } else {',
         '        let fresh = pause && !self.paused;\n        self.paused = pause;\n        self.far = 0;\n        self.good = 0;\n        if most <= self.near {\n            self.tripped = true;\n        } else if fresh {\n            self.near = 1;\n        } else {'),
        ('specs/Lib.antt', '  near = cond (leb most g.near) g.near (g.near + 1);', '  near = cond (leb most g.near) g.near (cond pause (cond g.paused (g.near + 1) 1) (g.near + 1));')]),
]

SOUND = [
    ('the tracker looks the other way first', [('track.rt', 'moved: false, up: false }', 'moved: false, up: true }')]),
    ('the program waits a little longer before it aims', [('relay.rt', 'self.go(Step::Aim, set.open);', 'self.go(Step::Aim, set.open.saturating_add(200));')]),
    ('a jump counts from a strictly greater voltage', [('wave.rt', 'set.bounds.mains <= size ||', 'set.bounds.mains < size ||')]),
    ('the pause begins from a strictly greater voltage', [('wave.rt', 'set.bounds.top <= size', 'set.bounds.top < size')]),
    ('the fold leaves a tenth, and not an eighth', [('track.rt', 'share / 8', 'share / 10')]),
    ('a cycle that stays longer counts from a strictly greater one', [('wave.rt', 'self.first_cycle.saturating_add(over) < cycle', 'self.first_cycle.saturating_add(over) <= cycle')]),
]


# What the code refuses as it is, with its figure. Only another finding counts against a change, or the same one if it's worse by
# more than a quarter.
KNOWN = {}


def figure(line):
    """The figure that a finding ends with, or 0."""
    found = re.search(r': ([0-9.]+) \S+ \(at most', line)
    return float(found.group(1)) if found else 0.0


def bazel(repository, command, *words):
    flags = os.environ.get('BAZEL_FLAGS', '').split()
    return subprocess.run([os.environ.get('BAZEL', 'bazel'), command, *flags, *words], cwd=repository, capture_output=True, text=True)


def trial(repository, out, name, edits, faulty=False):
    """What refuses this change: the proofs, or the first station that does."""
    for folder in ('src', 'specs'):
        shutil.rmtree(repository / 'control' / folder)
        shutil.copytree(out / 'as-it-is' / folder, repository / 'control' / folder)
    for file, old, new in edits:
        path = repository / 'control' / (file if '/' in file else 'src/' + file)
        text = path.read_text()
        if text.count(old) != 1:
            raise SystemExit(f'{name}: the text to change stands there {text.count(old)} times: {old[:60]}')
        path.write_text(text.replace(old, new))
    refused = []
    if not edits:
        KNOWN.clear()
    proof = bazel(repository, 'run', '//control:control.dev')
    said = [line for line in (proof.stdout + proof.stderr).splitlines() if line.startswith('error')]
    if said:
        refused.append('proof: ' + said[0][:110])
    made = bazel(repository, 'build', '//twin')
    if made.returncode:
        raise SystemExit(f'{name}: the changed program does not compile, which shows nothing\n{made.stderr[-2000:]}')
    for station in STATIONS:
        done = subprocess.run([str(repository / 'bazel-bin' / 'twin' / 'twin'), str(out / 'device.json'), station, str(out / 'stations')], capture_output=True, text=True)
        if done.returncode:
            lines = [line.strip() for line in (done.stdout + done.stderr).splitlines()]
            why = [line for line in lines if line.startswith(('FAILS', 'fault:', 'twin:'))] or lines or ['it stopped']
            # What the station says of a finding, without its figures.
            kinds = [re.sub(r'[0-9.]+', '', line.split(':')[0]) for line in why]
            if not edits:
                KNOWN.update(((station, kind), figure(line)) for line, kind in zip(why, kinds))
            new = [line for line, kind in zip(why, kinds) if (station, kind) not in KNOWN or figure(line) > 1.25 * KNOWN[station, kind] > 0]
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
    shutil.copytree(ROOT, repository, ignore=shutil.ignore_patterns('.git', 'bazel-*', 'results', 'runs', 'bench'))
    # What each change starts from, whatever happens to this repository meanwhile.
    shutil.rmtree(out / 'as-it-is', ignore_errors=True)
    for folder in ('src', 'specs'):
        shutil.copytree(repository / 'control' / folder, out / 'as-it-is' / folder)
    sys.path.insert(0, str(ROOT / 'bench'))
    import spec
    (out / 'device.json').write_text(json.dumps(spec.composed_data(json.loads((ROOT / 'devices' / 'micro-inverter.json').read_text())), indent=2, ensure_ascii=False) + '\n')
    # The copy finds Rattle where this repository does.
    if not (out / 'rattle').exists():
        (out / 'rattle').symlink_to((ROOT.parent / 'rattle').resolve())
    rules = repository / 'twin' / 'BUILD.bazel'
    rules.write_text(rules.read_text().replace('    o3 = True,\n', '    o3 = True,\n    proved = False,\n'))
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
