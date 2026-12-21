"""Kept only for the grading group's Python, and retired with it (BENCH-IN-RATTLE.md): bench/classspec.py,
bench/scorecard.py and bench/faults/faults.py draw from `Draw`, and stages/common.py imports it. The stages draw from
draw/, the Draw port in Rattle, since 21 December 2026. `python3 stages/draw.py` still prints the golden values that
draw/src/tests.rs holds.

The Draw port: one random-number generator for every stage, the same in Python and in Rattle (`draw/`).

A stage asks this file for its random numbers and nothing else. The Rattle crate `draw/` gives the same integers bit for
bit, and the same doubles to within 1e-15 relative (the logarithm in the normal's tails may differ by one unit in the
last place between libraries).

The methods, and where each comes from:

- **The generator** is xoshiro256** (D. Blackman and S. Vigna, "Scrambled linear pseudorandom number generators", ACM
  Transactions on Mathematical Software 47(4), 2021). Its state is four 64-bit words; one step gives one 64-bit word.
- **The seed** fills the state through SplitMix64 (G. Steele, D. Lea and C. Flood, "Fast splittable pseudorandom number
  generators", OOPSLA 2014), as Blackman and Vigna advise. A seed with a salt, such as `(7, 'house')`, is first turned into
  one 64-bit word by FNV-1a over the bytes of the text `7:house` (G. Fowler, L. Noll, K.-P. Vo and D. Eastlake, "The
  FNV non-cryptographic hash algorithm", IETF draft-eastlake-fnv, 2012-2024). FNV-1a is no defence against a chosen salt;
  it only keeps the stages' streams apart.
- **A uniform double** in [0, 1) is the top 53 bits of one word, times 2^-53 (Blackman and Vigna, section 10). Every
  value is a multiple of 2^-53, so it is exact.
- **A normal draw** takes one word, makes the open-interval uniform u = (2 k + 1) 2^-53 from its top 52 bits k, and returns
  the inverse of the normal distribution function at u by Algorithm AS 241, PPND16 (M. Wichura, "Algorithm AS 241: The
  percentage points of the normal distribution", Applied Statistics 37(3), 1988), whose relative error is about 1e-16.
  The evaluation order is CPython's `statistics._normal_dist_inv_cdf`, so the two agree. u is never 0 or 1, and
  u and 1 - u are both exact, so the draws are symmetric about 0.
- **A bounded integer** in [0, n) is Lemire's multiply-and-shift with rejection, which has no bias (D. Lemire, "Fast
  random integer generation in an interval", ACM Transactions on Modeling and Computer Simulation 29(1), 2019).
- **A choice** from a list is the item at a bounded integer.

Arrays are filled in row-major order, one word for each value, as numpy fills them. Nothing here reads the clock.

    python3 stages/draw.py     # the self-test, and the golden values that draw/'s tests hold
"""
import array

import numpy as np

M64 = (1 << 64) - 1
TWO_53 = 2.0 ** -53


def splitmix64(state):
    """One step of SplitMix64: the next state and the word it gives."""
    state = (state + 0x9E3779B97F4A7C15) & M64
    z = state
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
    return state, z ^ (z >> 31)


def fnv1a64(data):
    """FNV-1a, 64 bits, over bytes."""
    h = 0xCBF29CE484222325
    for byte in data:
        h ^= byte
        h = (h * 0x100000001B3) & M64
    return h


def seed_word(seed, salt=None):
    """The one 64-bit word a seed and an optional salt stand for."""
    if salt is None:
        return int(seed) & M64
    return fnv1a64(f'{seed}:{salt}'.encode())


def rotl(x, k):
    return ((x << k) | (x >> (64 - k))) & M64


def xoshiro_next(s):
    """One step of xoshiro256**: the word it gives and the next state, from a state of four words."""
    s0, s1, s2, s3 = s
    result = (rotl((s1 * 5) & M64, 7) * 9) & M64
    t = (s1 << 17) & M64
    s2 ^= s0
    s3 ^= s1
    s1 ^= s2
    s0 ^= s3
    s2 ^= t
    s3 = rotl(s3, 45)
    return result, (s0, s1, s2, s3)


# AS 241, PPND16. The constants are Wichura's, as CPython's statistics module has them.
_A = (2.5090809287301226727e+3, 3.3430575583588128105e+4, 6.7265770927008700853e+4, 4.5921953931549871457e+4,
      1.3731693765509461125e+4, 1.9715909503065514427e+3, 1.3314166789178437745e+2, 3.3871328727963666080e+0)
_B = (5.2264952788528545610e+3, 2.8729085735721942674e+4, 3.9307895800092710610e+4, 2.1213794301586595867e+4,
      5.3941960214247511077e+3, 6.8718700749205790830e+2, 4.2313330701600911252e+1, 1.0)
