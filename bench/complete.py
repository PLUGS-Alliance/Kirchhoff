"""Is the design whole? A list of what an inverter of this class has to do, and for each one whether a part is there, in the
right place, and rated for it. A circuit can work on paper without half of these, and that is how a paper design hides a gap.

A missing function marked `must` fails the design. The others lower its score.
"""
import math
from deck import Circuit, si
from spec import L, T     # every limit comes from the pinned specification, under the run's profile

WAY = ('coil', 'choke', 'fuse', 'relay')


def mains_current(circuit):
    """The greatest steady current: the rated power at 90 % of the rated voltage."""
    return si(circuit.device['rating']['power']) / (si(circuit.device['rating']['voltage']) * 0.9)


def cut(circuit, refs, start):
    """The nets that a net reaches through the power path when these parts are open."""
    seen, queue = {start}, [start]
    while queue:
        net = queue.pop()
        for ref in circuit.parts:
            kind = circuit.kind(ref)
            if ref in refs or kind not in WAY + ('fet-high', 'diode', 'transformer', 'fet-low') and circuit.parts[ref].get('plain') != 'shunt':
                continue
            for a, b in (circuit.joins(ref) or ([circuit.ends(ref)] if circuit.parts[ref].get('plain') == 'shunt' else [])):
                for one, other in ((a, b), (b, a)):
                    if one == net and other not in seen:
                        seen.add(other)
                        queue.append(other)
    return seen


