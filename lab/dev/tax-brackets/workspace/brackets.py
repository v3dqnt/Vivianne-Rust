SCHEDULES = {
    "single": [(10000, 10), (40000, 12), (None, 22)],
    "married": [(20000, 10), (80000, 12), (None, 22)],
}
DEDUCTIONS = {"single": 12000, "married": 24000}


def slices(schedule, taxable):
    """(amount, rate %) pieces of `taxable` dollars, one per bracket it reaches, lowest first."""
    pieces, floor = [], 0
    for top, rate in schedule:
        ceiling = taxable if top is None else min(taxable, top)
        if ceiling > floor:
            pieces.append((ceiling - floor, rate))
        if top is None or taxable <= top:
            break
        floor = top
    return pieces


def bracket_rate(schedule, taxable):
    """Rate % of the bracket that `taxable` dollars falls in."""
    for top, rate in schedule:
        if top is None or taxable < top:
            return rate
    return schedule[-1][1]


def bracket_table(schedule):
    """One readable line per bracket, e.g. '0-10000 @10%'."""
    lines, floor = [], 0
    for top, rate in schedule:
        end = "and up" if top is None else str(top)
        lines.append(f"{floor}-{end} @{rate}%")
        floor = floor if top is None else top
    return lines
