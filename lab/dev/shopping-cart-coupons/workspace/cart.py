from coupons import discount
from pricing import money


def subtotal(lines):
    """Cents for (unit_cents, qty) lines; lines with no positive quantity are skipped."""
    return sum(price * qty for price, qty in lines if qty > 0)


def total(lines, codes):
    """Cents to pay for `lines` after the codes that apply."""
    base = subtotal(lines)
    return base - discount(base, codes)


def receipt(lines, codes):
    """Three lines: subtotal, discount and total, as money strings."""
    base = subtotal(lines)
    off = discount(base, codes)
    return "\n".join([
        f"subtotal {money(base)}",
        f"discount {money(-off)}",
        f"total {money(base - off)}",
    ])


def line_totals(lines):
    """Cents for each (unit_cents, qty) line, in the order given."""
    return [price * qty for price, qty in lines]


def describe_lines(lines):
    """One 'qty x price = amount' string per line, using money strings."""
    return [f"{qty} x {money(price)} = {money(price * qty)}" for price, qty in lines]


def item_count(lines):
    """Number of units in the cart, ignoring lines with no positive quantity."""
    return sum(qty for _, qty in lines if qty > 0)


def summary_line(lines, codes):
    """Short text such as '3 items, total $53.36' for a cart."""
    return f"{item_count(lines)} items, total {money(total(lines, codes))}"