def functions(circuit):
    """(name, must, weight, the requirement behind it, what is wrong or '' when it is there, the parts that do it)"""
    c, rows = circuit, []
    amps = mains_current(c)
    of = c.of
    ends = lambda ref: set(c.ends(ref))
    # A device file says by the name of a type what a catalogue says by its kind.
    own = lambda ref: c.types[c.parts[ref]['type']].get('kind') or {'film-x2': 'film-x2', 'film-x2-small': 'film-x2', 'bulk': 'bulk'}.get(c.parts[ref]['type'])
    figure = lambda ref, name, other=0.0: c.figure(ref, name, other)
    to_l = {net for net in c.power if c.series(WAY, net, 'L') is not None}
    to_n = {net for net in c.power if c.series(WAY, net, 'N') is not None}
    across = lambda ref: len(ends(ref) & to_l) == 1 and len(ends(ref) & to_n) == 1
    add = lambda name, must, weight, why, wrong, parts: rows.append({'function': name, 'must': must, 'weight': weight, 'why': why, 'wrong': wrong, 'parts': sorted(parts)})

    # A contact that opens each line, each behind an output of its own, so that one welded contact can be found and leaves the other.
    relays = of('relay')
    for side, start, others in (('line', 'L', to_l), ('neutral', 'N', to_n)):
        there = [ref for ref in relays if ends(ref) <= others]
        left = cut(c, there, start)
        wrong = ''
        if not there:
            wrong = f'no relay stands in the {side}'
        elif 'LINK' in left or 'HRET' in left:
            wrong = f'with {" and ".join(there)} open, the {side} still reaches the bridge'
        else:
            weak = [ref for ref in there if (figure(ref, 'contact_amps') or figure(ref, 'most_amps')) < L('current_headroom') * amps]
            near = [ref for ref in there if figure(ref, 'contact_volts', 250) < L('most_line_voltage')]
            wrong = f'{weak[0]} carries too little current' if weak else f'{near[0]} is for a lower voltage' if near else ''
        add(f'a contact that opens the {side}', True, 3, 'H11: unplugged, or the mains gone, both lines are open within 100 ms', wrong, there)
    coils = {c.pins(ref).get('COIL') or c.pins(ref).get('A2') for ref in relays}
    add('two contacts that the program can move one at a time', True, 2, 'H11: also with one relay welded, so the program has to find a welded one', '' if len(coils) >= 2 else 'both contacts move together, or there is only one' if relays else 'there is no relay', relays)

    fuses = [ref for ref in of('fuse') if c.parts[ref]['type'] != 'chip-fuse']
    first = [ref for ref in fuses if 'L' in ends(ref)]
    wrong = 'nothing melts when the inverter shorts the line'
    if first:
        rated, breaks = figure(first[0], 'rated', 4.0), figure(first[0], 'breaking', 1500.0)
        wrong = f'{first[0]} is rated at {rated:g} A, and the current is {amps:.2f} A' if rated < L('current_headroom') * amps else f'{first[0]} breaks {breaks:g} A, and a home outlet can give {L("fault_current"):g} A or more' if breaks < L('fault_current') else ''
    add('a fuse between the line and the inverter', True, 2, 'H17: the product standard asks what a short inside does', wrong, first)
    before = [ref for ref in c.parts if ref not in first and c.kind(ref) not in ('mains', 'res') and 'L' in c.pins(ref).values()]
    add('every part across the line behind the fuse', False, 1.5, 'a varistor wears out and then shorts, and before the fuse only the breaker of the house stops that', f'{before[0]} stands before it' if first and before else '' if first else 'there is no fuse', before)

    mov = [ref for ref in of('varistor') if across(ref)]
    outside = [ref for ref in mov if ends(ref) & (cut(c, relays, 'L') | cut(c, fuses, 'L')) and ends(ref) & cut(c, relays, 'N')]
    good = [ref for ref in outside if figure(ref, 'most_volts', 150) >= L('most_line_voltage') and figure(ref, 'most_surge', 6000) >= L('outside_surge')]
    add('a surge part across the mains, outside the relays', True, 2, 'H17: the utility-interactive tests send 6 kV and 3 kA into the plug', '' if good else 'there is none' if not mov else 'it stands behind the relays' if not outside else f'{outside[0]} is rated for too little voltage or surge', mov)

    isolated = [ref for ref in of('transformer')]
    add('insulation between the panel and the mains', True, 2, 'H15 and H16: the panel\'s frame and wires can be touched', '' if isolated else 'no transformer stands between', isolated)
    bad_y = [ref for ref in c.parts if c.kind(ref) == 'cap' and own(ref) != 'cap-y' and ends(ref) & {'PV', 'PGND', 'SW1', 'SW2'} and ends(ref) & (to_l | to_n | {'LINK', 'HRET', 'BRET'})]
    add('only capacitors of class Y across that insulation', True, 2, 'H16: what leaks through them goes through a person', f'{bad_y[0]} is none' if bad_y else '', [ref for ref in c.parts if own(ref) == 'cap-y'])

    x_caps = [ref for ref in of('cap') if across(ref)]
    plain = [ref for ref in x_caps if own(ref) != 'film-x2']
    add('only capacitors of class X across the mains', True, 2, 'H17: one that fails there starts a fire', f'{plain[0]} is none' if plain else '', x_caps)
    farads = sum(c.figure(ref, 'value') if 'value' in c.parts[ref] else c.figure(ref, 'capacitance') for ref in x_caps)
    drains = [ref for ref in of('res') if c.figure(ref, 'ohms', 0.0) and c.figure(ref, 'ohms') < L('drain_most') and ends(ref) & (to_l | to_n) and not ends(ref) & {'BRET', 'HRET'}]
    add('resistors that empty the filter', False, 1.5, 'H11: under 34 V within 100 ms', '' if drains or farads < 100e-9 else 'nothing empties its capacitors but the sensing', drains)

    chokes = [ref for ref in of('choke') if {c.pins(ref)['A1'], c.pins(ref)['A2']} <= to_l | to_n and figure(ref, 'most_mean', 4.0) >= amps]
    add('a common-mode choke that carries the current', False, 1, 'H20: radio noise', '' if chokes else 'there is none, or it carries too little', chokes)
    add('capacitors of class X in the filter', False, 1, 'H20: radio noise', '' if x_caps else 'there is none', x_caps)
    y_caps = [ref for ref in c.parts if own(ref) == 'cap-y' and ends(ref) & {'PV', 'PGND'}]
    add('a way back for the noise across the insulation', False, 1, 'H20: radio noise', '' if y_caps else 'no capacitor of class Y joins the two sides', y_caps)
    coils_ = [ref for ref in of('coil')]
    add('a coil between the bridge and the mains', False, 1, 'H13: distortion', '' if coils_ else 'there is none', coils_)

    for ref in of('fet-low'):
        drain = c.pins(ref)['D']
        clamps = [other for other in c.parts if other != ref and drain in c.pins(other).values() and c.kind(other) in ('diode', 'tvs', 'cap', 'res')]
        add(f'a clamp at {ref}', False, 1, 'the transformer\'s leakage hits the switch in each period', '' if clamps else f'nothing takes what the leakage holds at {ref}', clamps)
    bulk = [ref for ref in of('cap') if ends(ref) == {'PV', 'PGND'}]
    store = sum(c.figure(ref, 'value') if 'value' in c.parts[ref] else c.figure(ref, 'capacitance') for ref in bulk)
    volts, watts = si(c.device['panel']['best_voltage']), si(c.device['rating']['power']) / 0.93
    swing = watts / (2 * math.pi * 120 * max(store, 1e-9) * volts)
    add('a store that holds the panel still between the mains\' peaks', False, 1.5, 'M3: a panel that swings gives less', '' if swing < L('panel_swing') * volts else f'the panel swings by {swing:.1f} V, and more than {L("panel_swing"):.1%} costs 2 % of its energy', bulk)
    fast = [ref for ref in bulk if own(ref) != 'bulk']
    add('a fast capacitor beside the stage', False, 0.5, 'the electrolytic ones are too slow for the switching', '' if fast else 'there is none', fast)
    return rows


