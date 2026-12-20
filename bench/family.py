"""Turns a hand-in, a list of catalogue parts and the nets that they join, into a device file that the rooms can read.

The family is fixed: one or two flyback phases that empty in each period feed a half-sine link, four switches unfold it
onto the mains, and a filter follows. The control board and its program are given, and come from PLUGS's own device file.
The hand-in brings everything that carries the power: stage, link, bridge, filter, protection, disconnect.
"""
import copy, json, math, pathlib, re
from deck import Circuit, si

HERE = pathlib.Path(__file__).resolve().parent
REFERENCE = HERE.parent / 'devices' / 'micro-inverter.json'
CATALOGUE = HERE / 'catalogue' / 'parts.json'

GIVEN = ('PV', 'PGND', 'L', 'N', 'LINK', 'HRET', 'BRET')
PHASES = ('PHASE1', 'PHASE2')
GATES = ('AH', 'AL', 'BH', 'BL')
COILS = ('RELAY1', 'RELAY2')
PINS = {'relay': ('COIL', 'C1', 'C2'), 'choke': ('A1', 'A2', 'B1', 'B2'), 'fet-low': ('G', 'D', 'S'), 'fet-high': ('G', 'D', 'S'),
        'diode-out': ('A', 'K'), 'diode-clamp': ('A', 'K'), 'bulk': ('+', '-'), 'core': ('PV', 'SW', 'SA', 'SR')}
OFFERED = ('core', 'fet-low', 'fet-high', 'diode-out', 'diode-clamp', 'bulk', 'film-x2', 'cap-y', 'coil', 'choke', 'relay', 'varistor', 'tvs', 'fuse')
PLAIN = ('res', 'ceramic', 'shunt')
# The numbers of the program that a hand-in may set, and what each may be.
CONTROL = {'switching': ('Hz', 50e3, 200e3), 'rest': ('s', 50e-6, 400e-6), 'push': ('%', 0.0, 0.05), 'swap': ('half-cycles', 2, 60), 'gain': ('%', 0.0, 40.0),
           'most_push': ('%', 0.0, 0.6), 'far': ('readings', 1, 100), 'near': ('readings', 10, 230)}
COPPER = 2.3e-8             # ohm metres at 100 degC
FILL = 0.3                  # of the window is copper, with litz and its insulation
SKIN = 1.5                  # what the frequency adds to the resistance of litz


class Wrong(Exception):
    """The hand-in cannot be built. It holds every reason found."""


def catalogue():
    return json.loads(CATALOGUE.read_text())['parts']


def text(number, unit):
    for size, name in ((1e6, 'M'), (1e3, 'k'), (1, ''), (1e-3, 'm'), (1e-6, 'u'), (1e-9, 'n'), (1e-12, 'p')):
        if abs(number) >= size * 0.9999:
            return f'{number / size:.6g} {name}{unit}'
    return f'0 {unit}'


def amount(said, unit, least, most, name, faults):
    """A figure of the hand-in as a number, inside what it may be."""
    try:
        value = si(said if isinstance(said, (str, list)) else str(said))
    except Exception:
        faults.append(f'{name}: {said!r} is no amount')
        return None
    if not (least <= value <= most):
        faults.append(f'{name}: {said!r} is outside {text(least, unit)} to {text(most, unit)}')
        return None
    return value


