"""The functions of `math` whose last digit is another on another machine, rounded to twelve decimals (Resolution: a
thousand times what they differ by, and far under anything written).

A script stacks and picks by comparing numbers: one digit off, and a log comes to lie elsewhere. `**` on a float is
the C library's too: `pow` here. All else a script does with a float is the same everywhere (from Python 3.12 on, whose
`sum` carries what it rounds off). Stdlib only.
"""

import math


def steady(function):
    return lambda *values: round(function(*values), 12)


acos, atan2, cos, dist, exp, hypot, pow, sin, tan = map(
    steady,
    (math.acos, math.atan2, math.cos, math.dist, math.exp, math.hypot, math.pow, math.sin, math.tan),
)


def gauss(dice, spread):
    """A `random.Random`'s draw about 0: it takes a logarithm and a cosine on the way."""
    return round(dice.gauss(0.0, spread), 12)
