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


LockTable = Lazy("table", "LockTable")
wait_edges = Lazy("detect", "wait_edges")
find_deadlock = Lazy("detect", "find_deadlock")
victim = Lazy("detect", "victim")
compatible = Lazy("modes", "compatible")


def run(ops):
    table = LockTable()
    results = []
    for op in ops:
        if op[0] == "acq":
            results.append(table.acquire(*op[1:]))
        else:
            table.release(*op[1:])
            results.append(None)
    return results, table


case("readers share and writers exclude", lambda: compatible("S", "S") and not compatible("S", "X") and not compatible("X", "S") and not compatible("X", "X"))
case("two readers share a row", lambda: run([("acq", 1, "r", "S"), ("acq", 2, "r", "S")])[0] == ["granted", "granted"])
case("writer waits behind a reader", lambda: run([("acq", 1, "r", "S"), ("acq", 2, "r", "X")])[0] == ["granted", "waiting"])
case("reader waits behind a writer", lambda: run([("acq", 1, "r", "X"), ("acq", 2, "r", "S")])[0] == ["granted", "waiting"])
case("queue granted in order on release", lambda: run([("acq", 1, "r", "X"), ("acq", 2, "r", "S"), ("acq", 3, "r", "S"), ("rel", 1, "r")])[0] == ["granted", "waiting", "waiting", None] and run([("acq", 1, "r", "X"), ("acq", 2, "r", "S"), ("acq", 3, "r", "S"), ("rel", 1, "r")])[1].holders["r"] == {2: "S", 3: "S"})
case("fifo: a reader does not overtake a queued writer", lambda: run([("acq", 1, "r", "S"), ("acq", 2, "r", "X"), ("acq", 3, "r", "S")])[0] == ["granted", "waiting", "waiting"])
case("two upgraders deadlock and the younger is the victim", lambda: run([("acq", 1, "r", "S"), ("acq", 2, "r", "S"), ("acq", 1, "r", "X"), ("acq", 2, "r", "X")])[0] == ["granted", "granted", "waiting", "waiting"] and wait_edges(run([("acq", 1, "r", "S"), ("acq", 2, "r", "S"), ("acq", 1, "r", "X"), ("acq", 2, "r", "X")])[1]) == {1: [2], 2: [1]} and victim(find_deadlock({1: [2], 2: [1]})) == 2)
case("lone holder upgrades at once with no false deadlock", lambda: run([("acq", 1, "r", "S"), ("acq", 1, "r", "X")])[0] == ["granted", "granted"] and find_deadlock(wait_edges(run([("acq", 1, "r", "S"), ("acq", 1, "r", "X")])[1])) is None and run([("acq", 1, "r", "S"), ("acq", 1, "r", "X")])[1].holders["r"] == {1: "X"})
case("cycle and victim helpers", lambda: find_deadlock({1: [2], 2: [3], 3: [1]}) == [1, 2, 3] and victim([3, 1, 2]) == 3 and find_deadlock({1: [2], 2: []}) is None)
