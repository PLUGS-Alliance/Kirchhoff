"""Changes one thing at a time in a copy of the two proved crates, and looks whether Rattle refuses the right changes.

    bazel build //board:board.dev //circuit:circuit.dev
    python3 tests/planted.py

Each crate has to pass as it is first. Then a bug can be refused in two ways:

  no proof     a goal that the prover settled by itself has no proof now
  proof fails  a proof that we wrote is no proof of the changed code

A bug that only breaks the code, so that it doesn't compile, shows nothing about the proofs. That is a fault of this
test, and it says BROKEN. It is the trial that runs, in seconds, and not the build that gives the verdict.

To refuse every bug says little by itself, because a prover that refused every change would do the same. So there are
harmless changes too, which leave what the code does as it was. One that is refused is a false alarm. It costs somebody
a proof to mend, and no safety. The score is 1, less the share of bugs missed, less the share of false alarms.

Last come checkers that refuse good boards. The proofs let them through, because they only say what a pass means. That
isn't a miss by the proofs, and it is why the score sets in server_tests/ are there.
"""
import json, os, re, shutil, subprocess, sys, tempfile

PCB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# The crates, and the changes of each set with what a refusal in it counts as: tests/proof-faults.json.
with open(os.path.join(PCB, 'tests', 'proof-faults.json'), encoding='utf-8') as file:
    PLAN = json.load(file)
CRATES = PLAN['crates']
SETS = [(one['title'], [tuple(change[key] for key in ('crate', 'file', 'name', 'old', 'new')) for change in one['changes']]) for one in PLAN['sets']]
MISSED = next(one['title'] for one in PLAN['sets'] if one['counts'] == 'missed')
ALARMS = next(one['title'] for one in PLAN['sets'] if one['counts'] == 'false alarm')
BUGS = dict(SETS)[MISSED]
HARMLESS = dict(SETS)[ALARMS]


def copy(crate, into):
    """The files that `bazel run //CRATE:CRATE.dev` reads: ours copied, the toolchain's linked."""
    made = os.path.join(PCB, 'bazel-bin', crate, crate + '.dev')
    os.mkdir(into)
    for entry in os.listdir(made + '.runfiles'):
        source = os.path.join(made + '.runfiles', entry)
        if entry == '_main': shutil.copytree(source, os.path.join(into, entry))
        elif os.path.isdir(source): os.symlink(os.path.realpath(source), os.path.join(into, entry))
    shutil.copy(made, os.path.join(into, 'trial'))

def trial(into):
    env = dict(os.environ, RATTLE_DEV_STATE=os.path.join(into, 'state'))
    run = subprocess.run(['bash', '../trial'], cwd=os.path.join(into, '_main'), env=env, capture_output=True, text=True)
    return run.returncode == 0, run.stdout + run.stderr

def judge(crate, passes, said):
    if passes: return 'passes', ''
    goals = re.findall(r'^error: `([^`]+)` has goals', said, re.M)
    if goals: return 'no proof', ', '.join(goals)
    places = re.findall(r'^ *--> (\S+?):(\d+)', said, re.M)
    if places and all(file.startswith(crate + '/proofs/') for file, line in places):
        return 'proof fails', ', '.join('%s:%s' % place for place in places)
    return 'BROKEN', said[:400]

def main():
    count = {title: {} for title, _ in SETS}
    with tempfile.TemporaryDirectory() as root:
        for crate in CRATES:
            into = os.path.join(root, crate)
            copy(crate, into)
            passes, said = trial(into)
            if not passes: sys.exit('%s does not pass as it is, so nothing here would mean a thing:\n%s' % (crate, said[:3000]))
            print('%s passes as it is' % crate, flush=True)
            for title, changes in SETS:
                print('  %s' % title)
                for its, file, name, old, new in changes:
                    if its != crate: continue
                    path = os.path.join(into, '_main', crate, 'src', file)
                    good = open(path).read()
                    if good.count(old) != 1: sys.exit('%s: the line to change is there %d times' % (name, good.count(old)))
                    os.chmod(path, 0o644)
                    with open(path, 'w') as out: out.write(good.replace(old, new))
                    passes, said = trial(into)
                    with open(path, 'w') as out: out.write(good)
                    verdict, where = judge(crate, passes, said)
                    count[title][verdict] = count[title].get(verdict, 0) + 1
                    print('    %-11s  %-50s %s' % (verdict, name, where), flush=True)
    for title, changes in SETS:
        print('%d %s: %s' % (len(changes), title, ', '.join('%d %s' % (n, verdict) for verdict, n in sorted(count[title].items()))))
    refused = lambda title: count[title].get('no proof', 0) + count[title].get('proof fails', 0)
    missed, alarms = len(BUGS) - refused(MISSED), refused(ALARMS)
    print('%d bugs missed, %d false alarms, score %.3f' % (missed, alarms, max(0, 1 - missed / len(BUGS) - alarms / len(HARMLESS))))
    broken = any('BROKEN' in verdicts for verdicts in count.values())
    sys.exit(1 if missed or broken else 0)

main()
