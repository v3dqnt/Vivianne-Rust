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

parse_line = Lazy("logparse", "parse_line")

case("example line", lambda: parse_line('level=info msg="user logged in" user=ann count=3') == {"level": "info", "msg": "user logged in", "user": "ann", "count": 3})
case("escaped quotes", lambda: parse_line(r'msg="say \"hi\" now" x=1') == {"msg": 'say "hi" now', "x": 1})
case("equals inside quotes", lambda: parse_line('q="a=b c=d" z=2') == {"q": "a=b c=d", "z": 2})
case("empty quoted value", lambda: parse_line('a="" b=1') == {"a": "", "b": 1})
case("blank line", lambda: parse_line("   ") is None and parse_line("") is None)
case("integers only when whole", lambda: parse_line("a=-2 b=007 c=10 d=3.5") == {"a": -2, "b": "007", "c": 10, "d": "3.5"})
case("runs of whitespace and tabs", lambda: parse_line('a=1\t\t b=x   c="y"') == {"a": 1, "b": "x", "c": "y"})
