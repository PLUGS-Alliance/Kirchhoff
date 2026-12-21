#!/usr/bin/env python3
"""The trial of 20 December again, on the guard as it is now: seven classes and a pause.

    python3 control/trials/seven.py [far near above aside sag wait]

`step` is `next` of Kirchhoff's control/specs/Lib.antt (branch guard-promises), written again in Python. The trial before it
had three readings, good, near and far. Here each of the seven classes is a reading, and what
the outside sees of a guard is two things: whether it has tripped, and whether it pauses.

It makes the smallest machine that behaves as `next` does at small limits, then every copy of it with one step that goes
to another state. A copy that behaves the same from the start is no wrong guard, and is left out. Of the rest it counts
how many keep the guard's theorems, asked from outside as the trial asked them, and how many of those are unsafe: some
readings leave the copy running where the right guard has tripped.
"""
import collections, itertools, sys

CLASSES = 'GLHAFSW'          # Good, Low, High, Aside, Far, Sag, Swell
BAD = CLASSES[1:]
PAUSES = {'S', 'W'}


class Limits:
    def __init__(self, far, near, above, aside, sag, wait):
        self.far, self.near, self.above, self.aside, self.sag, self.wait = far, near, above, aside, sag, wait

    def allowed(self, c):
        return {'G': 0, 'L': self.near, 'H': self.above, 'A': self.aside, 'F': self.near, 'S': self.sag, 'W': self.above}[c]

    def __str__(self):
        return f'far {self.far}, near {self.near}, above {self.above}, aside {self.aside}, sag {self.sag}, wait {self.wait}'


START = (True, False, 0, 0, 0)    # tripped, paused, far, near, good


def step(l, g, c):
    """`next l g c` of the specification."""
    tripped, paused, far, near, good = g
    if c == 'G':
        if tripped:
            return (False, False, 0, 0, 0) if l.wait <= good else (True, False, 0, 0, good + 1)
        return (False, False, 0, 0, good)
    if c == 'F':
        far_full, near_full = l.far <= far, l.near <= near
        return (True if far_full else (True if near_full else tripped), False, far if far_full else far + 1,
                near if near_full else near + 1, 0)
    most = l.allowed(c)                      # `band g most pause`
    full = most <= near
    return (True if full else tripped, c in PAUSES, 0, near if full else near + 1, 0)


def machine(l):
    number, order, after = {START: 0}, [START], []
    for state in order:
        row = []
        for c in CLASSES:
            new = step(l, state, c)
            if new not in number:
                number[new] = len(order)
                order.append(new)
            row.append(number[new])
        after.append(row)
    return after, [(s[0], s[1]) for s in order]


def smallest(after, shows):
    """Moore's method: splits the states by what they show, then by where each reading takes them, until nothing splits."""
    n = len(after)
    names = {}
    block = [names.setdefault(s, len(names)) for s in shows]
    while True:
        keys = {}
        new = [keys.setdefault((block[s], tuple(block[t] for t in after[s])), len(keys)) for s in range(n)]
        if len(keys) == len(set(block)):
            break
        block = new
    first, order = {}, []
    for s in range(n):                       # numbered in the order that they are met, the start first
        if block[s] not in first:
            first[block[s]] = len(order)
            order.append(s)
    return [[first[block[t]] for t in after[s]] for s in order], [shows[s] for s in order]


def run(after, state, word):
    for c in word:
        state = after[state][CLASSES.index(c)]
    return state


def apart(one, two):
    (a, sa), (b, sb) = one, two
    seen, queue = {(0, 0)}, collections.deque([(0, 0)])
    while queue:
        s, t = queue.popleft()
        if sa[s] != sb[t]:
            return True
        for k in range(len(CLASSES)):
            pair = (a[s][k], b[t][k])
            if pair not in seen:
                seen.add(pair)
                queue.append(pair)
    return False


def unsafe(right, other):
    """Some readings leave the other one running, and not tripped, where the right one has tripped."""
    (a, sa), (b, sb) = right, other
    seen, queue = {(0, 0)}, [(0, 0)]
    while queue:
        s, t = queue.pop()
        if sa[s][0] and not sb[t][0]:
            return True
        for k in range(len(CLASSES)):
            pair = (a[s][k], b[t][k])
            if pair not in seen:
                seen.add(pair)
                queue.append(pair)
    return False


def reachable(after):
    seen, todo = {0}, [0]
    while todo:
        s = todo.pop()
        for t in after[s]:
            if t not in seen:
                seen.add(t)
                todo.append(t)
    return sorted(seen)


