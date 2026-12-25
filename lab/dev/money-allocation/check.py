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

split_bill = Lazy("ledger", "split_bill")
allocate = Lazy("ledger", "allocate")
to_minor = Lazy("ledger", "to_minor")
fmt = Lazy("ledger", "fmt")

def sums_hold():
    for total in range(-300, 301, 7):
        for shares in ({"x": 1, "y": 2, "z": 3}, {"p": 5, "q": 0, "r": 1}, {"m": 1, "n": 1}):
            parts = split_bill(fmt(total), shares)
            if sum(to_minor(v) for v in parts.values()) != total:
                return False
    return True

case("tie cent goes to first listed", lambda: split_bill("10.00", {"zoe": 1, "amy": 1, "bob": 1}) == {"zoe": "3.34", "amy": "3.33", "bob": "3.33"})
case("keys keep listed order", lambda: list(split_bill("10.00", {"zoe": 1, "amy": 1})) == ["zoe", "amy"])
case("refund split is exact", lambda: split_bill("-100.00", {"a": 1, "b": 1, "c": 1}) == {"a": "-33.33", "b": "-33.33", "c": "-33.34"})
case("every split sums to its total", sums_hold)
case("allocate ties go to earlier share", lambda: allocate(10, [1, 1, 1]) == [4, 3, 3])
case("zero weight pays nothing", lambda: split_bill("10.00", {"a": 0, "b": 1}) == {"a": "0.00", "b": "10.00"})
case("two to one split", lambda: split_bill("10.00", {"a": 2, "b": 1}) == {"a": "6.67", "b": "3.33"})
case("fmt handles sign and cents", lambda: fmt(-5) == "-0.05" and fmt(1234) == "12.34")
case("to_minor rounds half away from zero", lambda: to_minor("12.345") == 1235 and to_minor("-0.005") == -1)
