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

Router = Lazy("router", "Router")


def specificity():
    r = Router()
    r.add("/users/:id", "show")
    r.add("/users/new", "new")
    r.add("/:a/books", "books")
    return (r.match("/users/new") == ("new", {})
            and r.match("/users/5") == ("show", {"id": "5"})
            and r.match("/users/books") == ("show", {"id": "books"}))


def wildcard_last():
    r = Router()
    r.add("/files/*path", "f")
    r.add("/files/:name", "n")
    return r.match("/files/a") == ("n", {"name": "a"}) and r.match("/files/a/b") == ("f", {"path": "a/b"})


def wildcard_zero():
    r = Router()
    r.add("/files/*path", "f")
    return r.match("/files") == ("f", {"path": ""}) and r.match("/files/") == ("f", {"path": ""})


def earlier_wins_tie():
    r = Router()
    r.add("/x/:a", "h1")
    r.add("/x/:b", "h2")
    return r.match("/x/1") == ("h1", {"a": "1"})


def trailing_slash():
    r = Router()
    r.add("/about/", "about")
    return r.match("/about") == ("about", {}) and r.match("/about/") == ("about", {})


def root_and_miss():
    r = Router()
    r.add("/", "root")
    r.add("/x", "x")
    return r.match("/") == ("root", {}) and r.match("/x") == ("x", {}) and r.match("/y") is None


def no_partial_match():
    r = Router()
    r.add("/a/:b", "x")
    return r.match("/a") is None and r.match("/a/1/2") is None and Router().match("/a") is None


case("literal beats param, left to right", specificity)
case("wildcard ranks last", wildcard_last)
case("wildcard matches zero segments", wildcard_zero)
case("earlier route wins a tie", earlier_wins_tie)
case("trailing slash ignored", trailing_slash)
case("root and misses", root_and_miss)
case("no partial or extra-segment match", no_partial_match)
