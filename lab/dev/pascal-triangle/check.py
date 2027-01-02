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

import math
pascal_rows = Lazy("pascal", "pascal_rows")
case("zero rows", lambda: pascal_rows(0) == [])
case("one row", lambda: pascal_rows(1) == [[1]])
case("five rows", lambda: pascal_rows(5) == [[1], [1, 1], [1, 2, 1], [1, 3, 3, 1], [1, 4, 6, 4, 1]])
case("matches binomials", lambda: pascal_rows(30) == [[math.comb(i, j) for j in range(i + 1)] for i in range(30)])
case("negative raises", lambda: raises(lambda: pascal_rows(-1), ValueError))
case("plain ints", lambda: all(type(x) is int for row in pascal_rows(6) for x in row))
def fresh_lists():
    first = pascal_rows(4)
    first[2].append(99)
    return pascal_rows(4)[2] == [1, 2, 1]
case("fresh lists each call", fresh_lists)
