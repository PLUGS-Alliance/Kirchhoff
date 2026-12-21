"""What went wrong in this harness before, kept from going wrong again. No simulation, a few seconds.

    python3 bench/test.py
"""
import copy, json, math, pathlib, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE / 'faults')]
import complete, family, faults, stations, score, scorecard, small
from deck import Circuit, si

REFERENCE = json.loads((HERE / 'reference.json').read_text())
DEVICE = json.loads((HERE.parent / 'devices' / 'micro-inverter.json').read_text())


def renamed(hand_in, names):
    """The same hand-in with other names for its parts."""
    other = copy.deepcopy(hand_in)
    other['parts'] = {names.get(ref, ref): part for ref, part in other['parts'].items()}
    return other


def units():
    assert abs(si('-700 um') + 700e-6) < 1e-12 and si('4.7 uF') == 4.7e-6 and si('15 ms') == 0.015
    try:
        si('12 parsecs')
    except ValueError:
        return
    raise AssertionError('a unit that nobody knows was taken for a figure')


def the_reference_is_whole():
    whole = complete.completeness(Circuit(family.build(REFERENCE)))
    assert whole['share'] == 1.0 and not whole['fails'], whole['missing']


def last_night_lacks_its_relays():
    whole = complete.completeness(Circuit(family.build(json.loads((HERE / 'last-night.json').read_text()))))
    assert any('contact' in name for name in whole['fails']), whole['fails']


def names_dont_matter():
    """A hand-in may use a name that the control board uses too. The twin reads a dot in a name as a path."""
    board = [ref[:-2] if ref.endswith('_B') else ref for ref in family.build(REFERENCE)['parts'] if ref not in REFERENCE['parts']]
    taken = dict(zip([ref for ref in REFERENCE['parts'] if ref.startswith('R')], [ref for ref in board if ref.startswith('R')]))
    built = family.build(renamed(REFERENCE, taken))
    assert len(built['parts']) == len(family.build(REFERENCE)['parts']) and not any('.' in ref for ref in built['parts'])


def a_fuse_in_each_line():
    """The trip station knows the neutral's relay by the terminal's net, so a fuse before it has to go."""
    hand_in = copy.deepcopy(REFERENCE)
    parts = hand_in['parts']
    parts['F9'] = {'type': parts['F1']['type'], 'pins': {'1': 'N', '2': 'NG'}}
    for ref in ('K2', 'RV1'):
        parts[ref]['pins'] = {pin: 'NG' if net == 'N' else net for pin, net in parts[ref]['pins'].items()}
    parts['K1']['pins']['C1'], parts['K1']['pins']['C2'] = parts['K1']['pins']['C2'], parts['K1']['pins']['C1']
    hand_in['sense']['neutral'] = 'NG'
    told = score.told_to_the_twin(family.build(hand_in))
    assert told['parts']['K1']['pins']['C1'] == 'L' and told['parts']['K2']['pins']['C1'] == 'N' and 'F9' not in told['parts']


def the_control_board_holds():
    got = small.small(Circuit(DEVICE), stations.finding, stations.station)
    assert got['verdict'] == 'pass', got['says']
    for edit in ({'op': 'remove', 'part': 'R9'}, {'op': 'remove', 'part': 'D9'}, {'op': 'value', 'part': 'R22', 'value': '200 mohm'}):
        broken = small.small(Circuit(faults.apply(DEVICE, [edit])), stations.finding, stations.station)
        assert broken['verdict'] == 'fail', edit


def two_switches_may_share_a_place():
    """A model put two switches beside each other at each place of the bridge, to keep them cool, and the harness refused to build it."""
    twice = json.loads((HERE / 'reference.json').read_text())
    for ref, part in list(twice['parts'].items()):
        if part['type'].startswith('fet-high'):
            twice['parts'][ref + 'X'] = copy.deepcopy(part)
    one, two = family.build(REFERENCE), family.build(twice)
    assert abs(si(one['filter']['bridge_resistance'][0]) / si(two['filter']['bridge_resistance'][0]) - 2) < 0.01


