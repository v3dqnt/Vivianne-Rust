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

top_k = Lazy("topk", "top_k")


def untouched():
    data = [3, 1, 2]
    top_k(data, 2)
    return data == [3, 1, 2]


case("basic", lambda: top_k([3, 1, 4, 1, 5, 9, 2, 6], 3) == [9, 6, 5])
case("k zero or negative gives empty", lambda: top_k([1, 2], 0) == [] and top_k([1, 2], -1) == [])
case("k above length", lambda: top_k([2, 1], 5) == [2, 1])
case("ties keep original order", lambda: top_k([("a", 1), ("b", 2), ("c", 1), ("d", 2)], 3, key=lambda p: p[1]) == [("b", 2), ("d", 2), ("a", 1)])
case("None keys skipped", lambda: top_k(range(10), 3, key=lambda x: x if x % 2 == 0 else None) == [8, 6, 4] and top_k([5, None, 7], 2) == [7, 5])
case("generator input", lambda: top_k((x for x in range(5)), 2) == [4, 3])
case("input list not mutated", untouched)
