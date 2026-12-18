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

PQ = Lazy("pq", "PriorityQueue")

def q_of(pairs):
    q = PQ()
    for item, pr in pairs:
        q.push(item, pr)
    return q

def drain(q):
    out = []
    while len(q):
        out.append(q.pop())
    return out

def peek_check():
    q = q_of([("a", 2), ("b", 1)])
    return q.peek() == "b" and len(q) == 2 and q.pop() == "b" and q.peek() == "a"

case("smallest priority first", lambda: drain(q_of([("a", 3), ("b", 1), ("c", 2)])) == ["b", "c", "a"])
case("equal priority comes out in push order", lambda: drain(q_of([("x", 1), ("y", 1), ("z", 1)])) == ["x", "y", "z"])
case("items need not be comparable", lambda: drain(q_of([({"n": 1}, 5), ({"n": 2}, 5)])) == [{"n": 1}, {"n": 2}])
case("mixed ties keep push order", lambda: drain(q_of([("a", 2), ("b", 1), ("c", 2), ("d", 1)])) == ["b", "d", "a", "c"])
case("peek does not remove", peek_check)
case("empty pop raises IndexError", lambda: raises(lambda: PQ().pop(), IndexError))
case("negative float priorities", lambda: drain(q_of([("p", -0.5), ("q", -1), ("r", 0)])) == ["q", "p", "r"])
