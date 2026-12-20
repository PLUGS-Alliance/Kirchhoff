"""The control board's room: do the small parts give the chip what its program takes for granted?

The power rooms look at what carries the current. The trip room takes its figures from the device file. Between the two are the
small parts: a divider that takes a pin past its range, a ground that hangs on nothing, a coil with no diode, a capacitor too
small to hold a driver's supply. Each rule here holds for any control board with a chip that reads, drivers that switch, and
relays. None of them names a part.
"""
import math
from deck import si

# What a gate takes at 12 V, where no sheet in the file says it: a fet-low of 200 V, a fet-high of 600 V.
GATE = {'fet-low': 65e-9, 'fet-high': 25e-9, 'fet-small': 2e-9}
TIES = 1.0                  # ohm: less than this joins two grounds
PEOPLE = 0.5e-3             # A: what may leak to somebody's hand, for equipment with a plug
DEGREE = 1.0                # how late the chip may read the mains, in degrees


def walk(circuit, start, through):
    """Every net that can be reached from one, through the parts that `through` lets pass."""
    seen, queue = {start}, [start]
    while queue:
        net = queue.pop()
        for ref, a, b in through:
            for one, other in ((a, b), (b, a)):
                if one == net and other not in seen:
                    seen.add(other)
                    queue.append(other)
    return seen


