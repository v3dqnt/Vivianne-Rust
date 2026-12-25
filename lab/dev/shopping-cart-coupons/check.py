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


import itertools

CODES = ["FLAT5", "HALF", "SAVE10"]
SUBS = range(3000, 30001, 1234)
percent_off = Lazy("pricing", "percent_off")
discount = Lazy("coupons", "discount")
receipt = Lazy("cart", "receipt")
total = Lazy("cart", "total")

case("percent rounds half up", lambda: percent_off(1005, 10) == 101 and percent_off(150, 1) == 2 and percent_off(149, 1) == 1)
case("percent codes work from the subtotal", lambda: discount(12000, ["FLAT5", "HALF"]) == 6500 and discount(12000, ["HALF", "FLAT5"]) == 6500)
case("combined percent codes", lambda: discount(12000, ["SAVE10", "HALF"]) == 7200 and discount(12000, ["HALF", "SAVE10"]) == 7200)
case("stacking order does not change the total", lambda: all(discount(s, list(p)) == discount(s, CODES) for s in SUBS for p in itertools.permutations(CODES)))
case("discount never exceeds subtotal", lambda: discount(4000, ["GIFT"]) == 4000 and discount(4000, ["FLAT5", "GIFT"]) == 4000)
case("minimum spend uses the pre-discount subtotal", lambda: discount(9999, ["HALF"]) == 0 and discount(10000, ["HALF"]) == 5000 and discount(5, ["NOPE"]) == 0)
case("receipt for a mixed cart", lambda: receipt([(1995, 3), (500, 1)], ["FLAT5", "SAVE10"]) == "subtotal $64.85\ndiscount -$11.49\ntotal $53.36")
case("receipt with no codes and a negative quantity line", lambda: receipt([(1000, 2), (250, -1)], []) == "subtotal $20.00\ndiscount $0.00\ntotal $20.00")
case("total applies a rounded percent across lines", lambda: total([(999, 3), (1, 1)], ["SAVE10"]) == 2698)
