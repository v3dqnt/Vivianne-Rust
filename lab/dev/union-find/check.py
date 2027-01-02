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

DisjointSet = Lazy("disjoint", "DisjointSet")


def groups_of(ds):
    return sorted(sorted(g) for g in ds.groups())


def unseen():
    ds = DisjointSet()
    return ds.find("x") == "x" and ds.connected("a", "b") is False and groups_of(ds) == [["a"], ["b"], ["x"]]


def union_results():
    ds = DisjointSet()
    return ds.union(1, 2) is True and ds.union(2, 1) is False and ds.union(1, 1) is False


def transitive():
    ds = DisjointSet()
    ds.union(1, 2)
    ds.union(3, 4)
    ds.union(2, 3)
    return ds.connected(1, 4) and not ds.connected(1, 5)


def groups_after():
    ds = DisjointSet()
    ds.union(1, 2)
    ds.union(3, 4)
    ds.union(2, 3)
    ds.find(5)
    return groups_of(ds) == [[1, 2, 3, 4], [5]]


def big_chain():
    ds = DisjointSet()
    for i in range(20000):
        ds.union(i, i + 1)
    return ds.connected(0, 20000) and ds.find(0) == ds.find(20000)


def groups_are_sets():
    ds = DisjointSet()
    ds.union("p", "q")
    gs = ds.groups()
    return len(gs) == 1 and isinstance(gs[0], set) and gs[0] == {"p", "q"}


def repeats():
    ds = DisjointSet()
    for _ in range(3):
        ds.union(1, 2)
        ds.union(3, 4)
    ds.union(1, 3)
    ok = groups_of(ds) == [[1, 2, 3, 4]]
    return ok and ds.union(4, 5) is True and groups_of(ds) == [[1, 2, 3, 4, 5]]


case("unseen elements are singletons", unseen)
case("union return values", union_results)
case("transitive connectivity", transitive)
case("groups after unions", groups_after)
case("long chain of unions", big_chain)
case("groups are sets", groups_are_sets)
case("repeated unions", repeats)
