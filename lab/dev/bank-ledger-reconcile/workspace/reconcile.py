import datetime

from money import parse_amount


def reconcile(entries, bank_lines, window_days=2):
    """Match bank lines to ledger entries by amount and date.

    `bank_lines` are dicts with 'date' (ISO) and 'amount' text. Returns
    (matched, open_bank, open_ledger): matched is a list of (ref, bank_index)
    pairs, open_bank the indexes of bank lines with no match, and open_ledger
    the refs of entries nothing matched.
    """
    pool = list(entries)
    matched, open_bank = [], []
    for index, line in enumerate(bank_lines):
        cents = parse_amount(line["amount"])
        when = datetime.date.fromisoformat(line["date"])
        hit = next((e for e in pool
                    if e.cents == cents and abs((e.date - when).days) <= window_days), None)
        if hit is None:
            open_bank.append(index)
        else:
            matched.append((hit.ref, index))
    claimed = {ref for ref, _ in matched}
    open_ledger = [e.ref for e in entries if e.ref not in claimed]
    return matched, open_bank, open_ledger


def summary(matched, open_bank, open_ledger):
    """Counts for the reconciliation report."""
    return {"matched": len(matched), "open_bank": len(open_bank), "open_ledger": len(open_ledger)}
