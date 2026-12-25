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

import random
Plugin = Lazy("plugins", "Plugin")
Loader = Lazy("loader", "Loader")
order = Lazy("resolver", "order")
resolver = Lazy("resolver")

def build(spec, log, fail=()):
    plugins = {}
    for name, requires in spec:
        def setup(name=name):
            if name in fail:
                raise RuntimeError(name)
            log.append(name)
        plugins[name] = Plugin(name, requires, setup)
    return plugins

def closure(spec, name):
    reqs = dict(spec)
    seen, stack = set(), list(reqs[name])
    while stack:
        dep = stack.pop()
        if dep not in seen:
            seen.add(dep)
            stack.extend(reqs[dep])
    return seen

def random_graph(seed, n=9):
    rng = random.Random(seed)
    names = [f"p{i}" for i in range(n)]
    spec = []
    for i, name in enumerate(names):
        pool = names[:i]
        reqs = rng.sample(pool, min(len(pool), rng.randint(0, 2)))
        spec.append((name, reqs))
    rng.shuffle(spec)
    return spec

def indirect_requirement_first():
    spec = [("A", ["B"]), ("B", ["C"]), ("C", [])]
    return order(build(spec, [])) == ["C", "B", "A"]
case("indirect requirement is set up first", indirect_requirement_first)

def random_graphs_load_after_requirements():
    for seed in range(8):
        spec = random_graph(seed)
        log = []
        loaded = Loader(build(spec, log)).load()
        if sorted(loaded) != sorted(name for name, _ in spec):
            return False
        pos = {name: i for i, name in enumerate(log)}
        for name, _ in spec:
            for dep in closure(spec, name):
                if pos[dep] > pos[name]:
                    return False
    return True
case("random graphs load every plugin after all its requirements", random_graphs_load_after_requirements)

def failed_setup_skips_dependents():
    spec = [("A", ["B"]), ("B", ["C"]), ("C", []), ("D", [])]
    log = []
    loader = Loader(build(spec, log, fail=("C",)))
    loaded = loader.load()
    return loaded == ["D"] and set(loader.failed) == {"A", "B", "C"}
case("failed setup marks every dependent as failed", failed_setup_skips_dependents)

def dependents_setup_not_run():
    spec = [("A", ["B"]), ("B", ["C"]), ("C", []), ("D", [])]
    log = []
    Loader(build(spec, log, fail=("C",))).load()
    return log == ["D"]
case("setup of dependents of a failed plugin never runs", dependents_setup_not_run)

def diamond_failure():
    spec = [("A", ["B", "C"]), ("B", ["D"]), ("C", []), ("D", [])]
    log = []
    loader = Loader(build(spec, log, fail=("D",)))
    return loader.load() == ["C"] and log == ["C"]
case("diamond with a failed branch loads only the other branch", diamond_failure)

def independent_keep_declared_order():
    spec = [("Z", []), ("X", []), ("Y", [])]
    log = []
    return Loader(build(spec, log)).load() == ["Z", "X", "Y"]
case("independent plugins keep their declared order", independent_keep_declared_order)

def failing_plugin_leaves_others():
    spec = [("P", []), ("Q", [])]
    loader = Loader(build(spec, [], fail=("P",)))
    loaded = loader.load()
    return loaded == ["Q"] and "P" in loader.failed
case("a failing plugin does not stop unrelated ones", failing_plugin_leaves_others)

def cycle_raises():
    cyc = {"A": Plugin("A", ["B"]), "B": Plugin("B", ["A"])}
    return raises(lambda: resolver.order(cyc), resolver.CycleError)
case("a requirement loop raises CycleError", cycle_raises)