def a_planted_number_keeps_its_source():
    changed = faults.apply(DEVICE, [{'op': 'control', 'name': 'low_frequency', 'value': '55 Hz'}])
    assert changed['control']['low_frequency'] == ['55 Hz', *DEVICE['control']['low_frequency'][1:]]


def noise_has_a_margin():
    """A design that was 0.4 dB under the limit for noise had its margin told by a voltage far from its limit."""
    noise = {'station': 'noise', 'findings': [{'on': ['net:L'], 'what': 'noise over the limit', 'value': -0.4, 'limit': 0.0, 'unit': 'dB', 'sense': 'at most', 'holds': True}]}
    share, _ = score.least_margin([noise])
    assert abs(share - 0.045) < 0.001


def the_faults_that_got_through_once():
    """Every planted fault that the stations missed in three sets, and every sound change of them. No simulation: the rules of the control board alone."""
    for path in sorted((HERE.parent / 'results' / 'faults').glob('set-[123].json')):
        kept = json.loads(path.read_text())
        for row in kept['rows']:
            if row['sound'] or row['id'] in kept['missed']:
                got = small.small(Circuit(family.derive(faults.apply(DEVICE, row['edits']))), stations.finding, stations.station)
                broken = [f['what'] for f in got['findings'] if not f['holds']]
                assert bool(broken) != row['sound'], (path.name, row['id'], broken)


def a_part_on_the_controls_ground_is_in_the_deck():
    """C39 moved from HRET to GNDM, which a tie joins. The noise deck left it out, and refused a sound design."""
    from deck import Run, write
    moved = copy.deepcopy(DEVICE)
    moved['parts']['C39']['pins']['2'] = 'GNDM'
    decks = [write(Circuit(family.derive(device)), Run(stage='mean', stop=1 / 120), 'a run').text(2e-6, 0.01).split('\n') for device in (DEVICE, moved)]
    assert [row for row in decks[0] if 'c39' in row.lower()] == [row for row in decks[1] if 'c39' in row.lower()] != []


def the_scorecard_adds_up():
    """What each figure of merit adds has to multiply to the score that the run gave."""
    base = json.loads((HERE.parent / 'results/bench/reference.json').read_text())['figures']
    for path in (HERE.parent / 'results/bench').glob('*.json'):
        card = scorecard.design(path, base)
        whole = math.prod(m['adds'] for m in card['merits'])
        assert abs(whole - card['index']) < 0.001, (path.name, whole, card['index'])
        assert card['ranked'] == (card['score'] > 0) and card['ranked'] == (all(g['verdict'] == 'pass' for g in card['gates']) and not any(m['must'] for m in card['missing'])), path.name


def a_requirement_names_a_figure_that_is_there():
    """A requirement that points at nothing would look like one that holds."""
    found = json.loads((HERE.parent / 'results/micro-inverter/findings.json').read_text())['stations']
    for check in ({'station': 'nowhere'}, {'station': 'trip', 'what': 'a figure that was renamed'}, {'stage': 99, 'what': 'anything'},
                  {'stage': 5, 'check': 'teardown check', 'what': 'a figure that was renamed'}):
        try:
            scorecard.look_up(check, found)
        except SystemExit:
            continue
        raise AssertionError(f'{check} was found')
    worse = copy.deepcopy(found)
    next(f for r in worse if r['station'] == 'trip' for f in r['findings'] if f['what'] == 'longest island')['holds'] = False
    assert scorecard.look_up({'station': 'trip', 'what': 'longest island'}, worse)['holds'] is False


