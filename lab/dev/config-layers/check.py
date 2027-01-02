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

lookup = Lazy("layers", "lookup")

case("higher layer wins", lambda: lookup([{"a": 1}, {"a": 2}], "a") == 2)
case("falsy values in higher layer still win", lambda: lookup([{"debug": True}, {"debug": False}], "debug") is False and lookup([{"n": 5}, {"n": 0}], "n") == 0 and lookup([{"s": "x"}, {"s": ""}], "s") == "")
case("explicit None overrides", lambda: lookup([{"a": 1}, {"a": None}], "a") is None)
case("nested keys", lambda: lookup([{"db": {"host": "h", "port": 1}}, {"db": {"port": 0}}], "db.port") == 0 and lookup([{"db": {"host": "h", "port": 1}}, {"db": {"port": 0}}], "db.host") == "h")
case("default when unset", lambda: lookup([{"a": {"b": 1}}], "a.c", "d") == "d" and lookup([{}], "x") is None)
case("layer without full path does not hide lower", lambda: lookup([{"a": {"b": 1}}, {"a": 5}], "a.b") == 1 and lookup([{"a": {"b": 1}}, {"a": 5}], "a.b.c", "d") == "d")
case("empty layers", lambda: lookup([], "x", 7) == 7)