def a_type(key, entry, faults):
    """A catalogue entry as a type of the device file, with the model figures that the decks ask for."""
    kind = entry['kind']
    model = {k: v for k, v in entry.items() if isinstance(v, list) and len(v) == 3 and isinstance(v[0], str)}
    e = lambda value, unit, why: [text(value, unit), 'E', why]
    if kind in ('fet-low', 'fet-high'):
        # The sheets give the output capacitance at some voltage, and the decks want it at 0 V.
        at = {'fet-low-200V-10m7': 100, 'fet-low-150V-20m': 75, 'fet-high-600V-180m': 400, 'fet-high-600V-600m': 400, 'fet-high-800V-280m': 500}.get(key, 25)
        model['output'] = e(si(entry['output']) * math.sqrt(1 + at / 1.3), 'F', f'its sheet\'s figure at {at} V, taken to 0 V')
    if kind in ('diode-out', 'diode-clamp'):
        amps = 2.0 if kind == 'diode-out' else 1.0      # where the catalogue gives the drop
        forward = si(entry['forward'])
        if kind == 'diode-out':
            hot = (forward + si(entry.get('forward_hot', entry['forward']))) / 2
            model['forward'], model['slope'] = e(0.9, 'V', 'silicon carbide, its knee'), e((hot - 0.9) / amps, 'ohm', 'the rest of its drop over its current')
            model.pop('recovery', None)
        else:
            model['forward'], model['slope'] = e(0.7 * forward, 'V', 'its knee'), e(0.3 * forward / amps, 'ohm', 'the rest of its drop over its current')
    if kind == 'varistor':
        model['knee'] = entry['knee']['nominal']
    if kind == 'coil':
        model['core'] = ['10 kohm', '?', 'typical']
    if kind == 'fuse':
        model.setdefault('series', ['20 mohm', 'E', 'typical'])
    return {'part': entry['part'], 'maker': entry.get('maker', ''), 'kind': kind, 'model': model, 'catalogue': key}


def without_gate_parts(given):
    """The parts without resistors in and at the gates. The board has those already, and a designer who adds his own isn't wrong."""
    drives, given = set(GATES + PHASES), copy.deepcopy(given)
    pins = lambda said: said.get('pins') if isinstance(said, dict) and isinstance(said.get('pins'), dict) else {}
    small = lambda ref: isinstance(given[ref], dict) and given[ref].get('type') == 'res' and len(pins(given[ref])) == 2
    gates = {str(said_net) for said in given.values() for pin, said_net in pins(said).items() if pin == 'G'}
    left = []
    for ref in [ref for ref in given if small(ref)]:
        a, b = (str(net) for net in pins(given[ref]).values())
        drive, gate = (a, b) if a in drives else (b, a)
        if drive in drives and gate in gates - drives:
            for said in given.values():
                for pin, net in pins(said).items():
                    if net == gate:
                        said['pins'][pin] = drive
            left.append(ref)
            del given[ref]
    for ref in [ref for ref in given if small(ref)]:
        if set(map(str, pins(given[ref]).values())) & drives:
            left.append(ref)
            del given[ref]
    return given, left


