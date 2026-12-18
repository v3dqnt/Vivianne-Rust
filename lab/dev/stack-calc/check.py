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

evaluate = Lazy("calc", "evaluate")

case("precedence and parentheses", lambda: evaluate("2+3*4") == 14 and evaluate("(2+3)*4") == 20)
case("power is right associative", lambda: evaluate("2^3^2") == 512)
case("unary minus", lambda: evaluate("-3+5") == 2 and evaluate("-2^2") == -4)
case("negative exponent", lambda: evaluate("2^-1") == 0.5)
case("double minus and true division", lambda: evaluate("3 - -2") == 5 and evaluate("7/2") == 3.5)
case("division by zero is ValueError", lambda: raises(lambda: evaluate("4/(2-2)"), ValueError))
case("malformed input raises ValueError", lambda: raises(lambda: evaluate("2 +"), ValueError) and raises(lambda: evaluate("2 3"), ValueError))