# Facts that were written in more than one place and are now written once (DATA-MODEL.md, "Facts written once"): each
# with its one home and the ways a second copy was written before. Results, prose and test fixtures may quote them.
ONCE = {
    'the files the stamp hashes as the graders': ('engine/engine.json', [r"""['"]stages/\*\.py['"]"""]),
    'which way each figure is better': ('engine/engine.json', [r"""(['"])loss\1\s*(:|=>)\s*(Ok\()?\s*(['"]less['"]|-1)"""]),
    'the clamp of a ratio': ('engine/engine.json', [r"""LEAST_RATIO|MOST_RATIO|(least|most)_ratio['"]?\s*:\s*\d"""]),
    'the circuit stations and their order': ('bench/circuit.json', [r"""['"]loads['"],\s*['"]surge['"],\s*['"]closing['"]""", r"""['"]small['"],\s*['"]broken['"]"""]),
    'the low line': ('bench/circuit.json', [r"""(low_line|low_mains)['"]?\s*:\s*\d""", r"""voltage[^\n]{0,40}\*\s*0\.9\b"""]),
    'the fields every stamp must have': ('engine/engine.json', [r"""['"]specification['"],\s*['"]tests['"],\s*['"]bench['"],\s*['"]pool['"]"""]),
    'the folders of the pool': ('engine/engine.json', [r"""['"]bench/faults['"],\s*['"]results/faults['"]"""]),
    # Added on 21 December 2026 (DATA-MODEL.md, "Facts written once", the second pass).
    'where the limits file is': (('bench/spec.py', 'spec/pinned/src/lib.rs'), [r"""requirements/limits/\{""", r"""['"]requirements['"]\s*/\s*['"]limits['"]"""]),
    'the trip time in the full run\'s headline': ('requirements/limits/micro-inverter.json', [r"""['"]island['"]:\s*\[\s*['"]160 ms""", r"""0\.16 s trip"""]),
    'the start charge of a drive in the house': ('devices/micro-inverter.json', [r"""['"]drive_start['"]""", r"""\bvolts \* 0\.9\b"""]),
    'the twin\'s program': ('engine/engine.json', [r"""['"]program['"]:\s*['"]bazel-bin/twin/twin['"]""", r"""(ROOT|parent|root)\b[^\n]{0,8}['"]bazel-bin/twin/twin['"]"""]),
    'how much of the twin\'s words are kept': ('engine/engine.json', [r"""['"]keep_said['"]:\s*400""", r"""['"]says['"]: said\[:400\]""", r"""\]\[0\]\[:300\]"""]),
    'the highest and lowest good mains and the wait, in the control board\'s rules': ('requirements/limits/micro-inverter.json', [
        r"""['"]high_voltage['"]:\s*\[\s*['"]110 %""", r"""\*\s*1\.1\s*\*\s*(math\.sqrt|2\.0f64)""", r"""\*\s*1\.1\s*$""", r"""\(0\.88\s*\*""",
        r"""\(H10\)['"]\)?,[^\n]*\b300\.0\b"""]),
    'the mains\' frequency, in the control board\'s rules': ('devices/micro-inverter.json', [
        r"""['"]frequency['"]:\s*\[['"]60 Hz""", r"""(math\.pi|PI) \* 60(\.0)? \* (late|si\()""", r"""1\.5e-3 / 120\b"""]),
    'the rules in stage 8\'s words': ('requirements/limits/micro-inverter.json', [
        r"""['"]wait['"]:\s*\[\s*['"]300 s""", r"""under 300 s \(H1""", r"""over 20 % \(H1\)""", r"""more than 20 % in 1 s"""]),
    # Added on 21 December 2026 (DATA-MODEL.md, "Names of this device in the gates", the third pass). Each home's pattern
    # is its JSON, in double quotes; the others match the Rattle code's ways of writing a name. The Python twins
    # (bench/complete.py, bench/small.py) keep their copies, in single quotes, until they go; the twin has its own.
    'the given nets of the power stage, in the gates': ('bench/family.json', [
        r'"bridge_return":\s*"BRET"',
        r'\bnet\(\s*"(PV|PGND|L|N|LINK|HRET|BRET)"\s*\)', r'has_name\(\s*"(PV|PGND|L|N|LINK|HRET|BRET)"\s*\)',
        r'Nets::of\(&\[[^\]]*"(PV|PGND|L|N|LINK|HRET|BRET)"', r'leading_to\([^)]*"(L|N)"\s*\)', r'String::from\("net:LINK"\)']),
    'the chip\'s ground and supply, and the drivers\' ground, in the gates': ('bench/family.json', [
        r'"drive_ground":\s*"GNDP"', r'\bnet\(\s*"(GNDM|M33|GNDP)"\s*\)', r'Nets::of\(&\[[^\]]*"(GNDM|M33|GNDP)"']),
    'the chip\'s pins that read the line, the neutral and the link, in the gates': ('bench/circuit.json', [
        r'"neutral":\s*"PA4"', r'\(\s*"(line|neutral|link|panel)",\s*"PA\d+"']),
    'the chip\'s pins that stop the drivers, reset it and start it, in the gates': ('bench/family.json', [
        r'"stop":\s*"PA10"', r'pin(_strict)?\(\s*"(PA10|NRST|BOOT0)"\s*\)']),
    'the nets the chip reads the current and the heat on, in the gates': ('bench/family.json', [
        r'"current":\s*"VI"', r'has_net\(\s*"(VI|TH)"\s*\)']),
    'the orders of the two phases, in the gates': ('bench/board.json', [
        r'"IN1":\s*\[\s*"phase"', r'\[\s*"IN1",\s*"IN2"\s*\]']),
    'the reference\'s relay coil and store winding, and a hand-in relay\'s drive pin, in the gates': ('bench/family.json', [
        r'"relay_coil":\s*\[\s*"A1"', r'pin(_strict)?\(\s*"(A1|A2|AS|COIL)"\s*\)', r'==\s*"AS"\s*\{']),
    'which pins of a kind carry its main current, in the gates': ('bench/kinds.json', [
        r'"power_pins":\s*\{', r'pin(_strict)?\(\s*"(C1|C2|B1|B2|SW|D|S|G|L|N)"\s*\)']),
    'the types that the gates know by name': ('bench/family.json', [
        r'"film-x2-small":\s*"film-x2"',
        r'type_name[^\n]{0,24}(==|!=)\s*"(chip-fuse|mains-terminal|shunt|crystal|bulk|film-x2|film-x2-small)"', r'"film-x2-small"\s*=>\s*Some']),
}


