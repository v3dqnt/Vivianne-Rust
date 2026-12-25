import datetime

from money import parse_amount


class Entry:
    """One ledger line: a reference, a date and a signed amount in cents."""

    def __init__(self, ref, date, cents):
        self.ref = ref
        self.date = date
        self.cents = cents

    def __repr__(self):
        return f"Entry({self.ref!r}, {self.cents})"


def load(rows):
    """`rows` are dicts with 'ref', 'date' (ISO) and 'amount' text. Returns a list of Entry."""
    return [Entry(r["ref"], datetime.date.fromisoformat(r["date"]), parse_amount(r["amount"]))
            for r in rows]


def balance(entries):
    """Net of all entries, in cents."""
    return sum(e.cents for e in entries)


def split(entries):
    """The entries as (debits, credits). Negative amounts are debits."""
    debits = [e for e in entries if e.cents < 0]
    credits = [e for e in entries if e.cents >= 0]
    return debits, credits
