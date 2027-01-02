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

lev = Lazy("edit", "levenshtein")

case("kitten to sitting is 3", lambda: lev("kitten", "sitting") == 3)
case("flaw to lawn is 2", lambda: lev("flaw", "lawn") == 2)
case("empty strings", lambda: lev("", "abc") == 3 and lev("abc", "") == 3 and lev("", "") == 0)
case("identical strings", lambda: lev("same", "same") == 0)
case("limit keeps exact distance when within", lambda: lev("kitten", "sitting", limit=3) == 3 and lev("a", "a", limit=0) == 0)
case("limit exceeded returns limit plus one", lambda: lev("kitten", "sitting", limit=2) == 3 and lev("abcdef", "uvwxyz", limit=1) == 2 and lev("a", "b", limit=0) == 1)
case("unicode counted by character", lambda: lev("naïve", "naive") == 1 and lev("日本", "日本語") == 1)
