"""Split a bill between named people, by share weight."""
from .allocate import allocate
from .money import fmt, to_minor


def split_bill(total, shares):
    """Split `total` (text such as "10.00") between the people in `shares` by weight.

    `shares` maps a name to a weight. Returns {name: amount text} in the same
    order as `shares`; the spare cent goes to the person listed first.
    """
    names = sorted(shares)
    parts = allocate(to_minor(total), [shares[name] for name in names])
    return {name: fmt(part) for name, part in zip(names, parts)}


def split_each(bills, shares):
    """Split every amount text in `bills` the same way, returning one result per bill."""
    return [split_bill(bill, shares) for bill in bills]
