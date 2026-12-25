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

title = Lazy("titles", "title_case")
case("small words lowercase inside", lambda: title("the lord of the rings") == "The Lord of the Rings")
case("all-caps word kept", lambda: title("NASA launches a probe") == "NASA Launches a Probe")
case("apostrophe is not a word start", lambda: title("don't stop") == "Don't Stop")
case("small word last stays capitalized", lambda: title("back to") == "Back To")
case("all-caps small word kept", lambda: title("cats AND dogs") == "Cats AND Dogs")
case("trailing space, small word last", lambda: title("look up ") == "Look Up ")
case("single word, empty, spacing kept", lambda: title("the") == "The" and title("") == "" and title("  double  spaces  here ") == "  Double  Spaces  Here ")
