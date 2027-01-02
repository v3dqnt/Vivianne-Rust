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

extract = Lazy("mdlinks", "extract_links")
case("basic links in order", lambda: extract("See [a](http://x) and [b](/y).") == [("a", "http://x"), ("b", "/y")])
case("images are not links", lambda: extract("![pic](a.png) then [x](u)") == [("x", "u")])
case("title is not part of url", lambda: extract('[a](http://x "t")') == [("a", "http://x")])
case("backtick fence ignored", lambda: extract("```\n[a](u)\n```\n[b](v)") == [("b", "v")])
case("tilde fence ignored", lambda: extract("~~~\n[a](b)\n~~~") == [])
case("inline code ignored", lambda: extract("`[a](u)` and [b](v)") == [("b", "v")])
case("brackets without a link", lambda: extract("[not a link] (here) and text") == [])
