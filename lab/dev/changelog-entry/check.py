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

text = open("CHANGELOG.md", encoding="utf8").read()
case("heading", lambda: "## 1.4.0 - 2026-12-01" in text)
case("newest first", lambda: text.index("## 1.4.0") < text.index("## 1.3.0"))
case("entry under it", lambda: "- Added: export to CSV" in text.split("## 1.4.0", 1)[1].split("## 1.3.0", 1)[0])
case("history kept", lambda: "- Fixed: totals rounding" in text and "- Added: dark theme" in text)