def build(hand_in):
    """The device file of a hand-in. Raises Wrong with all the reasons why there is none."""
    offer, faults = catalogue(), []
    device = copy.deepcopy(json.loads(REFERENCE.read_text()))
    reference = Circuit(device)
    given = hand_in.get('parts')
    if not isinstance(given, dict) or not given:
        raise Wrong(['there are no parts'])
    given, ignored = without_gate_parts(given)

    # What stays of PLUGS's file is the control board: the parts that touch none of the power nets, and what senses them.
    board = {}
    for ref, part in device['parts'].items():
        kind = reference.kind(ref)
        power = set(part['pins'].values()) & reference.power
        if kind in ('panel', 'mains') or not power or kind == 'res' and part['type'] in ('chip-0603', 'chip-1206') and ref not in ('R24', 'R25') and 'CL' not in ''.join(map(str, part['pins'].values())):
            board[ref] = part
    for ref in ('R46', 'R47', 'K1', 'K2', 'Q7', 'Q8', 'D9', 'D10', 'R42', 'R43', 'F2'):
        board.pop(ref, None)
    # The board's own names get a mark, so that a hand-in can use any name.
    device['parts'] = {f'{ref}_B': copy.deepcopy(part) for ref, part in board.items()}
    sense = hand_in.get('sense') or {}
    # The board's inner nets are out of a hand-in's reach. If it uses the name of one, its own net gets a mark.
    inner = {net for part in device['parts'].values() for net in part['pins'].values()} - set(GIVEN + PHASES + GATES + COILS + ('LG', 'AC1', 'AC2'))
    own = lambda net: f'{net}_OWN' if net in inner else net
    line, neutral = (own(str(sense.get(side, blade)).upper()) for side, blade in (('line', 'L'), ('neutral', 'N')))
    for part in device['parts'].values():
        for pin, net in part['pins'].items():
            if net in ('LG',) and part['type'] != 'mains-terminal':
                part['pins'][pin] = line
            elif net == 'N' and part['type'] != 'mains-terminal':
                part['pins'][pin] = neutral
            elif net in ('AC1', 'AC2'):
                part['pins'][pin] = None
    device['parts'] = {ref: part for ref, part in device['parts'].items() if None not in (part['pins'].get('1', ''), part['pins'].get('2', ''))}

    # The twin's own rooms ask that each figure names a source that the file lists.
    device['sources']['hand-in'] = 'the hand-in that this file was built from'
    device['types'] = dict(device['types'])
    touched = {}
    for ref, said in given.items():
        if not re.fullmatch(r'[A-Za-z][A-Za-z0-9_]{0,11}', ref):
            faults.append(f'{ref!r} is no name for a part: use letters and digits')
            continue
        if not isinstance(said, dict) or 'type' not in said or not isinstance(said.get('pins'), dict):
            faults.append(f'{ref} needs a type and pins')
            continue
        key, pins = said['type'], said['pins']
        kind = key if key in PLAIN else offer.get(key, {}).get('kind')
        if kind not in OFFERED + PLAIN:
            faults.append(f'{ref}: the catalogue has no {key!r}')
            continue
        wanted = PINS.get(kind, ('1', '2'))
        if set(pins) != set(wanted):
            faults.append(f'{ref}: a {kind} has the pins {", ".join(wanted)}, and this has {", ".join(map(str, pins))}')
            continue
        bad = [net for net in pins.values() if not isinstance(net, str) or not re.fullmatch(r'[A-Za-z][A-Za-z0-9_]{0,15}', net)]
        if bad:
            faults.append(f'{ref}: {bad[0]!r} is no name for a net')
            continue
        pins = {pin: own(net.upper()) for pin, net in pins.items()}
        part = {'type': key, 'pins': pins}
        if kind == 'res':
            ohms = amount(said.get('ohms'), 'ohm', 0.1, 1e8, f'{ref}.ohms', faults)
            watts = amount(said.get('watts', '0.25 W'), 'W', 0.05, 10, f'{ref}.watts', faults)
            if ohms and watts:
                part |= {'type': 'resistor-3W' if watts >= 1 else 'chip-1206', 'ohms': text(ohms, 'ohm'), 'value': text(ohms, 'ohm'), 'watts': text(watts, 'W'), 'plain': 'res'}
        elif kind == 'shunt':
            ohms = amount(said.get('ohms'), 'ohm', 1e-3, 1.0, f'{ref}.ohms', faults)
            if ohms:
                part |= {'ohms': text(ohms, 'ohm'), 'value': text(ohms, 'ohm'), 'plain': 'shunt'}
        elif kind == 'ceramic':
            farads = amount(said.get('value'), 'F', 1e-12, 22e-6, f'{ref}.value', faults)
            volts = amount(said.get('volts'), 'V', 10, 1000, f'{ref}.volts', faults)
            if farads and volts:
                if farads * volts > 22e-6 * 100 or volts > 100 and farads * volts > 1e-6 * 250:
                    faults.append(f'{ref}: no ceramic capacitor of this size holds {text(farads, "F")} at {text(volts, "V")}')
                part |= {'type': 'ceramic', 'value': text(farads, 'F'), 'volts': text(volts, 'V'), 'plain': 'ceramic'}
        elif kind == 'core':
            turns = [amount(said.get(which), 'turns', 1, 200, f'{ref}.{which}', faults) for which in ('primary', 'secondary')]
            henries = amount(said.get('magnetising'), 'H', 2e-7, 1e-3, f'{ref}.magnetising', faults)
            if all(turns) and henries:
                part |= {'primary': turns[0], 'secondary': turns[1], 'magnetising': henries}
        if key in offer and key not in device['types']:
            device['types'][key] = a_type(key, offer[key], faults)
        touched[ref] = (kind, part)
    if 'ceramic' not in device['types']:
        device['types']['ceramic'] = {'kind': 'cap', 'model': {'series': ['10 mohm', '?', 'typical']}}
    if faults:
        raise Wrong(faults)

    windings = [(ref, part) for ref, (kind, part) in touched.items() if kind == 'core']
    phases = [ref for ref, (kind, part) in touched.items() if kind == 'fet-low']
    bridge = [ref for ref, (kind, part) in touched.items() if kind == 'fet-high']
    if not 1 <= len(phases) <= 2 or len(windings) != len(phases):
        faults.append(f'the family has one or two phases, each with one transformer and one low-side switch: this has {len(windings)} and {len(phases)}')
    if sorted(touched[ref][1]['pins']['G'] for ref in phases) != list(PHASES[:len(phases)]):
        faults.append('the gates of the low-side switches go to PHASE1, and to PHASE2 if there is a second phase, one switch each')
    at = [touched[ref][1]['pins']['G'] for ref in bridge]
    if set(at) != set(GATES) or len({at.count(gate) for gate in GATES}) > 1 or len(at) > 8:
        faults.append('the bridge has four high-voltage switches, with one gate each on AH, AL, BH and BL. Two alike may stand beside each other at each place')
    if len({(p['primary'], p['secondary'], p['magnetising']) for _, p in windings}) > 1:
        faults.append('both transformers have to be alike, for the program knows one set of figures')
    if faults:
        raise Wrong(faults)
    for k, ref in enumerate(phases):
        touched[ref][1]['phase'] = k

    # The wound parts: their resistance follows from the window, the turns and the length of a turn.
    stage = device['stage']
    for ref, part in windings:
        entry = offer[part['type']]
        window, turn, area = si(entry['window']), si(entry['turn_length']), si(entry['area'])
        ohms = lambda turns: COPPER * turns * turn / (FILL * window / 2 / turns) * SKIN
        key = f'{part["type"]}-{part["primary"]:g}-{part["secondary"]:g}'
        loss_at = 0.2
        device['types'][key] = {'part': entry['part'], 'kind': 'transformer', 'catalogue': part['type'], 'model': {
            'primary_ohms': [text(ohms(part['primary']), 'ohm'), 'E', 'from its window, with 30 % copper'], 'secondary_ohms': [text(ohms(part['secondary']), 'ohm'), 'E', 'from its window, with 30 % copper'],
            'core': ['3 kohm', '?', 'typical'], 'winding': ['60 pF', '?', 'typical'], 'area': entry['area'], 'most_flux': entry['most_flux'], 'core_loss': entry['core_loss'],
            'steep': ['250 %', 'E', 'typical']}}
        part['type'] = key
        stage |= {'magnetising': [text(part['magnetising'], 'H'), 'E', 'hand-in'], 'primary': [f'{part["primary"]:g} turns', 'K', 'hand-in'], 'secondary': [f'{part["secondary"]:g} turns', 'K', 'hand-in']}
    stage['phases'] = [f'{len(phases)} pieces', 'K', 'hand-in']

    control = hand_in.get('control') or {}
    for name, said in control.items():
        if name not in CONTROL:
            faults.append(f'the program has no number {name!r} that a hand-in can set')
            continue
        unit, least, most = CONTROL[name]
        value = amount(said, unit, least, most, f'control.{name}', faults)
        if value is None:
            continue
        if name == 'switching':
            stage['switching'] = [text(value, 'Hz'), 'K', 'hand-in']
            device['control']['timer'] = [f'{round(170e6 / value)} steps', 'K', 'hand-in, 170 MHz over the switching frequency']
        elif unit == '%':
            device['control'][name] = [f'{value * 100:g} %', 'K', 'hand-in']
        elif unit == 's':
            device['control'][name] = [text(value, 's'), 'K', 'hand-in']
        else:
            device['control'][name] = [f'{round(value)} {unit}', 'K', 'hand-in']
    if faults:
        raise Wrong(faults)

    for ref, (kind, part) in touched.items():
        device['parts'][ref] = part
    known = {net['name'] for net in device['nets']}
    powered = {net for _, part in touched.values() for net in part['pins'].values()}
    kinds = {net['name']: net['kind'] for net in device['nets']}
    for net in sorted(powered - known):
        device['nets'].append({'name': net, 'kind': 'live'})
    # A net that only small resistors reach is inside a row of them.
    circuit = Circuit(device)
    for net in device['nets']:
        if net['name'] in powered and net['name'] not in circuit.power and net['name'] not in GATES + PHASES + COILS:
            reach = [ref for ref, (kind, part) in touched.items() if net['name'] in part['pins'].values()]
            if reach and all(touched[ref][0] == 'res' for ref in reach):
                net['kind'] = 'divided'
        elif net['name'] in powered and kinds.get(net['name']) == 'divided':
            net['kind'] = 'live'
    circuit = Circuit(device)
    faults += wrong_wires(circuit, touched)
    if faults:
        raise Wrong(faults)
    summed(device, circuit, touched)
    device['name'] = re.sub(r'[^A-Za-z0-9 _-]', '', str(hand_in.get('name', 'hand-in')))[:60]
    device['about'] = 'A hand-in to the Bench. Nothing was built or measured.'
    device['ignored'] = ignored
    return device


