"""Split a whole number of minor units across weighted shares, losing no cent."""
from fractions import Fraction


def allocate(total, weights):
    """Return one integer per weight, in the same order, that sums exactly to `total`.

    Each share takes the whole cents of its exact amount. The leftover cents go to
    the largest fractional parts; ties go to the share listed first.
    """
    weights = [Fraction(w) for w in weights]
    weight_sum = sum(weights)
    if weight_sum <= 0:
        raise ValueError("weights must add up to more than zero")
    exact = [total * w / weight_sum for w in weights]
    base = [int(x) for x in exact]
    leftover = total - sum(base)
    ranked = sorted(range(len(exact)), key=lambda i: (-(exact[i] - base[i]), i))
    for i in ranked[:leftover]:
        base[i] += 1
    return base


def is_exact(total, parts):
    """True when `parts` add back to exactly `total`."""
    return sum(parts) == total
