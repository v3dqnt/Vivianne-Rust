print("CHECK STARTED", flush=True)
import importlib, os, subprocess, sys
sys.path.insert(0, os.getcwd())

class Lazy:
    """The agent's code, loaded only when a criterion uses it: a module it broke fails each criterion, not the check."""
    def __init__(self, module, name=None):
        self.module, self.name = module, name
    def load(self):
        loaded = importlib.import_module(self.module)
        return getattr(loaded, self.name) if self.name else loaded
    def __call__(self, *args, **kwargs):
        return self.load()(*args, **kwargs)
    def __getattr__(self, attr):
        return getattr(self.load(), attr)

def case(name, check):
    try:
        ok = bool(check())
    except Exception:
        ok = False
    print(("PASS " if ok else "FAIL ") + name)

def raises(fn, error):
    try:
        fn()
    except error:
        return True
    return False

def sources():
    out = ""
    for root, _, files in os.walk("."):
        for f in files:
            if f.endswith(".py"):
                out += open(os.path.join(root, f), encoding="utf8").read()
    return out

import datetime
import random
parse = Lazy("money", "parse_amount")
format_amount = Lazy("money", "format_amount")
load = Lazy("ledger", "load")
balance = Lazy("ledger", "balance")
reconcile = Lazy("reconcile", "reconcile")

def parses_parentheses_as_negative():
    return parse("(12.00)") == -1200 and parse("(0.50)") == -50
case("parenthesised amounts are negative", parses_parentheses_as_negative)

def parses_thousands_separators():
    return parse("1,234.50") == 123450 and parse("$2,000") == 200000
case("thousands separators and dollar sign are read", parses_thousands_separators)

def plain_amounts_unchanged():
    return (parse("12.50") == 1250 and parse("-3") == -300 and parse("7") == 700
            and parse("-0.05") == -5 and parse("0.1") == 10)
case("plain amounts parse as before", plain_amounts_unchanged)

def format_round_trip():
    return (format_amount(parse("-12.05")) == "-12.05" and format_amount(1234) == "12.34"
            and format_amount(-5) == "-0.05")
case("format and parse agree on plain amounts", format_round_trip)

def ledger_balance_reads_statement_style():
    rows = [{"ref": "A", "date": "2026-03-01", "amount": "(40.00)"},
            {"ref": "B", "date": "2026-03-02", "amount": "1,000.00"},
            {"ref": "C", "date": "2026-03-03", "amount": "12.5"}]
    return balance(load(rows)) == 97250
case("ledger balance reads statement-style amounts", ledger_balance_reads_statement_style)

def bank_debit_matches_ledger_debit():
    entries = load([{"ref": "R1", "date": "2026-03-05", "amount": "(40.00)"}])
    bank = [{"date": "2026-03-05", "amount": "(40.00)"}]
    return reconcile(entries, bank) == ([("R1", 0)], [], [])
case("parenthesised bank debit matches its ledger entry", bank_debit_matches_ledger_debit)

def one_entry_claimed_once():
    entries = load([{"ref": "R", "date": "2026-03-05", "amount": "5.00"}])
    bank = [{"date": "2026-03-05", "amount": "5.00"}, {"date": "2026-03-05", "amount": "5.00"}]
    matched, open_bank, open_ledger = reconcile(entries, bank)
    return matched == [("R", 0)] and open_bank == [1] and open_ledger == []
case("one ledger entry cannot match two bank lines", one_entry_claimed_once)

def random_sessions_claim_once():
    base = datetime.date(2026, 3, 1)
    amounts = ["10.00", "(2.50)", "1,200.00", "7.25"]
    for seed in range(10):
        rng = random.Random(seed)
        rows = []
        for i in range(10):
            day = base + datetime.timedelta(days=rng.randint(0, 20))
            rows.append({"ref": f"R{i}", "date": day.isoformat(), "amount": rng.choice(amounts)})
        entries = load(rows)
        bank = []
        for _ in range(14):
            row = rng.choice(rows)
            day = datetime.date.fromisoformat(row["date"]) + datetime.timedelta(days=rng.randint(-3, 3))
            bank.append({"date": day.isoformat(), "amount": rng.choice(amounts)})
        matched, open_bank, open_ledger = reconcile(entries, bank)
        refs = [ref for ref, _ in matched]
        if len(set(refs)) != len(refs):
            return False
        if len(matched) + len(open_bank) != len(bank):
            return False
        if len(matched) + len(open_ledger) != len(entries):
            return False
        cents = {e.ref: e.cents for e in entries}
        dates = {e.ref: e.date for e in entries}
        for ref, index in matched:
            line = bank[index]
            if cents[ref] != parse(line["amount"]):
                return False
            if abs((dates[ref] - datetime.date.fromisoformat(line["date"])).days) > 2:
                return False
    return True
case("random sessions claim each ledger entry at most once", random_sessions_claim_once)

def exact_matches_and_window_unchanged():
    entries = load([{"ref": "R1", "date": "2026-03-01", "amount": "100.00"},
                    {"ref": "R2", "date": "2026-03-02", "amount": "-20.00"}])
    bank = [{"date": "2026-03-01", "amount": "100.00"},
            {"date": "2026-03-02", "amount": "-20.00"},
            {"date": "2026-03-20", "amount": "5.00"}]
    return reconcile(entries, bank) == ([("R1", 0), ("R2", 1)], [2], [])
case("one-to-one matches and the date window still work", exact_matches_and_window_unchanged)
