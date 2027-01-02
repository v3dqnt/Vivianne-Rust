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

to_roman = Lazy("roman", "to_roman")
case("small", lambda: [to_roman(i) for i in (1, 4, 9, 14)] == ["I", "IV", "IX", "XIV"])
case("large", lambda: to_roman(1994) == "MCMXCIV" and to_roman(3999) == "MMMCMXCIX")
case("zero refused", lambda: raises(lambda: to_roman(0), ValueError))
case("too big refused", lambda: raises(lambda: to_roman(4000), ValueError))
case("float refused", lambda: raises(lambda: to_roman(2.5), ValueError))
