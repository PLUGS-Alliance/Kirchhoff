"""The control board's check: do the small parts give the chip what its program takes for granted?

The stations of the power stage look at what carries the current. The trip station takes its figures from the device file. Between the two are the
small parts: a divider that takes a pin past its range, a ground that hangs on nothing, a coil with no diode, a capacitor too
small to hold a driver's supply. Each rule here holds for any control board with a chip that reads, drivers that switch, and
relays. None of them names a part.
"""
import json
import math
from pathlib import Path
from deck import si
from spec import L     # the Specification's limits, under the run's profile: the highest and lowest good mains, the wait

# What the rules take for granted where no sheet in the device file says it: bench/board.json, which the Rattle reads too.
BOARD = json.loads((Path(__file__).resolve().parent / 'board.json').read_text())
GATE = {kind: value for kind, value in BOARD['gate_charge'].items() if kind != 'about'}     # C, at 12 V
TIES = BOARD['ties']['value']               # ohm: less than this joins two grounds
PEOPLE = BOARD['people']['value']           # A: what may leak to somebody's hand, for equipment with a plug
DEGREE = BOARD['degree']['value']           # how late the chip may read the mains, in degrees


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


# What a body stands, and gives off with the board at 85 degC: V and W. Vishay CRCW up to 70 degC and on its line to 155, and a 3 W film part.
BODY = {name: (row['volts'], row['watts'] * row['derating']) for name, row in BOARD['bodies'].items() if name != 'about'}


def spread(circuit, burns, resistors):
    """The peak voltage across each resistor between the mains or the link and their return, and its mean heat, with the mains at their highest."""
    top = si(circuit.device['rating']['voltage']) * L('high_voltage') * math.sqrt(2)
    way = ('fuse', 'relay', 'coil', 'choke')
    fixed = {}
    for net in circuit.power:
        if net == 'L' or circuit.series(way, net, 'L') is not None:
            fixed[net] = top
        elif net == 'N' or circuit.series(way, net, 'N') is not None or net in ('HRET', 'BRET'):
            fixed[net] = 0.0
    fixed |= {'LINK': top, 'GNDM': 0.0}
    rows = [(ref, a, b) for ref, a, b in resistors if circuit.figure(ref, 'ohms') > TIES]
    reach = {net for net, volts in fixed.items() if volts}
    seen = set()
    for start in reach:
        queue = [start]
        while queue:
            net = queue.pop()
            for ref, a, b in rows:
                if net in (a, b) and ref not in seen:
                    seen.add(ref)
                    other = b if net == a else a
                    if other not in fixed:
                        queue.append(other)
    rows = [row for row in rows if row[0] in seen]
    volts = dict(fixed)
    loose = {net for _, a, b in rows for net in (a, b)} - set(fixed)
    volts |= {net: 0.0 for net in loose}
    for _ in range(4000):
        for net in loose:
            near = [(volts[b if net == a else a], 1 / circuit.figure(ref, 'ohms')) for ref, a, b in rows if net in (a, b)]
            volts[net] = sum(v * g for v, g in near) / sum(g for _, g in near)
    for ref, a, b in rows:
        over = abs(volts[a] - volts[b])
        burns[ref] = (over, over ** 2 / 2 / circuit.figure(ref, 'ohms'))