def ratings(circuit):
    """The steady ratings that no deck looks at: (part, what, seen, most, unit)."""
    c, rows, amps = circuit, [], mains_current(circuit)
    to_l = {net for net in c.power if c.series(WAY, net, 'L') is not None}
    to_n = {net for net in c.power if c.series(WAY, net, 'N') is not None}
    for ref in c.parts:
        kind = c.kind(ref)
        ends = set(c.ends(ref)) if kind in ('coil', 'relay', 'fuse', 'varistor', 'cap', 'tvs') else set()
        if kind in ('coil', 'relay', 'fuse') and c.parts[ref]['type'] != 'chip-fuse' and ends <= to_l | to_n:
            rows.append((ref, 'steady current', amps, {'coil': c.figure(ref, 'most_mean', 3.8), 'relay': c.figure(ref, 'contact_amps', 16), 'fuse': c.figure(ref, 'rated', 4.0) * 0.8}[kind], 'A'))
        if kind == 'choke':
            rows.append((ref, 'steady current', amps, c.figure(ref, 'most_mean', 4.0), 'A'))
        if kind == 'varistor' and len(ends & to_l) == 1 and len(ends & to_n) == 1:
            rows.append((ref, 'steady voltage', L('most_line_voltage'), c.figure(ref, 'most_volts', 150), 'V'))
    cans = [ref for ref in c.of('cap') if c.types[c.parts[ref]['type']].get('kind') == 'bulk' or c.parts[ref]['type'] == 'bulk']
    if cans:
        watts, volts = si(c.device['rating']['power']) / 0.93, si(c.device['panel']['best_voltage'])
        rows += [(ref, 'ripple current at 120 Hz', watts / volts / math.sqrt(2) / len(cans), c.figure(ref, 'most_ripple', 2.72), 'A') for ref in cans]
    return rows


def completeness(circuit):
    """The share of the functions that are there, by weight, and the ones without which the design fails."""
    rows = functions(circuit)
    whole = sum(row['weight'] for row in rows)
    there = sum(row['weight'] for row in rows if not row['wrong'])
    return {'share': round(there / whole, 4), 'missing': [row for row in rows if row['wrong']], 'fails': [row['function'] for row in rows if row['wrong'] and row['must']], 'functions': rows}
