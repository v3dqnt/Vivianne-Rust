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

group_by = Lazy("groups", "group_by")

class P:
    def __init__(self, city):
        self.city = city

case("callable key", lambda: group_by([1, 2, 3, 4], lambda x: x % 2) == {1: [1, 3], 0: [2, 4]})
case("dict field name", lambda: group_by([{"t": "a", "n": 1}, {"t": "b", "n": 2}, {"t": "a", "n": 3}], "t") == {"a": [{"t": "a", "n": 1}, {"t": "a", "n": 3}], "b": [{"t": "b", "n": 2}]})
case("attribute field name", lambda: list(group_by([P("x"), P("y"), P("x")], "city").keys()) == ["x", "y"] and [len(g) for g in group_by([P("x"), P("y"), P("x")], "city").values()] == [2, 1])
case("dotted path", lambda: list(group_by([{"u": {"city": "x"}}, {"u": {"city": "y"}}, {"u": {"city": "x"}}], "u.city").keys()) == ["x", "y"])
case("missing field groups under None", lambda: list(group_by([{"a": 1}, {"b": 2}, {"a": 3}], "a").keys()) == [1, None, 3] and group_by([{"a": {"b": 1}}, {}], "a.b") == {1: [{"a": {"b": 1}}], None: [{}]})
case("first appearance order", lambda: list(group_by(["bb", "a", "cc", "d"], len).keys()) == [2, 1] and group_by(["bb", "a", "cc", "d"], len) == {2: ["bb", "cc"], 1: ["a", "d"]})
case("generator input", lambda: group_by((x for x in [1, 2, 3]), lambda x: x > 1) == {False: [1], True: [2, 3]})
