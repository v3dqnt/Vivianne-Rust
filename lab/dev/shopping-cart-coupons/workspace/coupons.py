from pricing import percent_off

CATALOG = {
    "SAVE10": {"percent": 10, "min_spend": 0},
    "HALF": {"percent": 50, "min_spend": 10000},
    "FLAT5": {"fixed": 500, "min_spend": 3000},
    "BIG20": {"fixed": 2000, "min_spend": 15000},
    "GIFT": {"fixed": 90000, "min_spend": 0},
}


def eligible(subtotal, codes):
    """Rules for the known codes whose minimum spend `subtotal` meets, in the order given."""
    rules = [CATALOG[c] for c in codes if c in CATALOG]
    return [rule for rule in rules if subtotal >= rule["min_spend"]]


def discount(subtotal, codes):
    """Cents taken off `subtotal` by the codes that apply."""
    total = 0
    running = subtotal
    for rule in eligible(subtotal, codes):
        if "percent" in rule:
            off = percent_off(running, rule["percent"])
        else:
            off = rule["fixed"]
        off = min(off, running)
        total += off
        running -= off
    return total
