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

parse = Lazy("yamllite", "parse")
case("typed scalars", lambda: parse("a: true\nb: false\nc: null\nd: 42\ne: -3\nf: 1.5") == {"a": True, "b": False, "c": None, "d": 42, "e": -3, "f": "1.5"})
case("colons inside values", lambda: parse("url: http://x.io:8080/p") == {"url": "http://x.io:8080/p"})
case("comments dropped", lambda: parse("# top\n\na: 1 # note\n  # indented\nb: two  #x") == {"a": 1, "b": "two"})
case("hash inside quotes kept", lambda: parse('a: "x # y" # c') == {"a": "x # y"})
case("glued hash is data", lambda: parse("a: b#c") == {"a": "b#c"})
case("quoted values not typed", lambda: parse("a: \"true\"\nb: '42'\nc: \"\"") == {"a": "true", "b": "42", "c": ""})
case("empty values are None", lambda: parse("a:\nb:   \n") == {"a": None, "b": None})