def wrong_wires(circuit, touched):
    """What anybody would see in the drawing before any simulation."""
    faults, ends = [], {}
    for ref, part in circuit.parts.items():
        for pin, net in part['pins'].items():
            ends.setdefault(net, []).append(f'{ref}.{pin}')
    for ref, (kind, part) in touched.items():
        pins = part['pins']
        for pin, net in pins.items():
            if net in GATES + PHASES + COILS:
                if not (pin == 'G' or pin == 'COIL'):
                    faults.append(f'{ref}.{pin} is on {net}, which only drives a gate or a coil')
            elif pin in ('G', 'COIL'):
                faults.append(f'{ref}.{pin} is on {net}, and nothing drives it from there')
            elif len(ends[net]) < 2:
                faults.append(f'{ref}.{pin} is alone on {net}')
        pairs = {'choke': (('A1', 'A2'), ('B1', 'B2')), 'core': (('PV', 'SW'), ('SA', 'SR')), 'relay': (('C1', 'C2'),), 'fet-low': (('D', 'S'),), 'fet-high': (('D', 'S'),), 'diode-out': (('A', 'K'),),
                 'diode-clamp': (('A', 'K'),), 'bulk': (('+', '-'),)}.get(kind, (('1', '2'),))
        for a, b in pairs:
            if pins[a] == pins[b]:
                faults.append(f'{ref} has both ends on {pins[a]}')
        if kind == 'bulk' and pins['+'] != 'PV' or kind == 'bulk' and pins['-'] != 'PGND':
            faults.append(f'{ref}: an electrolytic capacitor of 63 V belongs from PV to PGND')
        if kind == 'core' and pins['PV'] != 'PV':
            faults.append(f'{ref}.PV has to be on PV')
        if kind == 'fet-low' and pins['S'] != 'PGND':
            faults.append(f'{ref}.S has to be on PGND, where its driver stands')
    seen = {}
    for net in ('LINK', 'HRET', 'BRET', 'PV', 'PGND', 'L', 'N'):
        if not any(net in part['pins'].values() for _, part in touched.values()):
            faults.append(f'nothing of the hand-in is on {net}')
    # The panel's side and the mains' side may meet only in a transformer or a capacitor that is made to keep them apart.
    group = {net: net for net in ends}

    def root(net):
        while group[net] != net:
            net = group[net]
        return net

    for ref, part in circuit.parts.items():
        kind = touched[ref][0] if ref in touched else circuit.kind(ref)
        pins = part['pins']
        if kind in ('core', 'cap-y', 'relay', 'choke') or ref not in touched:
            continue
        nets = [net for pin, net in pins.items() if pin not in ('G', 'COIL')]
        for net in nets[1:]:
            group[root(net)] = root(nets[0])
    for ref, (kind, part) in touched.items():
        if kind in ('relay', 'choke'):
            for a, b in ((('C1', 'C2'),) if kind == 'relay' else (('A1', 'A2'), ('B1', 'B2'))):
                group[root(part['pins'][a])] = root(part['pins'][b])
        if kind == 'core':
            group[root(part['pins']['PV'])] = root(part['pins']['SW'])
            group[root(part['pins']['SA'])] = root(part['pins']['SR'])
    if root('PV') == root('L') or root('PGND') == root('HRET') or root('PV') == root('HRET'):
        faults.append('a part joins the panel\'s side to the mains\' side, so nothing isolates the panel')
    for ref, (kind, part) in touched.items():
        if kind == 'fet-high':
            gate, drain, source = part['pins']['G'], part['pins']['D'], part['pins']['S']
            if gate in ('AH', 'BH') and drain != 'LINK' or gate in ('AL', 'BL') and source != 'BRET':
                faults.append(f'{ref}: {gate} drives a switch {"from LINK" if gate in ("AH", "BH") else "to BRET"}')
    middle = {}
    for ref, (kind, part) in touched.items():
        if kind == 'fet-high':
            gate = part['pins']['G']
            middle.setdefault(gate[0], set()).add(part['pins']['S'] if gate[1] == 'H' else part['pins']['D'])
    if any(len(nets) != 1 for nets in middle.values()) or len(set().union(*middle.values())) != 2:
        faults.append('each half of the bridge has to meet in one net of its own: AH and AL in one, BH and BL in the other')
    else:
        way = ('coil', 'choke', 'fuse', 'relay')
        (a,), (b,) = middle['A'], middle['B']
        if circuit.series(way, a, 'L') is None or circuit.series(way, b, 'N') is None:
            faults.append('the half A of the bridge has to lead to L and the half B to N, through coils, chokes, relays or a fuse')
    shunts = [ref for ref, (kind, part) in touched.items() if kind == 'shunt']
    if not any(set(touched[ref][1]['pins'].values()) == {'BRET', 'HRET'} for ref in shunts):
        faults.append('the board reads the current from BRET to HRET, and no shunt stands there')
    return sorted(set(faults))