def small(circuit, finding, station):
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
    swinging = feet - {'PGND', 'BRET', 'HRET', 'GNDM', 'GNDP'}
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
    tied = set().union(*(walk(circuit, net, ties) for net in swinging)) if swinging else set()
    for ref in chips:
        pins = circuit.pins(ref)
        for high, foot in (('VDDA', 'VSSA'), ('VDDB', 'VSSB')):
            if pins.get(high) and pins.get(foot) in tied:
                holds = sum(farads(c) for c, a, b in caps if {a, b} == {pins[high], pins[foot]})
                takes = GATE['fet-high'] + 1.5e-3 / (2 * si(circuit.device['rating']['frequency']))       # the gate, and 1.5 mA of the driver for a half-cycle
                add([f'part:{ref}', f'net:{pins[high]}'], f'what the supply of its {high} loses in a half-cycle', takes / holds if holds else 99.0, 1.5, 'V')

    # 4. Each coil of a relay has a diode that takes its current when the transistor lets go.
    for ref in circuit.of('relay'):
        top, bottom = circuit.pins(ref).get('A1'), circuit.pins(ref).get('A2')
        if top and bottom:
            # The coil has no plus and no minus. The transistor stands at the one end, and that is where the diode begins.
            switched = {circuit.pins(q)['D'] for q in circuit.of('fet-small')}
            if top in switched and bottom not in switched:
                top, bottom = bottom, top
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
        for name, pin, volts, middle in (('line', 'PA0', peak * 1.25, True), ('neutral', 'PA4', peak * 1.25, True), ('link', 'PA6', peak * 1.25, False), ('panel', 'PA5', si(device['panel']['open_voltage']), False)):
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
                add([f'net:{net}', f'part:{chip}'], f'how late the reading of the {name} is', math.degrees(math.atan(2 * math.pi * si(circuit.device['rating']['frequency']) * late)), DEGREE, 'degrees')

        # 7. The pin that says where the chip starts from is held low, and the one that resets it has nothing that holds it there.
        boot = pins.get('BOOT0')
        if boot:
            add([f'net:{boot}', f'part:{chip}'], 'resistors that hold the start pin at ground', sum(1 for ref, a, b in resistors if {a, b} == {boot, 'GNDM'} and ohms(ref) <= 1e5), 1, '', 'at least')
            add([f'net:{boot}', f'part:{chip}'], 'resistors that pull the start pin up', sum(1 for ref, a, b in resistors if {a, b} == {boot, 'M33'}), 0, '')

    # 8. What leaks through the capacitors between the two sides goes through whoever touches the panel.
    sides = {'PV', 'PGND', 'GNDP'}
    across = [(ref, farads(ref)) for ref, a, b in caps if len({a, b} & sides) == 1 and types[parts[ref]['type']].get('kind') == 'cap-y']
    leak = sum(value for _, value in across) * 2 * math.pi * si(device['rating']['frequency']) * si(device['rating']['voltage']) * L('high_voltage')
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

    # 10. Each gate that switches has a resistor that holds it off, and one in series that its driver can feed.
    nets_of_outputs = {circuit.pins(ref).get(pin['name']) for ref in parts for pin in listed(ref) if pin['role'] == 'output'} - {None}
    for ref in circuit.of('fet-low', 'fet-high', 'fet-small'):
        gate, foot = circuit.pins(ref)['G'], circuit.pins(ref)['S']
        home = walk(circuit, foot, ties)
        add([f'part:{ref}', f'net:{gate}'], 'resistors that hold its gate off', sum(1 for r, a, b in resistors if gate in (a, b) and (b if a == gate else a) in home and 1e3 <= ohms(r) <= 1e5), 1, '', 'at least')
        series = [ohms(r) for r, a, b in resistors if gate in (a, b) and (b if a == gate else a) in nets_of_outputs]
        if circuit.kind(ref) != 'fet-small' and series:
            add([f'part:{ref}', f'net:{gate}'], 'what its driver gives at first', 12 / (series[0] + 1.0), 6.0, 'A')
            charge = GATE[circuit.kind(ref)]
            add([f'part:{ref}', f'net:{gate}'], 'how long its gate takes to fill', 2 * charge * (series[0] + 1.0) / 12 * 1e9, 100.0 if circuit.kind(ref) == 'fet-low' else 1000.0, 'ns')

    # 11. Nothing drives the gates until the program says so.
    if chip and circuit.pins(chip).get('PA10'):
        stop = circuit.pins(chip)['PA10']
        add([f'net:{stop}'], 'resistors that hold the drivers off while the chip starts', sum(1 for r, a, b in resistors if {a, b} == {stop, 'M33'} and ohms(r) <= 1e5), 1, '', 'at least')
        add([f'net:{stop}'], 'drivers that this line can stop', sum(1 for ref in chips if circuit.pins(ref).get('DIS') == stop), sum(1 for ref in chips if 'DIS' in circuit.pins(ref)), '', 'at least')

    # 12. Between the two switches of a leg there is a pause, and it is longer than a gate takes to empty.
    for ref in chips:
        pause = circuit.pins(ref).get('DT')
        if pause and pause != circuit.pins(ref).get('VCCI'):
            kohm = sum(ohms(r) for r, a, b in resistors if {a, b} == {pause, circuit.pins(ref).get('GND')}) / 1e3
            add([f'part:{ref}', f'net:{pause}'], 'the pause between its two switches', kohm * 10, 300.0, 'ns', 'at least')
            add([f'part:{ref}', f'net:{pause}'], 'the pause between its two switches, so that it stays under the program\'s own', kohm * 10, 5000.0, 'ns')

    # 13. Each chip has a capacitor of 100 nF or more at each supply pin, and nothing pulls its reset down for good.
    for ref in chips:
        for pin, ground in (('VCCI', 'GND'), ('VDDA', 'VSSA'), ('VDDB', 'VSSB'), ('VDD', 'VSS'), ('IN', 'GND'), ('+IN', '-IN')):
            high, foot = circuit.pins(ref).get(pin), circuit.pins(ref).get(ground)
            if high and foot:
                add([f'part:{ref}', f'net:{high}'], f'capacitance at its pin {pin}', sum(farads(c) for c, a, b in caps if {a, b} == {high, foot}) * 1e9, 90.0, 'nF', 'at least')
    if chip and circuit.pins(chip).get('NRST'):
        reset = circuit.pins(chip)['NRST']
        add([f'net:{reset}'], 'resistors that pull the reset down', sum(1 for r, a, b in resistors if reset in (a, b) and 'GNDM' in (a, b)), 0, '')

    # 14. The crystal's two capacitors suit it.
    for ref in (ref for ref in parts if parts[ref]['type'] == 'crystal'):
        sides = [sum(farads(c) for c, a, b in caps if net in (a, b) and 'GNDM' in (a, b)) for net in circuit.pins(ref).values() if net]
        for net, side in zip([net for net in circuit.pins(ref).values() if net], sides):
            add([f'part:{ref}', f'net:{net}'], 'capacitance at this side', side * 1e12, 33.0, 'pF')
            add([f'part:{ref}', f'net:{net}'], 'capacitance at this side, at least', side * 1e12, 8.0, 'pF', 'at least')

    # 15. A regulator with a divider gives the voltage that its net is called after.
    for ref in chips:
        back, out = circuit.pins(ref).get('FB'), circuit.pins(ref).get('OUT')
        if back and out:
            top = sum(ohms(r) for r, a, b in resistors if {a, b} == {back, out})
            low = [ohms(r) for r, a, b in resistors if {a, b} == {back, circuit.pins(ref).get('GND')}]
            gives = 1.173 * (1 + top / low[0]) if low else 99.0
            add([f'part:{ref}', f'net:{out}'], 'what it gives', gives, 13.5, 'V')
            add([f'part:{ref}', f'net:{out}'], 'what it gives, at least', gives, 10.5, 'V', 'at least')

    # 16. The program's numbers beside the parts that they speak of.
    control, plain = device['control'], lambda name: float(device['control'][name][0].split()[0])
    if 'relay_close' in control:
        for ref in circuit.of('relay'):
            # The program waits as long as the sheet says at most, and this much longer: for the bounces, and for the diode at the
            # coil, which keeps the contact closed for longer than the sheet says.
            add(f'part:{ref}', 'how much longer than its sheet says the program waits for it to close', si(control['relay_close']) * 1e3, 3.0, 'ms', 'at least')
            add(f'part:{ref}', 'how much longer than its sheet says the program waits for it to open', si(control['relay_open']) * 1e3, round(2 * circuit.figure(ref, 'release') * 1e3, 1), 'ms', 'at least')
    if 'weld_volts' in control:
        add('net:LINK', 'the link voltage from which the program calls a contact welded', si(control['weld_volts']), 45.0, 'V', 'at least')
        add('net:LINK', 'the same, well under what a welded one gives in a low mains', si(control['weld_volts']), 100.0, 'V')
    if 'wait' in control:
        add('device', 'how long it waits after a fault, at the highest frequency that counts as good (H10)', plain('wait') / (2 * si(control['high_frequency'])), L('wait'), 's', 'at least')
    if 'timer' in control and 'clock' in device['chip']:
        add('device', 'how far the timer is from the switching frequency', abs(si(device['chip']['clock']) / plain('timer') / si(device['stage']['switching']) - 1) * 100, 1.0, '%')
    if 'trim' in control:
        add('device', 'the current that the program asks for over the rated one (H3)', plain('trim'), 105.0, '%')
    if 'hot' in control and 'loose' in control:
        # 10 kohm at 25 degC. At 60 degC it has about 3 kohm, and at 110 about 750 ohm.
        add('device', 'the thermistor at which the program stops for heat, so that a hot day does not', si(control['hot']), 2500.0, 'ohm')
        add('device', 'the same, so that it stops before the parts are past their limits', si(control['hot']), 750.0, 'ohm', 'at least')
        add('device', 'the thermistor that counts as fallen off, so that a cold day does not', si(control['loose']) / 1e3, 250.0, 'kohm', 'at least')
    if chip and circuit.of('fet-high') and circuit.of('relay'):
        trace(circuit, add, chip, resistors, ties)

    # 22. The clamp's resistor takes what the leak of each transformer holds, over a half-cycle of the mains, and the switch stands
    # the voltage at which it does. Half of the energy at the peak, since the power goes with the square of the sine.
    burns = {}
    stage, panel = device['stage'], si(device['panel']['best_voltage'])
    for ref in circuit.of('fet-low') if 'leak' in stage else []:
        drain = circuit.pins(ref)['D']
        for d in circuit.of('diode'):
            a, k = circuit.ends(d)
            rows = [r for r, x, y in resistors if {x, y} == {k, 'PV'}] if a == drain else []
            if rows:
                rate, coil = si(stage['switching']), si(stage['magnetising'])
                peak = math.sqrt(2 * 2 * si(device['rating']['power']) / si(stage['share']) * 100 / si(stage['phases']) / (coil * rate)) if si(stage['share']) > 1 else math.sqrt(2 * 2 * si(device['rating']['power']) / si(stage['share']) / si(stage['phases']) / (coil * rate))
                leak = si(stage['leak']) / (100 if si(stage['leak']) > 1 else 1) * coil
                back = si(device['rating']['voltage']) * math.sqrt(2) * si(stage['primary']) / si(stage['secondary'])
                volts = back * 1.5
                for _ in range(60):
                    volts = math.sqrt(0.25 * leak * peak ** 2 * rate * volts / max(volts - back, 1.0) / sum(1 / ohms(r) for r in rows))
                    volts = max(volts, back * 1.05)
                for r in rows:
                    burns[r] = (volts, 0.25 * leak * peak ** 2 * rate / ohms(r) / sum(1 / ohms(q) for q in rows))     # ngspice gives 1.7 W where this says 1.8
                add([f'part:{ref}', *(f'part:{r}' for r in rows), f'net:{k}'], 'the voltage at which its clamp takes the energy of the leak', volts + panel, circuit.figure(ref, 'most_volts', 200.0), 'V')

    # 24. A chip that can be told to stop has to be told to run.
    for ref in chips:
        net = circuit.pins(ref).get('EN')
        if net:
            add([f'part:{ref}', f'net:{net}'], 'whether its pin EN is held up', int(bool(walk(circuit, net, resistors) & fed) and net not in returns), 1, '', 'at least')

    # 25. Each resistor stands the voltage across it and the heat in it, as small as its body is.
    spread(circuit, burns, resistors)
    for ref, (volts, watts) in sorted(burns.items()):
        body = next((row for name, row in BODY.items() if name in parts[ref]['type']), None)
        if body and volts > 20:
            add([f'part:{ref}'], 'the highest voltage across it', volts, body[0], 'V')
            add([f'part:{ref}'], 'the heat in it, beside what its body gives off at 85 degC', watts * 1e3, body[1] * 1e3, 'mW')

    # 26. A winding that fills a store through a diode: the diode points at the store.
    wound = {net for ref in circuit.of('transformer') for pin, net in circuit.pins(ref).items() if pin in ('AS',)}
    for ref in circuit.of('diode'):
        a, k = circuit.ends(ref)
        if len({a, k} & wound) == 1:
            add([f'part:{ref}', f'net:{k}'], 'whether it points from its winding to the store', int(a in wound), 1, '', 'at least')

    # 23. A rule that finds nothing to judge says nothing, and that looks like a pass. So each of these has to have judged something.
    if chip and circuit.of('fet-high') and circuit.of('relay'):
        for said in ('leads to a return', 'whether something feeds', 'loses in a half-cycle', 'diodes beside its coil', 'the current amplifier gives', 'a divider leads' if any('whether a divider' in f['what'] for f in findings) else 'the most that comes to the pin',
                     'hold its gate off', 'how long its gate takes', 'drivers off while the chip starts', 'the pause between its two', 'capacitance at its pin', 'what it gives', 'lowest voltage that comes', 'takes the energy of the leak', 'the highest voltage across it', 'from its winding to the store'):
            add('device', f'places where the rule "{said}" had something to judge', sum(1 for f in findings if said in f['what']), 1, '', 'at least')
    worst = [f for f in findings if not f['holds']]
    return station('small', f'{len(findings)} rules for the control board, and {len(worst)} broken' + (f', the first at {worst[0]["on"][0][5:]}' if worst else ''), findings)


