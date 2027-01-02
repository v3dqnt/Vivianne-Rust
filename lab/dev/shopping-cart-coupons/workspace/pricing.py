def percent_off(cents, pct):
    """Discount in cents for `pct` percent of `cents`."""
    return cents * pct // 100


def money(cents):
    """Display string such as '$12.05' for an integer number of cents."""
    sign = "-" if cents < 0 else ""
    cents = abs(cents)
    return f"{sign}${cents // 100}.{cents % 100:02d}"
