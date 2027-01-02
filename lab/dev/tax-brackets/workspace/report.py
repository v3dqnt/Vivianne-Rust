from brackets import SCHEDULES, bracket_table
from tax import marginal_rate, net_cents, tax_due, taxable_income


def summary(gross, filing="single"):
    """Figures for one statement: taxable income, tax and net in cents, marginal rate %, and tax as a percent of gross."""
    tax = tax_due(gross, filing)
    return {
        "taxable": taxable_income(gross, filing),
        "tax_cents": tax,
        "net_cents": net_cents(gross, filing),
        "marginal": marginal_rate(gross, filing),
        "effective_pct": round(tax / gross, 2) if gross else 0.0,
    }


def bracket_lines(filing="single"):
    """The bracket table for `filing`, ready for printing."""
    return bracket_table(SCHEDULES[filing])


def describe(gross, filing="single"):
    """One line for a statement, e.g. 'taxable 33000 | tax 4360.00 | marginal 12%'."""
    figures = summary(gross, filing)
    tax_dollars = figures["tax_cents"] / 100
    return f"taxable {figures['taxable']} | tax {tax_dollars:.2f} | marginal {figures['marginal']}%"


def filing_statuses():
    """Filing statuses the calculator knows, sorted by name."""
    return sorted(SCHEDULES)