# What the program takes each net of the chip for. `twin/src/firmware.rs` gives the firmware its pins by the same names, so two
# orders may trade pins of the chip and still come to the right switch.
ORDERS = {net: tuple(row) for net, row in BOARD['orders'].items() if net != 'about'}
READS = {net: tuple(row) for net, row in BOARD['reads'].items() if net != 'about'}


def trace(circuit, add, chip, resistors, ties):
    """Follows each order of the program from the chip to the switch that it moves, and each reading back to what it measures.

    The trip station runs the program against a model of the power stage that takes for granted that the two are joined as they should be.
    """
    parts, types, pins = circuit.parts, circuit.types, circuit.pins(chip)
    ohms = lambda ref: circuit.figure(ref, 'ohms', 0.0)
    listed = lambda ref: types[parts[ref]['type']].get('pins', [])
    small_ones = [row for row in resistors if ohms(row[0]) <= 1e3]
    power = [(ref, *circuit.ends(ref)) for ref in parts if circuit.kind(ref) in ('coil', 'fuse')]
    for ref in parts:
        if circuit.kind(ref) == 'choke':
            p = circuit.pins(ref)
            power += [(ref, p['A1'], p['A2']), (ref, p['B1'], p['B2'])]
    contacts = [(ref, circuit.pins(ref)['C1'], circuit.pins(ref)['C2']) for ref in circuit.of('relay')]
    shunts = [ref for ref in parts if parts[ref]['type'] == 'shunt' or types[parts[ref]['type']].get('kind') == 'shunt']
    terminal = {name: next((circuit.pins(ref).get(name) for ref in parts if parts[ref]['type'] == 'mains-terminal'), name) for name in ('L', 'N')}

    def reached(net):
        """Every gate that an order on this net comes to, through drivers and small resistors."""
        nets = walk(circuit, net, small_ones)
        for ref in parts:
            for going, coming in (('INA', 'OUTA'), ('INB', 'OUTB')):
                if circuit.pins(ref).get(going) in nets and circuit.pins(ref).get(coming):
                    nets = nets | walk(circuit, circuit.pins(ref)[coming], small_ones)
        return [ref for ref in circuit.of('fet-low', 'fet-high', 'fet-small') if circuit.pins(ref)['G'] in nets]

    # 17. Each order comes to one switch, the right one.
    has = lambda name: name if name in pins.values() else None
    ground = walk(circuit, 'GNDM', [row for row in ties if row[0] not in shunts])
    for order, (role, side) in ORDERS.items():
        net = has(order)
        moved = reached(net) if net else []
        right = []
        for ref in moved:
            p = circuit.pins(ref)
            if role == 'phase' and circuit.kind(ref) == 'fet-low':
                right += [(ref, t) for t in circuit.of('transformer') if circuit.pins(t)['SW'] == p['D']]
            if role in ('high', 'low') and circuit.kind(ref) == 'fet-high' and (p['D'] == 'LINK') == (role == 'high'):
                middle = p['S'] if role == 'high' else p['D']
                right += [(ref, side)] if terminal[side] in walk(circuit, middle, power + contacts) else []
            if role == 'relay' and circuit.kind(ref) == 'fet-small':
                right += [(ref, r) for r in circuit.of('relay') if p['D'] in (circuit.pins(r).get('A1'), circuit.pins(r).get('A2')) and terminal[side] in walk(circuit, circuit.pins(r)['C1'], power) | walk(circuit, circuit.pins(r)['C2'], power)]
        name = {'phase': f'the switch of phase {side + 1 if role == "phase" else ""}', 'high': f'the upper switch on the side of {side}', 'low': f'the lower switch on the side of {side}', 'relay': f'the relay of {side}'}[role]
        add([f'part:{chip}', *([f'net:{net}'] if net else []), *(f'part:{ref}' for ref in moved)], f'switches that its order for {name} moves, and no other', len(right) if len(moved) <= max(1, len(right)) else 0, 1, '', 'at least')
    phases = [tuple(reached(p)) for p in ('IN1', 'IN2') if has(p)]
    if len(phases) == 2 and len(circuit.of('fet-low')) > 1:
        add(f'part:{chip}', 'phases that have an order of their own', len(set(phases)), 2, '', 'at least')

    # 18. Each reading comes from what the program takes it for.
    rows = [row for row in resistors if ohms(row[0]) > 1e3]
    for reading, (name, net) in READS.items():
        begin, home = has(reading), ground | {'M33'}
        seen, queue = {begin}, [begin]
        while queue:
            at = queue.pop()
            for ref, a, b in rows:
                other = b if a == at else a if b == at else None
                if other and other not in seen | home:
                    seen.add(other)
                    if circuit.nets[other]['kind'] == 'divided':
                        queue.append(other)
        ends = {n for n in seen if n != begin and circuit.nets[n]['kind'] != 'divided'}
        asks = terminal.get(net, net)
        add([f'part:{chip}', f'net:{begin}'], f'whether it reads {name} on the house\'s side of the relays' if net in terminal else f'whether it reads {name}', int(any(asks in walk(circuit, end, [row for row in power if circuit.kind(row[0]) == 'fuse']) for end in ends)), 1, '', 'at least')
    current, shunted = has('VI'), {net for ref in shunts for net in circuit.ends(ref)}
    far = {b if a == current else a for _, a, b in resistors if current in (a, b)} - ground
    add([f'part:{chip}', f'net:{current}'], 'whether it reads the current at the far end of the shunt', int(bool(far & (shunted - ground)) or current in shunted - ground), 1, '', 'at least')
    heat = has('TH')
    both = [ref for ref in parts if 'thermistor' in parts[ref]['type'] and heat in circuit.pins(ref).values() and ground & set(circuit.pins(ref).values())]
    add([f'part:{chip}', f'net:{heat}'], 'thermistors between the pin for heat and ground, with a resistor above them', min(len(both), sum(1 for _, a, b in resistors if {a, b} == {heat, 'M33'})), 1, '', 'at least')

    # 19. What feeds a supply pin has a voltage that the pin can use.
    volts = {}
    for ref in parts:
        for p in listed(ref):
            if p['role'] == 'power_out' and circuit.pins(ref).get(p['name']):
                volts[circuit.pins(ref)[p['name']]] = si(p['min'])
    if 'PV' in circuit.nets:
        volts['PV'] = 22.0
    near = [row for row in resistors if ohms(row[0]) <= 100] + [(ref, *circuit.ends(ref)) for ref in parts if 'fuse' in parts[ref]['type'] or circuit.kind(ref) == 'fuse']
    for net, v in list(volts.items()):
        for other in walk(circuit, net, near):
            volts[other] = max(v, volts.get(other, 0.0))
    for ref in circuit.of('diode'):
        a, k = circuit.ends(ref)
        if a in volts and k not in volts:
            volts[k] = volts[a] - 1.0
    for ref in parts:
        for p in listed(ref):
            net = circuit.pins(ref).get(p['name'])
            if p['role'] == 'power_in' and p.get('min') and net in volts:
                add([f'part:{ref}', f'net:{net}'], f'the lowest voltage that comes to its pin {p["name"]}', volts[net], si(p['min']), 'V', 'at least')

    # 20. A driver keeps the two switches of one leg apart, and lets the two phases overlap, which they do at more than half a period.
    for ref in parts:
        p = circuit.pins(ref)
        if p.get('OUTA') and p.get('OUTB') and 'DT' in p:
            kinds = {circuit.kind(m) for pin in ('INA', 'INB') for m in reached(p.get(pin))}
            if kinds == {'fet-low'}:
                add([f'part:{ref}', f'net:{p["DT"]}'], 'whether it lets its two phases overlap', int(p['DT'] == p.get('VCCI')), 1, '', 'at least')
            if kinds == {'fet-high'}:
                add([f'part:{ref}', f'net:{p["DT"]}'], 'whether it keeps the two switches of its leg apart', int(p['DT'] != p.get('VCCI')), 1, '', 'at least')

    # 21. The program may ask for enough current for the rated power at the lowest mains that counts as good, and it looks for a
    # welded contact for as long as the link takes to fill.
    control, rating = circuit.device['control'], circuit.device['rating']
    if 'most_current' in control:
        add('device', 'the most current that the program allows, beside the peak at rated power in the lowest good mains', si(control['most_current']), round(si(rating['power']) / (L('low_voltage') * si(rating['voltage'])) * math.sqrt(2), 2), 'A', 'at least')
    if 'weld_check' in control:
        add('device', 'how long the program looks for a welded contact: two cycles of the mains', si(control['weld_check']) * 1e3, 33.3, 'ms', 'at least')
