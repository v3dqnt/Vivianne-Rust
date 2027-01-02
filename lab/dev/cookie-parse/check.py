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

parse = Lazy("cookies", "parse_cookie_header")
case("simple pairs", lambda: parse("a=1; b=2") == {"a": "1", "b": "2"})
case("values may contain equals", lambda: parse("tok=YWJj==; x=1") == {"tok": "YWJj==", "x": "1"})
case("quotes removed from value", lambda: parse('a="hello world"; b=2') == {"a": "hello world", "b": "2"})
case("stray spaces and empty segments", lambda: parse(" a=1 ;; ; b = 2 ;") == {"a": "1", "b": "2"})
case("segment without equals skipped", lambda: parse("flag; a=1") == {"a": "1"})
case("empty header", lambda: parse("") == {})
case("empty value kept", lambda: parse("a=; b=2") == {"a": "", "b": "2"})
