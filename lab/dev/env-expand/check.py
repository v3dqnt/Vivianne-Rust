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

expand = Lazy("envexpand", "expand")
case("plain and braced names", lambda: expand("hello $NAME", {"NAME": "bob"}) == "hello bob" and expand("${NAME}s and ${NAME}", {"NAME": "bob"}) == "bobs and bob")
case("longer name is one name", lambda: expand("$NAME_x", {"NAME": "a"}) == "$NAME_x")
case("missing names kept", lambda: expand("$MISSING and ${MISSING}", {}) == "$MISSING and ${MISSING}")
case("doubled dollar is literal", lambda: expand("cost $$5 and $$HOME", {"HOME": "/h"}) == "cost $5 and $HOME")
case("values not re-expanded", lambda: expand("$A", {"A": "$B", "B": "x"}) == "$B")
case("lone dollars kept", lambda: expand("trailing $", {}) == "trailing $" and expand("a${", {}) == "a${")
case("dollars mixed with names", lambda: expand("$$$NAME and $$", {"NAME": "x"}) == "$x and $")
