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

Plan = Lazy("seats", "Plan")
book = Lazy("seats", "book")

def sequence():
    p = Plan(["AA_AA", "AAAAA"])
    return [book(p, 2), book(p, 2), book(p, 2)]

def marked():
    p = Plan(["AAAA"])
    book(p, 2)
    return p.render() == ["xxAA"]

def rebook():
    p = Plan(["AAAA"])
    first = book(p, 2)
    p.release(0, 0, 2)
    return first == (0, 0) and book(p, 2) == (0, 0)

def free_after():
    p = Plan(["AAA"])
    book(p, 3)
    p.release(0, 0, 3)
    return p.free_count() == 3

case("group never split across rows", lambda: book(Plan(["AA", "AA"]), 3) is None)
case("aisle is not a seat", lambda: book(Plan(["A_A"]), 2) is None)
case("runs stop at aisles", lambda: Plan(["AA_A"]).runs(0) == [(0, 2), (3, 1)])
case("first fitting run is taken", lambda: book(Plan(["AA_AAA"]), 3) == (0, 3))
case("bookings never overlap", lambda: sequence() == [(0, 0), (0, 3), (1, 0)])
case("booked seats are marked", marked)
case("release frees the same seats", rebook)
case("free count after release", free_after)
case("zero size refused", lambda: raises(lambda: book(Plan(["AA"]), 0), ValueError))
