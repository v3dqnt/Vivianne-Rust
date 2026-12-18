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

import copy
merge = Lazy("config", "merge")
a = {"db": {"host": "x", "port": 1}, "debug": False}
b = {"db": {"port": 2}, "debug": True}
case("nested merged", lambda: merge(a, b) == {"db": {"host": "x", "port": 2}, "debug": True})
case("deeper", lambda: merge({"a": {"b": {"c": 1, "d": 2}}}, {"a": {"b": {"d": 3}}}) == {"a": {"b": {"c": 1, "d": 3}}})
case("non-dict wins", lambda: merge({"a": {"b": 1}}, {"a": 5}) == {"a": 5})
def untouched():
    x, y = copy.deepcopy(a), copy.deepcopy(b)
    merge(x, y)
    return x == a and y == b
case("arguments unchanged", untouched)
