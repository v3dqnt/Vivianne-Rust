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
step = Lazy("life", "step")

def grid(rows, cols, cells):
    g = [[0] * cols for _ in range(rows)]
    for r, c in cells:
        g[r][c] = 1
    return g

blinker = grid(5, 5, [(1, 2), (2, 2), (3, 2)])
block = grid(4, 4, [(0, 0), (0, 1), (1, 0), (1, 1)])
bottom = grid(5, 5, [(4, 1), (4, 2), (4, 3)])

def unchanged():
    g = grid(5, 5, [(1, 2), (2, 2), (3, 2)])
    snapshot = copy.deepcopy(g)
    step(g)
    return g == snapshot

case("blinker rotates", lambda: step(blinker) == grid(5, 5, [(2, 1), (2, 2), (2, 3)]))
case("block is still life", lambda: step(block) == block)
case("full 3x3 keeps corners only", lambda: step(grid(3, 3, [(r, c) for r in range(3) for c in range(3)])) == grid(3, 3, [(0, 0), (0, 2), (2, 0), (2, 2)]))
case("edges do not wrap by default", lambda: step(bottom) == grid(5, 5, [(3, 2), (4, 2)]))
case("wrap connects opposite edges", lambda: step(bottom, wrap=True) == grid(5, 5, [(0, 2), (3, 2), (4, 2)]))
case("input grid not mutated", unchanged)
