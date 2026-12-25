from brackets import DEDUCTIONS, SCHEDULES, bracket_rate, slices


def taxable_income(gross, filing="single"):
    """Gross income minus the standard deduction for `filing`, never below zero, in dollars."""
    return max(0, gross - DEDUCTIONS[filing])


def tax_due(gross, filing="single"):
    """Tax owed on `gross` dollars, in cents."""
    pieces = slices(SCHEDULES[filing], taxable_income(gross, filing))
    return sum(amount * rate for amount, rate in pieces)


def net_cents(gross, filing="single"):
    """What is left of `gross` dollars after tax, in cents."""
    return gross * 100 - tax_due(gross, filing)


def marginal_rate(gross, filing="single"):
    """Rate % of the bracket where the last taxable dollar falls."""
    return bracket_rate(SCHEDULES[filing], gross)
