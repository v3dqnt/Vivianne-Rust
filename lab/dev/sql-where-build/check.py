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

build_where = Lazy("where", "build_where")

case("equality", lambda: build_where({"name": "bob", "age": 3}) == ("name = ? AND age = ?", ["bob", 3]))
case("None is IS NULL and ne None is IS NOT NULL", lambda: build_where({"deleted": None}) == ("deleted IS NULL", []) and build_where({"deleted": {"ne": None}}) == ("deleted IS NOT NULL", []))
case("operator dict", lambda: build_where({"age": {"gte": 18, "lt": 65}}) == ("age >= ? AND age < ?", [18, 65]))
case("empty in matches nothing", lambda: build_where({"id": {"in": []}}) == ("1=0", []) and build_where({"a": 1, "id": {"in": []}}) == ("a = ? AND 1=0", [1]))
case("in list", lambda: build_where({"id": {"in": [1, 2, 3]}}) == ("id IN (?, ?, ?)", [1, 2, 3]))
case("empty filters", lambda: build_where({}) == ("1=1", []))
case("bad identifiers raise", lambda: raises(lambda: build_where({"a b": 1}), ValueError) and raises(lambda: build_where({"x;": 1}), ValueError))
