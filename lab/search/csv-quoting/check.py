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

import csv, io
to_csv = Lazy("export", "to_csv")
rows = [["name", "note"], ["Ann", "likes, commas"], ["Bo", 'says "hi"'], ["Cy", "two\nlines"]]
back = lambda: list(csv.reader(io.StringIO(to_csv(rows), newline="")))
case("plain rows", lambda: to_csv([["a", "b"]]) == "a,b\r\n")
case("commas", lambda: back()[1] == rows[1])
case("quotes", lambda: back()[2] == rows[2])
case("line breaks", lambda: back()[3] == rows[3])
