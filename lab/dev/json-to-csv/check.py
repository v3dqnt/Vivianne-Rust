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

to_csv = Lazy("tocsv", "to_csv")

case("simple row", lambda: to_csv([{"a": 1, "b": "x"}]) == "a,b\r\n1,x\r\n")
case("header is union of keys in first-seen order", lambda: to_csv([{"a": 1}, {"c": 5, "b": 2}]) == "a,c,b\r\n1,,\r\n,5,2\r\n")
case("quoting", lambda: to_csv([{"s": 'he said "hi", ok'}, {"s": "line1\nline2"}]) == 's\r\n"he said ""hi"", ok"\r\n"line1\nline2"\r\n')
case("None, bools and lists", lambda: to_csv([{"n": None, "t": True, "f": False, "l": [1, "a"]}]) == 'n,t,f,l\r\n,true,false,"[1, ""a""]"\r\n')
case("nested dicts flatten", lambda: to_csv([{"user": {"id": 7, "name": "Ann"}, "ok": True}]) == "user.id,user.name,ok\r\n7,Ann,true\r\n")
case("empty list", lambda: to_csv([]) == "")
case("zero and empty string are values", lambda: to_csv([{"a": "", "b": 0}]) == "a,b\r\n,0\r\n")
