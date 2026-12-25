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

parse_ini = Lazy("ini", "parse_ini")

case("value keeps equals sign", lambda: parse_ini("[a]\nk = x=y")["a"] == {"k": "x=y"})
case("trailing comments dropped", lambda: parse_ini("[a]\nk = v ; note\nj = w # n")["a"] == {"k": "v", "j": "w"})
case("quoted value keeps comment chars", lambda: parse_ini('[a]\nk = "a # b ; c"')["a"] == {"k": "a # b ; c"})
case("quotes removed before comment", lambda: parse_ini('[a]\nk = "v" # c')["a"] == {"k": "v"})
case("section name stripped", lambda: parse_ini("[ db ]\nhost=h")["db"] == {"host": "h"})
case("comments blanks and empty value", lambda: parse_ini("# x\n\n; y\n[s]\na=1\nb =")["s"] == {"a": "1", "b": ""})
case("malformed line raises", lambda: raises(lambda: parse_ini("[s]\nnonsense"), ValueError))
