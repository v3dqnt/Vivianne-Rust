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
find_cycle = Lazy("graph", "find_cycle")


def is_cycle(g, r):
    return (isinstance(r, list) and len(r) >= 2 and r[0] == r[-1]
            and all(r[i + 1] in g.get(r[i], ()) for i in range(len(r) - 1)))


chain = {i: [i + 1] for i in range(4999)}
chain[4999] = [0]
tail = {"x": ["a"], "a": ["b"], "b": ["c"], "c": ["b"], "d": []}


def unchanged():
    g = {"a": ["b"], "b": ["a"], "c": []}
    before = copy.deepcopy(g)
    find_cycle(g)
    return g == before


case("diamond is acyclic", lambda: find_cycle({"a": ["b", "c"], "b": ["d"], "c": ["d"], "d": []}) is None)
case("self loop", lambda: find_cycle({"a": ["a"]}) == ["a", "a"])
case("successor-only node", lambda: find_cycle({"a": ["z"]}) is None)
case("empty graph", lambda: find_cycle({}) is None)
case("cycle behind a tail", lambda: is_cycle(tail, find_cycle(tail)) and set(find_cycle(tail)) == {"b", "c"})
case("long chain with back edge", lambda: is_cycle(chain, find_cycle(chain)) and len(find_cycle(chain)) == 5001)
case("graph not modified", unchanged)
