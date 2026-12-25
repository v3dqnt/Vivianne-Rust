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
RingBuffer = Lazy("ring", "RingBuffer")

def fill(cap, values):
    buf = RingBuffer(cap)
    for v in values:
        buf.push(v)
    return buf

def copy_check():
    b = fill(3, [1, 2])
    b.to_list().append(99)
    return b.to_list() == [1, 2]

case("keeps newest items", lambda: fill(3, [1, 2, 3, 4, 5]).to_list() == [3, 4, 5])
case("order after many wraps", lambda: fill(3, range(1, 8)).to_list() == [5, 6, 7])
case("len capped at capacity", lambda: len(fill(3, range(10))) == 3 and len(fill(3, [1, 2])) == 2)
case("zero capacity drops everything", lambda: fill(0, [1, 2]).to_list() == [] and len(fill(0, [1, 2])) == 0)
case("capacity one keeps last", lambda: fill(1, [7, 8, 9]).to_list() == [9])
case("to_list returns a copy", copy_check)
case("negative capacity raises", lambda: raises(lambda: RingBuffer(-1), ValueError))
