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
topo_sort = Lazy("graph", "topo_sort")

def valid(order, graph):
    nodes = set(graph) | {d for deps in graph.values() for d in (deps or [])}
    if len(order) != len(set(order)) or set(order) != nodes:
        return False
    pos = {n: i for i, n in enumerate(order)}
    return all(pos[d] < pos[n] for n, deps in graph.items() for d in (deps or []))

def ok(graph):
    return valid(topo_sort(graph), graph)

def unchanged():
    g = {"a": ["b"], "b": None, "c": ["a", "b"]}
    snapshot = copy.deepcopy(g)
    topo_sort(g)
    return g == snapshot

case("chain ordered", lambda: ok({"app": ["lib"], "lib": ["core"], "core": []}))
case("dependency-only nodes included", lambda: sorted(topo_sort({"a": ["b", "c"]})) == ["a", "b", "c"] and ok({"a": ["b", "c"]}))
case("None means no dependencies", lambda: topo_sort({"a": None, "b": ["a"]}) == ["a", "b"])
case("diamond with duplicate deps", lambda: ok({"d": ["b", "c", "b"], "b": ["a"], "c": ["a"], "a": []}))
case("cycles and self dependency raise", lambda: raises(lambda: topo_sort({"a": ["b"], "b": ["a"]}), ValueError) and raises(lambda: topo_sort({"x": ["x"]}), ValueError))
case("cycle behind a chain raises", lambda: raises(lambda: topo_sort({"a": ["b"], "b": ["c"], "c": ["b"]}), ValueError))
case("input graph not mutated", unchanged)
