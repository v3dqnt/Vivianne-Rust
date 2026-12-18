def parse_amount(text):
    """Turn a money string such as '12.50' or '-3' into whole cents."""
    return round(float(text) * 100)


def format_amount(cents):
    """Turn whole cents into a string such as '-12.50'."""
    sign = "-" if cents < 0 else ""
    whole, part = divmod(abs(cents), 100)
    return f"{sign}{whole}.{part:02d}"


def total(amounts):
    """Sum a list of money strings and return the total in cents."""
    return sum(parse_amount(a) for a in amounts)
