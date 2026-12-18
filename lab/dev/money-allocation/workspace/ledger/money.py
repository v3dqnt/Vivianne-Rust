"""Money as integers of minor units (cents), with conversion to and from text."""
from decimal import ROUND_HALF_UP, Decimal

DIGITS = 2


def to_minor(text, digits=DIGITS):
    """Parse a decimal amount such as "12.345" into minor units, rounding half away from zero."""
    quantum = Decimal(1).scaleb(-digits)
    value = Decimal(str(text).strip()).quantize(quantum, rounding=ROUND_HALF_UP)
    return int(value.scaleb(digits))


def fmt(minor, digits=DIGITS):
    """Format integer minor units as text, for example -5 becomes "-0.05".

    Pass digits=0 for a currency without minor units.
    """
    sign = "-" if minor < 0 else ""
    major, frac = divmod(abs(minor), 10**digits)
    if digits == 0:
        return f"{sign}{major}"
    return f"{sign}{major}.{frac:0{digits}d}"


def total(texts, digits=DIGITS):
    """Sum several amount texts exactly, returning integer minor units.

    Useful for checking a bill against the amounts it was split from.
    """
    return sum(to_minor(text, digits) for text in texts)