def small(circuit, finding, room):
    device, findings = circuit.device, []
    parts, types = circuit.parts, circuit.types
    ohms = lambda ref: circuit.figure(ref, 'ohms', 0.0)
    farads = lambda ref: circuit.figure(ref, 'value', 0.0) if 'value' in parts[ref] else circuit.figure(ref, 'capacitance', 0.0)
    resistors = [(ref, *circuit.ends(ref)) for ref in circuit.of('res') if ohms(ref)]
    caps = [(ref, *circuit.ends(ref)) for ref in circuit.of('cap')]
    add = lambda on, what, value, limit, unit, sense='at most': findings.append(finding(on, what, value, limit, unit, sense))
    listed = lambda ref: types[parts[ref]['type']].get('pins', [])
    chips = [ref for ref in parts if len(listed(ref)) >= 3 and any(pin['role'] in ('power_in', 'power_out') for pin in listed(ref))]
    chip = next((ref for ref in parts if circuit.kind(ref) == 'controller'), None)

    # 1. Each ground of a chip leads to the return of its side, or to the switched net that its driver stands on.
    ties = [row for row in resistors if ohms(row[0]) <= TIES]
    feet = {circuit.ends(ref)[1] for ref in circuit.of('fet-high', 'fet-low')}
    returns = set()
    for net in {'PGND', 'HRET', 'BRET'} | feet:
        returns |= walk(circuit, net, ties)
    for ref in chips:
        for pin in listed(ref):
            net = circuit.pins(ref).get(pin['name'])
            if net and (pin['name'] in ('GND', 'VSS', 'VSSA', 'VSSB', '-IN', '-OUT') or pin['role'] == 'power_return'):
                add([f'part:{ref}', f'net:{net}'], f'whether its pin {pin["name"]} leads to a return', int(net in returns), 1, '', 'at least')

    # 2. Each supply pin has something that feeds it: an output, or a diode or a small resistor from one.
    sources = {circuit.pins(ref).get(pin['name']) for ref in parts for pin in listed(ref) if pin['role'] == 'power_out'} - {None}
    passes = [row for row in resistors if ohms(row[0]) <= 100] + [(ref, *circuit.ends(ref)) for ref in parts if 'fuse' in parts[ref]['type'] or circuit.kind(ref) == 'fuse']
    fed = set()
    for net in sources | {'PV'}:
        fed |= walk(circuit, net, passes)
    for ref in circuit.of('diode'):
        a, k = circuit.ends(ref)
        if a in fed:
            fed |= {k}
    for ref in chips:
        for pin in listed(ref):
            net = circuit.pins(ref).get(pin['name'])
            if net and (pin['role'] == 'power_in' or pin['name'] in ('VDDA', 'VDDB', 'VCCI', '+IN')):
                add([f'part:{ref}', f'net:{net}'], f'whether something feeds its pin {pin["name"]}', int(net in fed), 1, '', 'at least')

    # 3. A driver that stands on a switched net lives from a capacitor. It has to hold a half-cycle of the mains and fill the gate.
    for ref in chips:
        pins = circuit.pins(ref)
        for high, foot in (('VDDA', 'VSSA'), ('VDDB', 'VSSB')):
            if pins.get(high) and pins.get(foot) in feet - returns | {net for net in feet if net not in ('PGND', 'BRET', 'HRET')}:
                holds = sum(farads(c) for c, a, b in caps if {a, b} == {pins[high], pins[foot]})
                takes = GATE['fet-high'] + 1.5e-3 / 120       # the gate, and 1.5 mA of the driver for a half-cycle
                add([f'part:{ref}', f'net:{pins[high]}'], f'what the supply of its {high} loses in a half-cycle', takes / holds if holds else 99.0, 1.5, 'V')

    # 4. Each coil of a relay has a diode that takes its current when the transistor lets go.
    for ref in circuit.of('relay'):
        top, bottom = circuit.pins(ref).get('A1'), circuit.pins(ref).get('A2')
        if top and bottom:
            add([f'part:{ref}', f'net:{bottom}'], 'diodes beside its coil', sum(1 for d in circuit.of('diode') if circuit.ends(d) == (bottom, top)), 1, '', 'at least')

    # 5. What the chip reads: inside its range at the most that can come, and not so small that its steps show.
    if chip:
        pins, sense = circuit.pins(chip), device['sense']
        supply, steps = si(sense['reference']), si(sense['levels'])
        most = si(device['control'].get('most_current', ['3.4 A'])) * 1.05
        shunts = [ref for ref in parts if parts[ref]['type'] == 'shunt' or types[parts[ref]['type']].get('kind') == 'shunt']
        total = 1 / sum(1 / ohms(ref) for ref in shunts) if shunts and all(ohms(ref) for ref in shunts) else 0.0
        reads = total * most * si(sense['gain'])
        on = [f'part:{ref}' for ref in shunts] or [f'part:{chip}']
        add(on, 'what the current amplifier gives at the most current that the program allows', reads, supply, 'V')
        add(on, 'the same, as a share of its range', reads / supply * 100, 25.0, '%', 'at least')
        peak = si(device['rating']['voltage']) * math.sqrt(2)
        for name, pin, volts, middle in (('line', 'PA0', peak * 1.25, True), ('neutral', 'PA4', peak * 1.25, True), ('link', 'PA6', peak * 1.25, False), ('panel', 'PA5', si(device['panel']['open_voltage']) * si(device['stage']['secondary']) / si(device['stage']['secondary']), False)):
            net = pins.get(pin)
            below = [ohms(ref) for ref, a, b in resistors if {a, b} == {net, 'GNDM'}]
            above = [ohms(ref) for ref, a, b in resistors if {a, b} == {net, 'M33'}]
            inside = {n for n, row in circuit.nets.items() if row['kind'] == 'divided'}
            rest, at, seen = 0.0, net, {net}
            while True:
                step = next(((ref, b if a == at else a) for ref, a, b in resistors if at in (a, b) and (b if a == at else a) not in seen | {'GNDM', 'M33'}), None)
                if not step:
                    break
                rest, at = rest + ohms(step[0]), step[1]
                seen.add(at)
                if at not in inside:
                    break
            if not rest or not below:
                add([f'net:{net}', f'part:{chip}'], f'whether a divider leads to the pin that reads the {name}', 0, 1, '', 'at least')
                continue
            low = 1 / sum(1 / x for x in below + above)
            swing = volts * low / (rest + low)
            stands = supply * below[0] / (below[0] + above[0]) if above else 0.0
            if name == 'panel':
                turns = si(sense.get('panel_turns', ['2 turns'])) / si(device['stage']['primary'])
                swing = si(device['panel']['open_voltage']) * turns * low / (rest + low) if 'panel_turns' in sense else swing
            top = stands + (swing / 2 if middle else swing)
            add([f'net:{net}', f'part:{chip}'], f'the most that comes to the pin that reads the {name}', top, supply, 'V')
            add([f'net:{net}', f'part:{chip}'], f'how much of its range the {name} uses', (swing if not middle else swing) / supply * 100, 25.0, '%', 'at least')
            if middle:
                add([f'net:{net}', f'part:{chip}'], f'how far the {name} rests from the middle', abs(stands / supply - 0.5) * 100, 2.0, '%')
            # 6. The filter at the pin makes the reading late.
            late = sum(farads(c) for c, a, b in caps if {a, b} == {net, 'GNDM'}) * (low * rest / (low + rest))
            if name in ('line', 'neutral', 'link'):
                add([f'net:{net}', f'part:{chip}'], f'how late the reading of the {name} is', math.degrees(math.atan(2 * math.pi * 60 * late)), DEGREE, 'degrees')

        # 7. The pin that says where the chip starts from is held low, and the one that resets it has nothing that holds it there.
        boot = pins.get('BOOT0')
        if boot:
            add([f'net:{boot}', f'part:{chip}'], 'resistors that hold the start pin at ground', sum(1 for ref, a, b in resistors if {a, b} == {boot, 'GNDM'} and ohms(ref) <= 1e5), 1, '', 'at least')
            add([f'net:{boot}', f'part:{chip}'], 'resistors that pull the start pin up', sum(1 for ref, a, b in resistors if {a, b} == {boot, 'M33'}), 0, '')

    # 8. What leaks through the capacitors between the two sides goes through whoever touches the panel.
    sides = {'PV', 'PGND', 'GNDP'}
    across = [(ref, farads(ref)) for ref, a, b in caps if len({a, b} & sides) == 1 and types[parts[ref]['type']].get('kind') == 'cap-y']
    leak = sum(value for _, value in across) * 2 * math.pi * 60 * si(device['rating']['voltage']) * 1.1
    add([f'part:{ref}' for ref, _ in across] or ['device'], 'what leaks from the mains to the panel through them', leak * 1e3, PEOPLE * 1e3, 'mA')

    # 9. The most that the program allows, beside what the parts stand.
    allowed = si(device['control']['most_current']) if 'most_current' in device['control'] else None
    if allowed:
        for ref in circuit.of('coil'):
            add(f'part:{ref}', 'the most current that the program allows', allowed, round(circuit.figure(ref, 'most_peak'), 2), 'A')
    if 'most_on' in device['control']:
        on = si(device['control']['most_on']) / si(device['stage']['switching'])
        for ref in circuit.of('transformer'):
            area = circuit.figure(ref, 'area')
            flux = si(device['panel']['best_voltage']) * on / si(device['stage']['primary']) / area
            add(f'part:{ref}', 'flux at the longest pulse that the program allows', flux * 1e3, round(circuit.figure(ref, 'most_flux') * 1e3), 'mT')
    worst = [f for f in findings if not f['holds']]
    return room('small', f'{len(findings)} rules for the control board, and {len(worst)} broken' + (f', the first at {worst[0]["on"][0][5:]}' if worst else ''), findings)