def each_fact_is_written_once():
    import re
    root = HERE.parent
    tracked = subprocess.run(['git', '-C', str(root), 'ls-files'], capture_output=True, text=True, check=True).stdout.split()
    quoted = ('results/', 'fixtures/')
    fixture = ('/given/', '/golden/', '/tests/')
    looked = [f for f in tracked if f != 'bench/test.py' and not f.startswith(quoted) and not any(part in '/' + f for part in fixture)
              and not f.endswith(('tests.rs', '.md', '.svg', '.html', '.jsonl', '.woff2', '.pdf', '.png', '.txt'))]
    texts = {}
    for f in looked:
        try:
            texts[f] = (root / f).read_text(encoding='utf-8')
        except (OSError, UnicodeDecodeError):
            continue
    copies = []
    for fact, (home, patterns) in ONCE.items():
        # A home is one file, or a Python program and its own Rattle port while both run (DATA-MODEL.md).
        homes = (home,) if isinstance(home, str) else home
        for one in homes:
            assert any(re.search(p, texts[one]) for p in patterns), f'{fact}: {one} no longer holds it'
        for f, text in texts.items():
            if f not in homes and any(re.search(p, text) for p in patterns):
                copies.append(f'{fact}: {f} has a copy; its home is {" and ".join(homes)}')
    assert not copies, '\n'.join(copies)


def the_scorecard_is_of_this_run():
    results = HERE.parent / 'results/micro-inverter'
    kept = json.loads((results / 'scorecard.json').read_text())
    with tempfile.TemporaryDirectory() as folder:
        out = pathlib.Path(folder) / 'card.json'
        subprocess.run([sys.executable, str(HERE / 'scorecard.py'), str(results), '--out', str(out)], check=True, capture_output=True)
        assert json.loads(out.read_text()) == kept, 'results/micro-inverter/scorecard.json is older than what it is made from'


if __name__ == '__main__':
    for test in (each_fact_is_written_once, units, the_reference_is_whole, last_night_lacks_its_relays, names_dont_matter, a_fuse_in_each_line, the_control_board_holds, a_planted_number_keeps_its_source, two_switches_may_share_a_place, noise_has_a_margin, the_faults_that_got_through_once, a_part_on_the_controls_ground_is_in_the_deck, the_scorecard_adds_up, a_requirement_names_a_figure_that_is_there, the_scorecard_is_of_this_run):
        test()
        print('ok  ', test.__name__.replace('_', ' '))