def summed(device, circuit, touched):
    """The figures that the trip room's rig takes as sums: the link, the filter, the store."""
    k = lambda number, unit: [text(number, unit), 'E', 'hand-in, summed over its parts']
    of = lambda *kinds: [(ref, part) for ref, (kind, part) in touched.items() if kind in kinds]
    farads = lambda ref: circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'capacitance')
    across = lambda ref: set(circuit.parts[ref]['pins'].values())
    caps = [ref for ref, _ in of('film-x2', 'ceramic', 'bulk')]
    link = sum(farads(ref) for ref in caps if across(ref) == {'LINK', 'HRET'} or across(ref) == {'LINK', 'BRET'})
    store = sum(farads(ref) for ref in caps if across(ref) == {'PV', 'PGND'})
    mains_side = lambda net: circuit.series(('coil', 'choke', 'fuse', 'relay'), net, 'L') is not None
    other_side = lambda net: circuit.series(('coil', 'choke', 'fuse', 'relay'), net, 'N') is not None
    filter_ = sum(farads(ref) for ref in caps if sum(mains_side(net) for net in across(ref)) == 1 and sum(other_side(net) for net in across(ref)) == 1)
    coils = [circuit.figure(ref, 'inductance') for ref, _ in of('coil')]
    chokes = [ref for ref, _ in of('choke')]
    bridge = [ref for ref, _ in of('fet-high')]
    ohms = sum(circuit.figure(ref, 'series') for ref, _ in of('coil')) + sum(2 * circuit.figure(ref, 'series') for ref in chokes) + sum(circuit.figure(ref, 'series') for ref, _ in of('fuse'))
    ohms += sum(min(circuit.figure(ref, 'contact_ohms'), 0.03) for ref, _ in of('relay')) + sum(circuit.figure(ref, 'ohms') for ref, _ in of('shunt'))
    device['stage']['link'] = k(max(link, 1e-9), 'F')
    device['panel']['store'] = k(max(store, 1e-6), 'F')
    device['filter'] = {'coil': k(max(sum(coils), 1e-6), 'H'), 'choke_leak': k(max(sum(circuit.figure(ref, 'leak') for ref in chokes), 1e-7), 'H'), 'resistance': k(ohms, 'ohm'),
                        'capacitor': k(max(filter_, 1e-9), 'F'), 'bridge_resistance': k(2 * max(circuit.figure(ref, 'on_hot') for ref in bridge) / max(1, len(bridge) // 4), 'ohm')}
    shunt = next(ref for ref, part in of('shunt') if set(part['pins'].values()) == {'BRET', 'HRET'})
    device['sense']['shunt'] = k(circuit.figure(shunt, 'ohms'), 'ohm')


def derive(device):
    """A device file whose sums follow from its parts: what the trip room's rig takes for the link, the store, the filter and the dividers.

    The file states them by hand, beside the parts. So a part could change, and the rig would go on with the old figure.
    """
    device = copy.deepcopy(device)
    circuit = Circuit(device)
    k = lambda number, unit: [text(number, unit), 'E', 'design, summed over the parts']
    ohms = lambda ref: circuit.figure(ref, 'ohms', 0.0)
    farads = lambda ref: circuit.figure(ref, 'value', 0.0)
    across = lambda ref: set(circuit.ends(ref))
    way = ('coil', 'choke', 'fuse', 'relay')
    to = lambda net, end: circuit.series(way, net, end) is not None
    caps = circuit.of('cap')
    device['stage']['link'] = k(max(sum(farads(ref) for ref in caps if 'LINK' in across(ref) and across(ref) & {'HRET', 'BRET'}), 1e-9), 'F')
    device['panel']['store'] = k(max(sum(farads(ref) for ref in caps if across(ref) == {'PV', 'PGND'}), 1e-6), 'F')
    coils, chokes = [ref for ref in circuit.of('coil') if any(to(net, 'L') or to(net, 'N') for net in across(ref))], circuit.of('choke')
    device['filter']['coil'] = k(max(sum(circuit.figure(ref, 'value') for ref in coils), 1e-6), 'H')
    device['filter']['choke_leak'] = k(max(sum(circuit.figure(ref, 'value') for ref in chokes) * 0.006, 1e-7), 'H')
    device['filter']['capacitor'] = k(max(sum(farads(ref) for ref in caps if sum(to(net, 'L') for net in across(ref)) == 1 and sum(to(net, 'N') for net in across(ref)) == 1), 1e-9), 'F')
    shunts = [ref for ref in circuit.parts if circuit.parts[ref]['type'] == 'shunt' and across(ref) == {'BRET', 'HRET'}]
    if shunts:
        device['sense']['shunt'] = k(1 / sum(1 / ohms(ref) for ref in shunts), 'ohm')

    def chain(start, stop):
        """The resistance of a row of resistors, through nets that the file calls divided."""
        inside = {name for name, net in circuit.nets.items() if net['kind'] == 'divided'}
        seen, queue = {start}, [(start, 0.0)]
        while queue:
            net, total = queue.pop()
            for ref in circuit.of('res'):
                a, b = circuit.ends(ref)
                for one, other in ((a, b), (b, a)):
                    if one == net and other not in seen and ohms(ref):
                        if other == stop:
                            return total + ohms(ref)
                        if other in inside:
                            seen.add(other)
                            queue.append((other, total + ohms(ref)))
        return None

    chip = next((ref for ref in circuit.parts if circuit.kind(ref) == 'controller'), None)
    if chip:
        pins = circuit.pins(chip)
        beside = lambda a, b: a * b / (a + b) if a and b else a or b
        for name, pin, tops in (('line', 'PA0', ('LG', 'L')), ('link', 'PA6', ('LINK',)), ('panel', 'PA5', ('PK',))):
            top = next((x for x in (chain(net, pins.get(pin)) for net in tops) if x), None)
            bottom = beside(chain(pins.get(pin), 'GNDM'), chain(pins.get(pin), 'M33') if name == 'line' else None)
            if top and f'{name}_top' in device['sense']:
                device['sense'][f'{name}_top'] = k(top, 'ohm')
            if bottom and f'{name}_bottom' in device['sense']:
                device['sense'][f'{name}_bottom'] = k(bottom, 'ohm')
        up, down = chain(pins.get('PA0'), 'M33'), chain(pins.get('PA0'), 'GNDM')
        if up and down and 'line_middle' in device['sense']:
            device['sense']['line_middle'] = k(3.3 * down / (up + down), 'V')
    return device
