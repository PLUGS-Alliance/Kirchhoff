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
isn't a miss by the proofs, and it is why tests/score.py is there.
"""
import os, re, shutil, subprocess, sys, tempfile

PCB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUGS = [
 ('board','space.rt','a pad’s radius left out of the distance','spacing(near, a_kind, b_kind) as u64 + a.radius as u64 + b.radius as u64','spacing(near, a_kind, b_kind) as u64 + a.radius as u64'),
 ('board','space.rt','the last earlier item never compared','        while j < i {','        while j + 1 < i {'),
 ('board','space.rt','the far edge of the board not checked','a.core.x1 + off <= width && ',''),
 ('board','space.rt','distance through the board forgotten','if !see_through(a_kind, b_kind) && !same_face(a, b)','if !same_face(a, b)'),
 ('board','current.rt','a fuse that leads out of the area not counted','if is_in(area, fuse.b) { 0 } else { fuse.milliamps }','0'),
 ('board','current.rt','15 A allowed on 3 mm','return Some(4140000);','return Some(3000000);'),
 ('board','current.rt','two ways in for the mains not noticed','one_in(&flat.sources, area) && ',''),
 ('board','current.rt','links not looked at','return leads_to(&flat.returns, &flat.links, area);','return true;'),
 ('board','current.rt','the fuses added up for another net','        net += 1;\n    }\n    Ok(limits)','        net += 2;\n    }\n    Ok(limits)'),
 ('board','route.rt','a narrow joint taken as wide enough',' && wide <= long)',')'),
 ('board','route.rt','pads that the copper doesn’t join let through',' && lead[i] != lead[j]',' && lead[i] != lead[j] && i < 100'),
 ('board','route.rt','a pin without a pad let through','if !has_pad(&flat.items, k)','if !has_pad(&flat.items, k) && k != 7'),
 ('board','route.rt','thin copper let through','if has < LEAST_WIDTH || has < needs','if has < LEAST_WIDTH'),
 ('board','route.rt','a via on a fused net let through','if needs != 0 && item.front && item.back','if needs > 4000000 && item.front && item.back'),
 ('board','route.rt','the check for loose copper never called','    check_loose(&flat.items, &lands)?;\n',''),
 ('board','route.rt','two items joined whose nets differ','if a.net != b.net || !same_face(a, b)','if !same_face(a, b)'),
 ('board','space.rt','two nets that stand on nothing taken as together','stand != 0 && stand ==','stand =='),
 ('board','class.rt','less insulation between nets that stand together','if together && !see_through(a, b)','if together'),
 ('board','current.rt','a stated current forgotten','limits.push(larger(fused, stated_of(flat, net)))','limits.push(fused)'),
 ('board','route.rt','a large current let through any pad','    a.pin == 0 || wide <= narrow(&a.inner)','    true'),
 ('board','route.rt','a pad taken as broad by its longer side','    a.pin == 0 || wide <= narrow(&a.inner)','    a.pin == 0 || wide <= a.inner.x1 - a.inner.x0'),
 ('board','route.rt','one of two pads not looked at','bears(a, wide) && bears(b, wide) && wide <= long','bears(a, wide) && wide <= long'),
 ('circuit','volts.rt','the two roundings swapped','high_in += most * above','high_in += least * above'),
 ('circuit','volts.rt','a conductance rounded down','(ONE - 1) / least + 1','ONE / least'),
 ('circuit','volts.rt','a tie taken as settled','high_in + here.feed as u128 * 1000000000000 < high_out','high_in + here.feed as u128 * 1000000000000 <= high_out'),
 ('circuit','volts.rt','the heat put into a place forgotten','high_in + here.feed as u128 * 1000000000000 <','high_in <'),
 ('circuit','volts.rt','too high a voltage let through','        if r.high as u64 + (ground.low as u64) < net.high as u64 + 1000000000 {\n            return Err(Strain::TooHigh(k));\n        }\n',''),
 ('circuit','wiring.rt','a supply that doesn’t count as a driver','Role::PowerOut => true,\n        Role::Return => false,\n        Role::Passive => false,\n        Role::Unused => false,\n    }\n}\n\n/// Whether a pin asks','Role::PowerOut => false,\n        Role::Return => false,\n        Role::Passive => false,\n        Role::Unused => false,\n    }\n}\n\n/// Whether a pin asks'),
 ('circuit','wiring.rt','a part that bridges the insulation let through','if wiring.insulated[m] != wiring.insulated[n]','if wiring.insulated[m] && !wiring.insulated[n]'),
 ('circuit','wiring.rt','an input that nothing speaks to let through','    check_need(&wiring, Need::Spoken)?;\n',''),
 ('circuit','wiring.rt','a level passed on through any part','if carries(need, pass.through)','if carries(Need::Set, pass.through)'),
]
HARMLESS = [
 ('board','space.rt','a sum the other way round','let off = least + a.radius;','let off = a.radius + least;'),
 ('board','space.rt','a comparison the other way round','if a.net != b.net && !apart(','if b.net != a.net && !apart('),
 ('board','space.rt','the four edges in another order','off <= a.core.x0 && off <= a.core.y0 &&','off <= a.core.y0 && off <= a.core.x0 &&'),
 ('board','current.rt','a sum written out','sum += adds(area, &fuses[k]) as u64;','sum = adds(area, &fuses[k]) as u64 + sum;'),
 ('board','current.rt','the steps of a search renamed','    let mut k = 0;\n    while k < nets.len() {\n        if nets[k] == net {\n            return true;\n        }\n        k += 1;\n    }','    let mut at = 0;\n    while at < nets.len() {\n        if nets[at] == net {\n            return true;\n        }\n        at += 1;\n    }'),
 ('board','route.rt','two limits in the other order','if has < LEAST_WIDTH || has < needs','if has < needs || has < LEAST_WIDTH'),
 ('board','route.rt','the test for a via in another order','if needs != 0 && item.front && item.back','if item.front && item.back && needs != 0'),
 ('board','route.rt','the pad’s breadth looked at first','    a.pin == 0 || wide <= narrow(&a.inner)','    wide <= narrow(&a.inner) || a.pin == 0'),
 ('circuit','volts.rt','the two sides in the other order','high_in + here.feed as u128 * 1000000000000 < high_out && low_out < low_in','low_out < low_in && high_in + here.feed as u128 * 1000000000000 < high_out'),
 ('circuit','volts.rt','a product the other way round','high_in += most * above(there.high, here.high) as u128;','high_in += above(there.high, here.high) as u128 * most;'),
 ('circuit','volts.rt','a limit the other way round','if MOST_RESISTORS < resistors.len()','if resistors.len() > MOST_RESISTORS'),
 ('circuit','wiring.rt','two pins in the other order','(clash(&a, &b) || clash(&b, &a))','(clash(&b, &a) || clash(&a, &b))'),
 ('circuit','wiring.rt','two nets in the other order','if wiring.insulated[m] != wiring.insulated[n]','if wiring.insulated[n] != wiring.insulated[m]'),
]
TOO_STRICT = [
 ('board','space.rt','no copper is ever far enough apart','if a.net != b.net && !apart(a, b, near, flat.nets[a.net], flat.nets[b.net])','if a.net != b.net || !apart(a, b, near, flat.nets[a.net], flat.nets[b.net])'),
 ('board','route.rt','every board with copper is refused a release','    let flat = draft.into_flat();\n','    let flat = draft.into_flat();\n    if flat.items.len() > 0 {\n        return Err(Fault::NoSource);\n    }\n'),
 ('board','current.rt','15 A needs 5.14 mm','return Some(4140000);','return Some(5140000);'),
 ('circuit','wiring.rt','every schematic with a pin is refused','    check_places(&wiring)?;\n','    check_places(&wiring)?;\n    if wiring.terminals.len() > 0 {\n        return Err(Flaw::NoNet(0));\n    }\n'),
]
SETS = [('bugs', BUGS), ('harmless changes', HARMLESS), ('checkers that are too strict', TOO_STRICT)]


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
        for crate in ('board', 'circuit'):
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
    missed, alarms = len(BUGS) - refused('bugs'), refused('harmless changes')
    print('%d bugs missed, %d false alarms, score %.3f' % (missed, alarms, max(0, 1 - missed / len(BUGS) - alarms / len(HARMLESS))))
    broken = any('BROKEN' in verdicts for verdicts in count.values())
    sys.exit(1 if missed or broken else 0)

main()