_C = (7.74545014278341407640e-4, 2.27238449892691845833e-2, 2.41780725177450611770e-1, 1.27045825245236838258e+0,
      3.64784832476320460504e+0, 5.76949722146069140550e+0, 4.63033784615654529590e+0, 1.42343711074968357734e+0)
_D = (1.05075007164441684324e-9, 5.47593808499534494600e-4, 1.51986665636164571966e-2, 1.48103976427480074590e-1,
      6.89767334985100004550e-1, 1.67638483018380384940e+0, 2.05319162663775882187e+0, 1.0)
_E = (2.01033439929228813265e-7, 2.71155556874348757815e-5, 1.24266094738807843860e-3, 2.65321895265761230930e-2,
      2.96560571828504891230e-1, 1.78482653991729133580e+0, 5.46378491116411436990e+0, 6.65790464350110377720e+0)
_F = (2.04426310338993978564e-15, 1.42151175831644588870e-7, 1.84631831751005468180e-5, 7.86869131145613259100e-4,
      1.48753612908506148525e-2, 1.36929880922735805310e-1, 5.99832206555887937690e-1, 1.0)


def _horner(c, r):
    """((c0 r + c1) r + c2) ... + c7, in that order."""
    acc = c[0] * r + c[1]
    for k in c[2:]:
        acc = acc * r + k
    return acc


def ndtri(p):
    """The inverse of the standard normal distribution function, for 0 < p < 1, by AS 241 (PPND16). `p` is an array
    or a number; the arithmetic is the same either way, step for step."""
    p = np.asarray(p, dtype=float)
    q = p - 0.5
    central = np.abs(q) <= 0.425
    rc = 0.180625 - q * q
    x_mid = (_horner(_A, rc) * q) / _horner(_B, rc)
    tail = np.where(q <= 0.0, p, 1.0 - p)
    with np.errstate(divide='ignore', invalid='ignore'):
        r = np.sqrt(-np.log(np.where(central, 0.5, tail)))
    near = r <= 5.0
    rn = r - 1.6
    rf = r - 5.0
    x_tail = np.where(near, _horner(_C, rn) / _horner(_D, rn), _horner(_E, rf) / _horner(_F, rf))
    x_tail = np.where(q < 0.0, -x_tail, x_tail)
    return np.where(central, x_mid, x_tail)


def _shape(size):
    if size is None:
        return None, 1
    shape = (int(size),) if np.isscalar(size) else tuple(int(k) for k in size)
    count = 1
    for k in shape:
        count *= k
    return shape, count


class Draw:
    """A stream of random numbers from a seed, and a salt that keeps one part's stream apart from another's."""

    def __init__(self, seed, salt=None):
        state = seed_word(seed, salt)
        words = []
        for _ in range(4):
            state, z = splitmix64(state)
            words.append(z)
        self.s = tuple(words)

    # ---- words ----
    def u64(self):
        word, self.s = xoshiro_next(self.s)
        return word

    def _words(self, count):
        """`count` words in order, as a numpy array. The loop steps the state and keeps s1; numpy then scrambles each
        kept s1 as xoshiro_next does, rotl(5 s1, 7) 9, which is the same arithmetic modulo 2^64."""
        s0, s1, s2, s3 = self.s
        kept = array.array('Q')
        keep = kept.append
        for _ in range(count):
            keep(s1)
            t = (s1 << 17) & M64
            s2 ^= s0
            s3 ^= s1
            s1 ^= s2
            s0 ^= s3
            s2 ^= t
            s3 = ((s3 << 45) & M64) | (s3 >> 19)
        self.s = (s0, s1, s2, s3)
        x = np.frombuffer(kept, dtype=np.uint64) * np.uint64(5)
        x = (x << np.uint64(7)) | (x >> np.uint64(57))
        return x * np.uint64(9)

    def u64s(self, count):
        return [int(w) for w in self._words(count)]

    # ---- doubles ----
    def random(self, size=None):
        """Uniform in [0, 1): the top 53 bits of a word, times 2^-53."""
        shape, count = _shape(size)
        if shape is None:
            return (self.u64() >> 11) * TWO_53
        return ((self._words(count) >> np.uint64(11)).astype(float) * TWO_53).reshape(shape)

    def uniform(self, low=0.0, high=1.0, size=None):
        """low + (high - low) u, as numpy and Python's random module both write it."""
        return low + (high - low) * self.random(size)

    def _open(self, size):
        """Uniform in (0, 1), never 0 or 1: (2 k + 1) 2^-53 from the top 52 bits k of a word."""
        shape, count = _shape(size)
        if shape is None:
            return np.array([((self.u64() >> 12) * 2 + 1) * TWO_53])
        k = self._words(count) >> np.uint64(12)
        return ((k * np.uint64(2) + np.uint64(1)).astype(float) * TWO_53).reshape(shape)

    def standard_normal(self, size=None):
        z = ndtri(self._open(size))
        return float(z[0]) if size is None else z

    def normal(self, loc=0.0, scale=1.0, size=None):
        """loc + scale z."""
        return loc + scale * self.standard_normal(size)

    def gauss(self, mu=0.0, sigma=1.0):
        return self.normal(mu, sigma)

    # ---- integers ----
    def below(self, n):
        """An integer in [0, n), without bias (Lemire 2019, algorithm 5)."""
        n = int(n)
        if n <= 0:
            raise ValueError('below needs n > 0')
        m = self.u64() * n
        low = m & M64
        if low < n:
            floor = ((1 << 64) - n) % n
            while low < floor:
                m = self.u64() * n
                low = m & M64
        return m >> 64

    def integers(self, low, high=None, size=None):
        """Integers in [low, high), as numpy's Generator.integers."""
        if high is None:
            low, high = 0, low
        shape, count = _shape(size)
        if shape is None:
            return int(low) + self.below(high - low)
        return np.array([int(low) + self.below(high - low) for _ in range(count)], dtype=np.int64).reshape(shape)

    def choice(self, items, size=None):
        """One item, or an array of `size` items drawn with replacement."""
        if size is None:
            return items[self.below(len(items))]
        shape, count = _shape(size)
        arr = np.asarray(items)
        return arr[[self.below(len(items)) for _ in range(count)]].reshape(shape)