def old(after, shows, l):
    """The seven theorems on the guard in control/specs/Lib.antt, asked from outside, from every state that readings reach.
    The first four are the trial's. Gives the name of the first one that fails, or None."""
    tripped = [s[0] for s in shows]
    G = CLASSES.index('G')
    states = reachable(after)
    for s in states:
        if not tripped[run(after, s, 'F' * (l.far + 1))]:
            return 'NeverMisses'
        if not tripped[s]:
            t, seen = s, set()
            while t not in seen:
                if tripped[t]:
                    return 'NeverCriesWolf'
                seen.add(t)
                t = after[t][G]
            if any(tripped[run(after, after[s][G], 'F' * n)] for n in range(min(l.far, l.near) + 1)):
                return 'ForgivesShort'
        for k, c in enumerate(CLASSES):
            if c == 'G':
                continue
            t = after[s][k]                                    # a state just after a reading that isn't good: its good count is 0
            if tripped[t] and not all(tripped[run(after, t, 'G' * n)] for n in range(l.wait + 1)):
                return 'StaysOff'
    if not all(tripped[run(after, 0, 'G' * n)] for n in range(l.wait + 1)):
        return 'StaysOff'
    for s in states:
        for c in BAD:
            if not tripped[run(after, s, c * (l.allowed(c) + 1))]:
                return 'NeverMissesBand'
        if not tripped[s]:
            for c in BAD:
                if c == 'F':
                    continue
                if any(tripped[run(after, after[s][G], c * n)] for n in range(l.allowed(c) + 1)):
                    return 'RidesThrough'
        for k, c in enumerate(CLASSES):
            if shows[after[s][k]][1] != (c in PAUSES):
                return 'PausesWhen'
    return None


def first_four(after, shows, l):
    """The trial's four: NeverMisses, NeverCriesWolf, ForgivesShort and StaysOff."""
    found = old(after, shows, l)
    if found in ('NeverMisses', 'NeverCriesWolf', 'ForgivesShort', 'StaysOff'):
        return found
    return None


def promise_a(after, shows, l):
    """A run of readings that are all not good, of any mix, trips it once it is longer than the most that `allowed` gives any
    class in it. Asked of each set of classes, from every state that readings reach."""
    tripped = [s[0] for s in shows]
    states = reachable(after)
    for size in range(1, len(BAD) + 1):
        for some in itertools.combinations(BAD, size):
            most = max(l.allowed(c) for c in some)
            ks = [CLASSES.index(c) for c in some]
            now = set(states)
            for _ in range(most + 1):
                now = {after[s][k] for s in now for k in ks}
            if not all(tripped[s] for s in now):
                return False
    return True


def promise_each(after, shows, l):
    """EachTrips, the same reading by reading: in a run of readings that aren't good, a reading trips it once as many readings of
    the run stand before it as its own class allows in a row."""
    tripped = [s[0] for s in shows]
    now = set(reachable(after))
    ks = [CLASSES.index(c) for c in BAD]
    for m in range(max(l.allowed(c) for c in BAD) + 1):
        for c in BAD:
            if l.allowed(c) <= m and not all(tripped[after[t][CLASSES.index(c)]] for t in now):
                return False
        now = {after[t][k] for t in now for k in ks}
    return True


def promise_b(after, shows, l):
    """A tripped guard stays tripped after any reading that isn't good. That its good count goes back to zero shows from
    outside as StaysOff after such a reading, which the old theorems ask already."""
    tripped = [s[0] for s in shows]
    return all(tripped[after[s][CLASSES.index(c)]] for s in reachable(after) if tripped[s] for c in BAD)


def promise_c(after, shows, l):
    """`wait + 1` good readings in a row leave it running, from any state."""
    tripped = [s[0] for s in shows]
    return not any(tripped[run(after, s, 'G' * (l.wait + 1))] for s in reachable(after))


def trial(l, tell=print):
    after, shows = smallest(*machine(l))
    n = len(after)
    right = (after, shows)
    assert old(after, shows, l) is None and promise_a(after, shows, l) and promise_each(after, shows, l) and promise_b(after, shows, l) and promise_c(after, shows, l)
    wrong, kept4, kept = 0, [], []
    for s, k, t in itertools.product(range(n), range(len(CLASSES)), range(n)):
        if t == after[s][k]:
            continue
        bad = [row[:] for row in after]
        bad[s][k] = t
        if not apart(right, (bad, shows)):
            continue
        wrong += 1
        if first_four(bad, shows, l) is None:
            kept4.append(bad)
            if old(bad, shows, l) is None:
                kept.append(bad)
    rows = []

    def count(name, left):
        bad = sum(unsafe(right, (m, shows)) for m in left)
        rows.append((name, len(left), bad))
        return left

    count("the trial's four theorems", kept4)
    count('the seven theorems in Lib.antt now', kept)
    a = count('and RunTrips (A)', [m for m in kept if promise_a(m, shows, l)])
    count('and OnlyGoodRestarts (B)', [m for m in kept if promise_b(m, shows, l)])
    count('and RunTrips and OnlyGoodRestarts', [m for m in a if promise_b(m, shows, l)])
    e = count('and EachTrips (A, reading by reading)', [m for m in a if promise_each(m, shows, l)])
    eb = count('and EachTrips, RunTrips and OnlyGoodRestarts', [m for m in e if promise_b(m, shows, l)])
    count('and GoodRestarts too', [m for m in eb if promise_c(m, shows, l)])
    tell(f'limits: {l}. The smallest machine has {n} states, and {wrong:,} guards have one wrong step.')
    for name, through, bad in rows:
        tell(f'  {name:46} {through:6,} get through, {bad:6,} of them unsafe')
    return n, wrong, rows


if __name__ == '__main__':
    if len(sys.argv) == 7:
        trial(Limits(*map(int, sys.argv[1:])))
    else:
        for numbers in ((2, 3, 2, 4, 1, 2), (1, 3, 2, 4, 2, 2), (3, 6, 4, 8, 2, 5)):
            trial(Limits(*numbers))