# ---- golden values, which the Rattle crate's tests hold too ------------------------------------------------------------

def golden():
    d = Draw(7)
    words = d.u64s(4)
    salted = Draw(7, 'house').u64s(2)
    u = Draw(7, 'uniform').random(4).tolist()
    z = Draw(7, 'normal').standard_normal(4).tolist()
    b = [Draw(7, 'below').below(n) for n in (1, 3, 10, 1000)]
    return {'state_7': [hex(w) for w in Draw(7).s], 'words_7': [hex(w) for w in words],
            'words_7_house': [hex(w) for w in salted], 'fnv_7_house': hex(fnv1a64(b'7:house')),
            'uniform_7': [x.hex() for x in u], 'normal_7': [x.hex() for x in z], 'below_7': b}


def self_test():
    # SplitMix64 from 0: the reference implementation's first words (Vigna, splitmix64.c).
    s, z = splitmix64(0)
    assert z == 0xE220A8397B1DCDAF, hex(z)
    s, z = splitmix64(s)
    assert z == 0x6E789E6AA1B965F4, hex(z)
    # FNV-1a's offset basis on no bytes, and its published value for "a".
    assert fnv1a64(b'') == 0xCBF29CE484222325 and fnv1a64(b'a') == 0xAF63DC4C8601EC8C
    # AS 241 against CPython's own, and known quantiles.
    from statistics import NormalDist
    unit = NormalDist()
    for p in (1e-300, 1e-20, 1e-10, 0.001, 0.025, 0.05, 0.075, 0.1, 0.3, 0.5, 0.7, 0.9, 0.925, 0.975, 0.999, 1 - 2 ** -53):
        assert float(ndtri(p)) == unit.inv_cdf(p), p
    # Quantiles to 17 digits (from the error function, in any table of high precision): AS 241 holds them to 1e-15.
    for p, x in ((0.9, 1.2815515655446004), (0.95, 1.6448536269514727), (0.975, 1.9599639845400542),
                 (0.999, 3.0902323061678132), (1e-10, -6.3613409024040557)):
        assert abs(float(ndtri(p)) - x) <= 1e-15 * abs(x), (p, float(ndtri(p)))
    # Uniforms are multiples of 2^-53 in [0, 1); normals are symmetric.
    d = Draw(1)
    u = d.random(1000)
    assert u.min() >= 0 and u.max() < 1 and np.all(u * 2 ** 53 == np.floor(u * 2 ** 53))
    assert float(ndtri(2 ** -53)) == -float(ndtri(1 - 2 ** -53))
    # Bounded integers stay in range and cover it.
    d = Draw(2)
    seen = {d.below(5) for _ in range(200)}
    assert seen == set(range(5))
    # The array and the scalar paths agree.
    a, b = Draw(3, 'x'), Draw(3, 'x')
    assert np.array_equal(a.standard_normal(5), np.array([b.standard_normal() for _ in range(5)]))
    assert np.array_equal(Draw(3).random((2, 3)).ravel(), Draw(3).random(6))
    return True


if __name__ == '__main__':
    import json
    print('stages/draw.py:', 'ok' if self_test() else 'failed')
    print(json.dumps(golden(), indent=1))
